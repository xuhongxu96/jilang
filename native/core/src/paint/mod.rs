//! Paints a laid-out element tree in CSS stacking order.

mod decoration;
mod filter;
mod gradient;

use skia_safe::{BlendMode, Canvas, M44, Matrix, Paint, Path, Point, RRect, Rect, V3, canvas::SaveLayerRec};

use crate::{
    animate::{Pose, Stage},
    assets::Assets,
    css::{ClipPath, Length, Transform},
    element::Element,
    layout::{Placed, Placement},
    nodes::{Content, Moment},
    style::Style,
};
use filter::filters;

pub struct Painter<'a> {
    pub canvas: &'a Canvas,
    pub placement: &'a Placement,
    pub assets: &'a Assets,
    pub stage: Stage,
}

/// An element at its position, waiting for its turn in the stacking order.
struct Pending<'a> {
    element: &'a Element,
    frame: i32,
    offset: Point,
    /// Boxes with `overflow: hidden` between the element and its context.
    clips: Vec<RRect>,
    z: i32,
}

impl Painter<'_> {
    /// Paints an element that forms a stacking context, with all that is in it.
    pub fn context(&self, element: &Element, frame: i32, origin: Point) {
        let Some(placed) = self.placement.get(&element.id) else {
            return;
        };
        let pose = element.pose(frame, self.stage);
        let opacity = element.style.opacity * pose.opacity as f32;
        if opacity <= 0.0 || (pose.scale == 0.0) {
            return;
        }
        let canvas = self.canvas;
        let bounds = Rect::from_xywh(origin.x, origin.y, placed.width, placed.height);
        let saved = canvas.save();
        if let Some(matrix) = transform(&element.style, &pose, bounds) {
            canvas.concat(&matrix);
        }
        self.layered(element, bounds, opacity, || self.contents(element, frame, origin, placed, pose));
        canvas.restore_to_count(saved);
    }

    /// Applies clip path, filters, opacity, blending and mask as one group.
    fn layered(&self, element: &Element, bounds: Rect, opacity: f32, content: impl FnOnce()) {
        let canvas = self.canvas;
        let style = &element.style;
        if let Some(clip) = &style.clip_path {
            canvas.clip_path(&clip_path(clip, bounds), None, true);
        }
        let filter = filters(&style.filters);
        let plain = opacity >= 1.0
            && filter.is_none()
            && style.blend == BlendMode::SrcOver
            && style.mask.is_none()
            && !(style.isolated && blends(element));
        if plain {
            return content();
        }
        let mut layer = Paint::default();
        layer.set_alpha_f(opacity).set_blend_mode(style.blend);
        if let Some(filter) = filter {
            layer.set_image_filter(filter);
        }
        canvas.save_layer(&SaveLayerRec::default().paint(&layer));
        content();
        if let Some(mask) = &style.mask {
            let mut paint = Paint::default();
            paint.set_shader(gradient::shader(mask, bounds)).set_blend_mode(BlendMode::DstIn);
            canvas.draw_paint(&paint);
        }
        canvas.restore();
    }

    fn contents(&self, element: &Element, frame: i32, origin: Point, placed: &Placed, pose: Pose) {
        let mut pending = Vec::new();
        self.collect(element, frame, origin, &[], &mut pending);
        pending.sort_by_key(|p: &Pending| p.z);
        let above = pending.iter().position(|p| p.z >= 0).unwrap_or(pending.len());
        self.own(element, frame, origin, placed, pose);
        for item in &pending[..above] {
            self.pending(item);
        }
        self.flow(element, frame, origin, placed);
        for item in &pending[above..] {
            self.pending(item);
        }
    }

    fn pending(&self, item: &Pending) {
        let saved = self.canvas.save();
        for clip in &item.clips {
            self.canvas.clip_rrect(clip, None, true);
        }
        let pose = item.element.pose(item.frame, self.stage);
        if forms_context(item.element, &pose) {
            self.context(item.element, item.frame, item.offset);
        } else if let Some(placed) = self.placement.get(&item.element.id) {
            self.own(item.element, item.frame, item.offset, placed, pose);
            self.flow(item.element, item.frame, item.offset, placed);
        }
        self.canvas.restore_to_count(saved);
    }

    /// Gathers the descendants that this context orders by `zIndex`.
    fn collect<'e>(
        &self,
        element: &'e Element,
        frame: i32,
        origin: Point,
        clips: &[RRect],
        pending: &mut Vec<Pending<'e>>,
    ) {
        let mut clips = clips.to_vec();
        if element.style.clips
            && let Some(placed) = self.placement.get(&element.id)
        {
            clips.push(decoration::padding_box(&element.style, placed, origin));
        }
        for (child, local) in element.mounted(frame) {
            let Some(placed) = self.placement.get(&child.id) else {
                continue;
            };
            let offset = origin + Point::new(placed.x, placed.y);
            let context = forms_context(child, &child.pose(local, self.stage));
            if context || positioned(&child.style) {
                let z = child.style.z_index.filter(|_| ordered(child, element)).unwrap_or(0);
                pending.push(Pending { element: child, frame: local, offset, clips: clips.clone(), z });
            }
            if !context {
                self.collect(child, local, offset, &clips, pending);
            }
        }
    }

    /// Paints the children that are neither positioned nor contexts, in order.
    fn flow(&self, element: &Element, frame: i32, origin: Point, placed: &Placed) {
        let canvas = self.canvas;
        let saved = canvas.save();
        if element.style.clips {
            canvas.clip_rrect(decoration::padding_box(&element.style, placed, origin), None, true);
        }
        for (child, local) in element.mounted(frame) {
            let Some(placed) = self.placement.get(&child.id) else {
                continue;
            };
            let pose = child.pose(local, self.stage);
            if positioned(&child.style) || forms_context(child, &pose) {
                continue;
            }
            let offset = origin + Point::new(placed.x, placed.y);
            self.own(child, local, offset, placed, pose);
            self.flow(child, local, offset, placed);
        }
        canvas.restore_to_count(saved);
    }

    /// The element's own box and content, without its children.
    fn own(&self, element: &Element, frame: i32, origin: Point, placed: &Placed, pose: Pose) {
        let style = &element.style;
        if !style.text.visible {
            return;
        }
        let canvas = self.canvas;
        let bounds = Rect::from_xywh(origin.x, origin.y, placed.width, placed.height);
        let b = &style.layout;
        let resolve = |l: taffy::LengthPercentage| match l.expand() {
            taffy::style::ExpandedLengthPercentage::Length(px) => px,
            taffy::style::ExpandedLengthPercentage::Percent(p) => p * placed.width,
            _ => 0.0,
        };
        let content = Rect::new(
            bounds.left + resolve(b.border.left) + resolve(b.padding.left),
            bounds.top + resolve(b.border.top) + resolve(b.padding.top),
            bounds.right - resolve(b.border.right) - resolve(b.padding.right),
            bounds.bottom - resolve(b.border.bottom) - resolve(b.padding.bottom),
        );
        let moment = Moment { frame, fps: self.stage.fps, pose, assets: self.assets };
        let outer = decoration::rounded(style, snapped(bounds));
        if let Some(filter) = filters(&style.backdrop) {
            canvas.save();
            canvas.clip_rrect(outer, None, true);
            canvas.save_layer(&SaveLayerRec::default().backdrop(&filter));
            canvas.restore();
            canvas.restore();
        }
        decoration::paint(canvas, style, &outer, content, || {
            element.content.paint_silhouette(canvas, content, placed, &moment)
        });
        let saved = canvas.save();
        if !matches!(element.content, Content::Text(_) | Content::Shape(_)) && !outer.is_rect() {
            canvas.clip_rrect(outer, None, true);
        }
        element.content.paint(canvas, content, style, placed, &moment);
        canvas.restore_to_count(saved);
        decoration::outline(canvas, style, &outer);
    }
}

fn positioned(style: &Style) -> bool {
    style.layout.position != taffy::Position::Static
}

/// `zIndex` also works on the direct children of flex and grid boxes. The
/// children of a stack sit in cells of their own, so there it does not.
fn ordered(child: &Element, parent: &Element) -> bool {
    positioned(&child.style) || !parent.stacks
}

fn forms_context(element: &Element, pose: &Pose) -> bool {
    let style = &element.style;
    style.z_index.is_some()
        || style.opacity * (pose.opacity as f32) < 1.0
        || !style.transform.is_empty()
        || moves(pose)
        || !style.filters.is_empty()
        || !style.backdrop.is_empty()
        || style.blend != BlendMode::SrcOver
        || style.clip_path.is_some()
        || style.mask.is_some()
        || style.isolated
}

fn moves(pose: &Pose) -> bool {
    pose.scale != 1.0 || pose.x != 0.0 || pose.y != 0.0 || pose.rotate != 0.0
}

/// Whether anything below blends with what is under it.
fn blends(element: &Element) -> bool {
    element.children.iter().any(|c| c.style.blend != BlendMode::SrcOver || blends(c))
}

fn transform(style: &Style, pose: &Pose, bounds: Rect) -> Option<Matrix> {
    if style.transform.is_empty() && !moves(pose) {
        return None;
    }
    let origin = Point::new(
        bounds.left + style.origin.0.resolve(bounds.width()),
        bounds.top + style.origin.1.resolve(bounds.height()),
    );
    let mut m = M44::translate(origin.x, origin.y, 0.0);
    for t in &style.transform {
        m.pre_concat(&match *t {
            Transform::Translate(x, y, z) => {
                M44::translate(x.resolve(bounds.width()), y.resolve(bounds.height()), z)
            }
            Transform::Scale(x, y) => M44::scale(x, y, 1.0),
            Transform::Rotate([x, y, z], degrees) => M44::rotate(V3::new(x, y, z), degrees.to_radians()),
            Transform::Skew(x, y) => {
                let mut skew = M44::new_identity();
                skew.set_rc(0, 1, x.to_radians().tan());
                skew.set_rc(1, 0, y.to_radians().tan());
                skew
            }
            Transform::Perspective(distance) => {
                let mut view = M44::new_identity();
                view.set_rc(3, 2, -1.0 / distance.max(1.0));
                view
            }
            Transform::Matrix([a, b, c, d, e, f]) => {
                M44::row_major(&[a, c, 0., e, b, d, 0., f, 0., 0., 1., 0., 0., 0., 0., 1.])
            }
        });
    }
    let mut m = m.to_m33();
    m.pre_translate((pose.x as f32, pose.y as f32));
    m.pre_scale((pose.scale as f32, pose.scale as f32), None);
    m.pre_rotate(pose.rotate as f32, None);
    m.pre_translate(-origin);
    Some(m)
}

/// Boxes land on whole pixels, as in Chrome.
fn snapped(r: Rect) -> Rect {
    Rect::new(r.left.round(), r.top.round(), r.right.round(), r.bottom.round())
}

fn clip_path(clip: &ClipPath, r: Rect) -> Path {
    let at = |x: Length, y: Length| Point::new(r.left + x.resolve(r.width()), r.top + y.resolve(r.height()));
    match clip {
        ClipPath::Polygon(points) => {
            let points: Vec<Point> = points.iter().map(|(x, y)| at(*x, *y)).collect();
            Path::polygon(&points, true, None, None)
        }
        ClipPath::Circle { radius, x, y } => {
            let reference = r.width().hypot(r.height()) / 2f32.sqrt();
            Path::circle(at(*x, *y), radius.resolve(reference), None)
        }
        ClipPath::Ellipse { rx, ry, x, y } => {
            let center = at(*x, *y);
            let (rx, ry) = (rx.resolve(r.width()), ry.resolve(r.height()));
            Path::oval(Rect::new(center.x - rx, center.y - ry, center.x + rx, center.y + ry), None)
        }
        ClipPath::Inset([top, right, bottom, left], radius) => {
            let rect = Rect::new(
                r.left + left.resolve(r.width()),
                r.top + top.resolve(r.height()),
                r.right - right.resolve(r.width()),
                r.bottom - bottom.resolve(r.height()),
            );
            Path::rrect(RRect::new_rect_xy(rect, *radius, *radius), None)
        }
        ClipPath::Path(d) => Path::from_svg(d).unwrap_or_default().with_offset((r.left, r.top)),
    }
}
