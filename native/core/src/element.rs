//! The video as a tree of prepared elements: styles parsed, props typed, all
//! mistakes reported before the first frame is drawn.

use anyhow::{Context, Result};

use crate::{
    animate::{Pose, Stage, pose},
    assets::Assets,
    nodes::{self, Content},
    spec::{Animation, Node, Scene, StyleMap, Track, Transition, Video},
    style::{Style, TextStyle, Variables},
};

pub struct Element {
    /// Unique in the video.
    pub id: usize,
    /// Window relative to the parent's.
    pub from: i32,
    pub duration: i32,
    pub style: Style,
    pub animations: Vec<Animation>,
    pub content: Content,
    /// Children share one cell instead of flowing.
    pub stacks: bool,
    pub children: Vec<Element>,
}

impl Element {
    pub fn is_mounted(&self, frame: i32) -> bool {
        (0..self.duration).contains(&frame)
    }

    /// Children on screen at `frame`, with their own local frames.
    pub fn mounted(&self, frame: i32) -> impl Iterator<Item = (&Element, i32)> {
        self.children
            .iter()
            .map(move |child| (child, frame - child.from))
            .filter(|(child, frame)| child.is_mounted(*frame))
    }

    pub fn pose(&self, frame: i32, stage: Stage) -> Pose {
        pose(&self.animations, frame as f64, stage)
    }
}

pub struct SceneElement {
    pub from: i32,
    pub transition_after: Option<Transition>,
    pub root: Element,
}

pub struct Tree {
    pub scenes: Vec<SceneElement>,
    /// One list of pages per caption track.
    pub captions: Vec<Vec<Element>>,
}

/// Hands out ids and carries what preparing a node needs.
pub struct Builder<'a> {
    pub assets: &'a Assets,
    pub stage: (f32, f32),
    next_id: usize,
}

impl Builder<'_> {
    pub fn element(&mut self, style: Style, content: Content, children: Vec<Element>) -> Element {
        self.next_id += 1;
        Element {
            id: self.next_id,
            from: 0,
            duration: i32::MAX,
            style,
            animations: Vec::new(),
            content,
            stacks: false,
            children,
        }
    }

    fn node(&mut self, node: &Node, parent: &TextStyle, variables: &Variables) -> Result<Element> {
        let build = |builder: &mut Self| -> Result<Element> {
            let variables = variables.extended(&node.css);
            let mut style = Style::parse(&nodes::base_css(node), parent, &variables)?;
            let content = nodes::prepare(node, &mut style, builder.assets)?;
            let mut children = node
                .children
                .iter()
                .map(|child| builder.node(child, &style.text, &variables))
                .collect::<Result<Vec<_>>>()?;
            children.sort_by_key(|child| child.style.order);
            let mut element = builder.element(style, content, children);
            element.from = node.from;
            element.duration = node.duration_in_frames;
            element.animations = clone_animations(&node.animations);
            element.stacks = node.kind == "stack";
            Ok(element)
        };
        build(self).with_context(|| format!("{} ({})", node.key, node.kind))
    }

    fn scene(&mut self, scene: &Scene) -> Result<SceneElement> {
        let root = TextStyle::default();
        let variables = Variables::new(self.stage).extended(&scene.css);
        let mut style = Style::parse(&fill(&scene.css), &root, &variables)?;
        style.isolated = true;
        let children = scene
            .children
            .iter()
            .map(|node| self.node(node, &style.text, &variables))
            .collect::<Result<_>>()?;
        let mut element = self.element(style, Content::Container, children);
        element.duration = scene.duration_in_frames;
        Ok(SceneElement { from: scene.from, transition_after: scene.transition_after.clone(), root: element })
    }
}

fn clone_animations(animations: &[Animation]) -> Vec<Animation> {
    animations
        .iter()
        .map(|a| Animation { preset: a.preset.clone(), options: a.options.clone(), ..*a })
        .collect()
}

/// `css` on top of a full-size flex column.
pub fn fill(css: &StyleMap) -> StyleMap {
    let mut all: StyleMap = [
        ("position", "absolute".into()),
        ("top", 0.into()),
        ("left", 0.into()),
        ("right", 0.into()),
        ("bottom", 0.into()),
        ("width", "100%".into()),
        ("height", "100%".into()),
        ("display", "flex".into()),
        ("flexDirection", "column".into()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    all.extend(css.iter().map(|(k, v)| (k.clone(), v.clone())));
    all
}

pub fn build(video: &Video, assets: &Assets) -> Result<Tree> {
    let mut builder = Builder { assets, stage: (video.width as f32, video.height as f32), next_id: 0 };
    let scenes = video
        .scenes
        .iter()
        .map(|scene| builder.scene(scene).with_context(|| format!("scene \"{}\"", scene.id)))
        .collect::<Result<_>>()?;
    let captions = video
        .tracks
        .iter()
        .filter_map(|track| match track {
            Track::Captions(track) => Some(track),
            Track::Audio(_) => None,
        })
        .map(|track| {
            track
                .pages
                .iter()
                .map(|page| nodes::captions::page(&mut builder, track, page))
                .collect::<Result<_>>()
                .context("captions")
        })
        .collect::<Result<_>>()?;
    Ok(Tree { scenes, captions })
}
