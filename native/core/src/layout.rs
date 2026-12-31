//! Box layout: maps the mounted elements onto a Taffy tree and keeps where
//! every one of them ends up.

use std::{collections::HashMap, rc::Rc};

use anyhow::Result;
use taffy::{
    AvailableSpace, Baselines, NodeId, Rect, Size, TaffyTree,
    prelude::{AlignItems, Display, FlexDirection, line},
};

use crate::{
    css::Length,
    element::Element,
    fonts::FontBook,
    nodes::Content,
    style::{MixedSizes, Style},
    text::{Inline, TextLayout, layout as layout_text, min_content},
};

/// Border box relative to the parent's, and the shaped text of a text node.
#[derive(Clone)]
pub struct Placed {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub text: Option<Rc<TextLayout>>,
}

pub type Placement = HashMap<usize, Placed>;

#[derive(Default)]
struct Measures {
    texts: HashMap<(usize, u32), Rc<TextLayout>>,
    narrowest: HashMap<usize, f32>,
}

impl Measures {
    fn text(&mut self, book: &FontBook, id: usize, inline: &Inline, width: f32) -> Rc<TextLayout> {
        self.texts
            .entry((id, width.to_bits()))
            .or_insert_with(|| Rc::new(layout_text(book, inline, width)))
            .clone()
    }

    fn narrowest(&mut self, book: &FontBook, id: usize, inline: &Inline) -> f32 {
        *self.narrowest.entry(id).or_insert_with(|| min_content(book, inline))
    }
}

/// What a leaf measures itself by.
enum Leaf {
    Text { id: usize, inline: Box<Inline> },
    Replaced { width: f32, height: f32 },
}

struct Boxes {
    tree: TaffyTree<Leaf>,
    /// Boxes as wide as their content but no wider than the room they have,
    /// with their parents.
    floating: Vec<(NodeId, usize)>,
    /// Boxes with sizes such as `calc(100% - 40px)`, with their parents.
    mixed: Vec<(NodeId, usize, MixedSizes)>,
    /// Element id → its box, and the stack cell around it.
    nodes: Vec<(usize, NodeId, Option<NodeId>)>,
}

impl Boxes {
    fn add(&mut self, element: &Element, frame: i32, ms_per_frame: f64) -> Result<NodeId> {
        let mut children = Vec::new();
        for (child, local) in element.mounted(frame) {
            if matches!(child.content, Content::Nothing) {
                continue;
            }
            let node = self.add(child, local, ms_per_frame)?;
            if child.style.mixed != MixedSizes::default() {
                self.mixed.push((node, element.id, child.style.mixed));
            }
            if shrinks(child, element) {
                self.floating.push((node, element.id));
            }
            let cell = if element.stacks && !child.style.absolute() {
                // The cell is as high as its content, which cannot refer back
                // to it.
                let mut style = self.tree.style(node)?.clone();
                if matches!(style.size.height.expand(), taffy::style::ExpandedDimension::Percent(_)) {
                    style.size.height = taffy::Dimension::auto();
                    style.aspect_ratio = child.content.natural_size().map(|(w, h)| w / h);
                    self.tree.set_style(node, style)?;
                }
                let cell = taffy::Style {
                    display: Display::Block,
                    grid_row: line(1),
                    grid_column: line(1),
                    ..Default::default()
                };
                Some(self.tree.new_with_children(cell, &[node])?)
            } else {
                None
            };
            self.nodes.push((child.id, node, cell));
            let Style { layout, .. } = &child.style;
            if child.style.absolute()
                && layout.size.width.is_auto()
                && layout.inset.left.is_auto() != layout.inset.right.is_auto()
            {
                self.floating.push((node, element.id));
            }
            children.push(cell.unwrap_or(node));
        }
        let style = element.style.layout.clone();
        let leaf = match &element.content {
            Content::Text(text) => Some(Leaf::Text {
                id: element.id,
                inline: Box::new(text.inline_at(frame as f64 * ms_per_frame)),
            }),
            content => content.natural_size().map(|(width, height)| Leaf::Replaced { width, height }),
        };
        Ok(match leaf {
            Some(leaf @ Leaf::Replaced { width, height }) => {
                let style = replaced(style, width / height);
                self.tree.new_leaf_with_context(style, leaf)?
            }
            Some(leaf) => self.tree.new_leaf_with_context(style, leaf)?,
            None => self.tree.new_with_children(style, &children)?,
        })
    }
}

/// Whether `child` is a row or column as wide as its content.
fn shrinks(child: &Element, parent: &Element) -> bool {
    let (inner, outer) = (&child.style.layout, &parent.style.layout);
    let column = matches!(outer.flex_direction, FlexDirection::Column | FlexDirection::ColumnReverse);
    let alignment = inner.align_self.unwrap_or(outer.align_items);
    !child.style.absolute()
        && child.content.natural_size().is_none()
        && inner.display == Display::Flex
        && inner.size.width.is_auto()
        && (parent.stacks
            || outer.display == Display::Flex
                && column
                && ![AlignItems::STRETCH, AlignItems::NORMAL].contains(&alignment))
}

fn replaced(mut style: taffy::Style, ratio: f32) -> taffy::Style {
    style.item_is_replaced = true;
    if style.size.width.is_auto() || style.size.height.is_auto() {
        style.aspect_ratio = Some(ratio);
    }
    style
}

/// Lays out `root`, whose window has reached `frame`, on a `width` × `height` stage.
pub fn compute(
    root: &Element,
    frame: i32,
    (width, height): (f32, f32),
    fps: f64,
    book: &FontBook,
) -> Result<Placement> {
    let mut boxes =
        Boxes { tree: TaffyTree::new(), floating: Vec::new(), mixed: Vec::new(), nodes: Vec::new() };
    boxes.tree.disable_rounding();
    let node = boxes.add(root, frame, 1000.0 / fps)?;
    boxes.nodes.push((root.id, node, None));
    // The root is absolute; give it a containing block of the stage's size.
    let stage = taffy::Style {
        size: Size { width: taffy::Dimension::length(width), height: taffy::Dimension::length(height) },
        ..Default::default()
    };
    let stage = boxes.tree.new_with_children(stage, &[node])?;
    let mut measures = Measures::default();
    let stage_space =
        Size { width: AvailableSpace::Definite(width), height: AvailableSpace::Definite(height) };
    solve(&mut boxes.tree, stage, stage_space, book, &mut measures)?;
    resolve_mixed(&mut boxes, stage, stage_space, book, &mut measures)?;
    confine(&mut boxes, stage, stage_space, book, &mut measures)?;

    let Boxes { mut tree, nodes, .. } = boxes;
    let mut placement = Placement::new();
    for (id, node, cell) in nodes {
        let at = *tree.layout(node)?;
        let (mut x, mut y) = (at.location.x, at.location.y);
        if let Some(cell) = cell {
            let cell = tree.layout(cell)?.location;
            x += cell.x;
            y += cell.y;
        }
        let text = match tree.get_node_context_mut(node) {
            Some(Leaf::Text { id, inline }) => {
                let inner =
                    at.size.width - (at.padding.left + at.padding.right + at.border.left + at.border.right);
                Some(measures.text(book, *id, inline, inner))
            }
            _ => None,
        };
        placement.insert(id, Placed { x, y, width: at.size.width, height: at.size.height, text });
    }
    center_unanchored(root, frame, &mut placement);
    Ok(placement)
}

fn solve(
    tree: &mut TaffyTree<Leaf>,
    root: NodeId,
    space: Size<AvailableSpace>,
    book: &FontBook,
    measures: &mut Measures,
) -> Result<()> {
    tree.compute_layout_with_measure(root, space, |inputs, _, leaf, style| {
        let insets = insets(style);
        let (left_right, top_bottom) = (insets.left + insets.right, insets.top + insets.bottom);
        let mut output = taffy::compute_leaf_layout(
            inputs,
            style,
            |_, _| 0.0,
            |known, available| {
                // Taffy passes the size of the border box.
                let known = Size {
                    width: known.width.map(|w| (w - left_right).max(0.0)),
                    height: known.height.map(|h| (h - top_bottom).max(0.0)),
                };
                match leaf {
                    Some(Leaf::Text { id, inline }) => {
                        measure_text(book, measures, *id, inline, known, available)
                    }
                    Some(Leaf::Replaced { width, height }) => measure_replaced(*width, *height, known),
                    None => Size::ZERO,
                }
            },
        );
        if let Some(Leaf::Text { id, inline }) = leaf {
            let text = measures.text(book, *id, inline, output.size.width - left_right);
            output.baselines = Baselines::from_first(Some(insets.top + text.first_baseline));
        }
        output
    })?;
    Ok(())
}

/// Padding and border together.
fn insets(style: &taffy::Style) -> Rect<f32> {
    let px = |l: taffy::LengthPercentage| match l.expand() {
        taffy::style::ExpandedLengthPercentage::Length(px) => px,
        _ => 0.0,
    };
    style.padding.map(px) + style.border.map(px)
}

/// Sets the sizes that mix percentages and pixels, once the parent has one.
fn resolve_mixed(
    boxes: &mut Boxes,
    stage: NodeId,
    space: Size<AvailableSpace>,
    book: &FontBook,
    measures: &mut Measures,
) -> Result<()> {
    // Parents were added last and set the size of their children, so they go first.
    for (node, parent, mixed) in std::mem::take(&mut boxes.mixed).into_iter().rev() {
        let Some((_, parent, _)) = boxes.nodes.iter().find(|(id, ..)| id == &parent) else {
            continue;
        };
        let room = boxes.tree.layout(*parent)?.content_box_size();
        let mut style = boxes.tree.style(node)?.clone();
        let px = |l: Option<Length>, whole: f32| l.map(|l| l.resolve(whole).max(0.0));
        let set = |target: &mut taffy::Dimension, l, whole| {
            if let Some(px) = px(l, whole) {
                *target = taffy::Dimension::length(px);
            }
        };
        let limit = |target: &mut taffy::LengthPercentageAuto, l, whole| {
            if let Some(px) = px(l, whole) {
                *target = taffy::LengthPercentageAuto::length(px);
            }
        };
        set(&mut style.size.width, mixed.size.0, room.width);
        set(&mut style.size.height, mixed.size.1, room.height);
        limit(&mut style.min_size.width, mixed.min.0, room.width);
        limit(&mut style.min_size.height, mixed.min.1, room.height);
        limit(&mut style.max_size.width, mixed.max.0, room.width);
        limit(&mut style.max_size.height, mixed.max.1, room.height);
        boxes.tree.set_style(node, style)?;
        solve(&mut boxes.tree, stage, space, book, measures)?;
    }
    Ok(())
}

/// A shrink-to-fit box is at most as wide as the room it has, unless its
/// content cannot shrink that far. Taffy ignores the insets of absolute boxes
/// and lets rows grow past their parent, so this sets the width of those that
/// came out too wide.
fn confine(
    boxes: &mut Boxes,
    stage: NodeId,
    space: Size<AvailableSpace>,
    book: &FontBook,
    measures: &mut Measures,
) -> Result<()> {
    // Parents were added last and limit their children, so they go first.
    for (node, parent) in std::mem::take(&mut boxes.floating).into_iter().rev() {
        let Some((_, parent, _)) = boxes.nodes.iter().find(|(id, ..)| id == &parent) else {
            continue;
        };
        let parent = *boxes.tree.layout(*parent)?;
        let mut style = boxes.tree.style(node)?.clone();
        let outer = parent.size.width - parent.border.left - parent.border.right;
        let used = if style.position == taffy::Position::Absolute {
            let inset = if style.inset.left.is_auto() { style.inset.right } else { style.inset.left };
            match inset.expand() {
                taffy::style::ExpandedLengthPercentageAuto::Length(px) => px,
                taffy::style::ExpandedLengthPercentageAuto::Percent(p) => p * outer,
                _ => 0.0,
            }
        } else {
            parent.padding.left + parent.padding.right
        };
        let room = (outer - used).max(0.0);
        if boxes.tree.layout(node)?.size.width <= room + 0.01 {
            continue;
        }
        let narrowest = narrowest(boxes, node, book, measures)?;
        let width = room.max(narrowest);
        let inner = match style.box_sizing {
            taffy::BoxSizing::BorderBox => width,
            taffy::BoxSizing::ContentBox => {
                let l = boxes.tree.layout(node)?;
                width - l.padding.left - l.padding.right - l.border.left - l.border.right
            }
        };
        style.size.width = taffy::Dimension::length(inner);
        boxes.tree.set_style(node, style)?;
        // Its children need to know how wide it is now.
        solve(&mut boxes.tree, stage, space, book, measures)?;
    }
    Ok(())
}

/// Min-content width. Pictures capped at a share of their container count as
/// nothing, since they can always shrink.
fn narrowest(boxes: &mut Boxes, node: NodeId, book: &FontBook, measures: &mut Measures) -> Result<f32> {
    let mut pictures = Vec::new();
    let mut queue = vec![node];
    while let Some(next) = queue.pop() {
        queue.extend(boxes.tree.children(next)?);
        if matches!(boxes.tree.get_node_context(next), Some(Leaf::Replaced { .. })) {
            let style = boxes.tree.style(next)?.clone();
            let percent =
                matches!(
                    style.max_size.width.expand(),
                    taffy::style::ExpandedLengthPercentageAuto::Percent(_)
                ) || matches!(style.size.width.expand(), taffy::style::ExpandedDimension::Percent(_));
            if percent {
                let mut hidden = style.clone();
                hidden.size.width = taffy::Dimension::length(0.0);
                boxes.tree.set_style(next, hidden)?;
                pictures.push((next, style));
            }
        }
    }
    let space = Size { width: AvailableSpace::MinContent, height: AvailableSpace::MaxContent };
    solve(&mut boxes.tree, node, space, book, measures)?;
    let width = boxes.tree.layout(node)?.size.width;
    for (picture, style) in pictures {
        boxes.tree.set_style(picture, style)?;
    }
    Ok(width)
}

fn measure_text(
    book: &FontBook,
    measures: &mut Measures,
    id: usize,
    inline: &Inline,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
) -> Size<f32> {
    let width = known.width.unwrap_or_else(|| match available.width {
        AvailableSpace::MinContent => measures.narrowest(book, id, inline),
        AvailableSpace::MaxContent => to_units(measures.text(book, id, inline, f32::INFINITY).width),
        AvailableSpace::Definite(space) => {
            let widest = to_units(measures.text(book, id, inline, f32::INFINITY).width);
            if widest <= space { widest } else { space.max(measures.narrowest(book, id, inline)) }
        }
    });
    let height = known.height.unwrap_or_else(|| measures.text(book, id, inline, width).height);
    Size { width, height }
}

/// Rounds up to Chrome's layout unit.
fn to_units(px: f32) -> f32 {
    (px * 64.0).ceil() / 64.0
}

fn measure_replaced(width: f32, height: f32, known: Size<Option<f32>>) -> Size<f32> {
    match (known.width, known.height) {
        (Some(w), Some(h)) => Size { width: w, height: h },
        (Some(w), None) => Size { width: w, height: w * height / width },
        (None, Some(h)) => Size { width: h * width / height, height: h },
        (None, None) => Size { width, height },
    }
}

/// An absolute child of a stack without anchors starts at the centre of the
/// stack, where its empty cell collapses.
fn center_unanchored(element: &Element, frame: i32, placement: &mut Placement) {
    for (child, local) in element.mounted(frame) {
        if element.stacks && child.style.absolute() {
            let parent = placement[&element.id].clone();
            let Style { layout, .. } = &child.style;
            if let Some(placed) = placement.get_mut(&child.id) {
                if layout.inset.left.is_auto() && layout.inset.right.is_auto() {
                    placed.x = parent.width / 2.0;
                }
                if layout.inset.top.is_auto() && layout.inset.bottom.is_auto() {
                    placed.y = parent.height / 2.0;
                }
            }
        }
        center_unanchored(child, local, placement);
    }
}
