//! Draws any frame of a video, and tells which frames look the same.

use std::{
    cell::RefCell,
    collections::{HashMap, hash_map::DefaultHasher},
    hash::Hasher,
    rc::Rc,
};

use anyhow::Result;
use skia_safe::{Canvas, ClipOp, Color, Paint, Point, Rect, canvas::SaveLayerRec};

use crate::{
    animate::Stage,
    assets::{Assets, Files, Pace},
    element::{Element, SceneElement, Tree, build},
    fonts::FontBook,
    layout::{Placement, compute},
    nodes::{Content, Moment},
    paint::Painter,
    spec::{Direction, Transition, TransitionKind, Video},
};

pub struct Renderer {
    pub width: i32,
    pub height: i32,
    pub fps: i32,
    pub frames: i32,
    assets: Assets,
    tree: Tree,
    stage: Stage,
    placements: RefCell<HashMap<u64, Rc<Placement>>>,
}

/// A scene or caption page on screen, with its local frame.
struct Layer<'a> {
    root: &'a Element,
    frame: i32,
    /// A transition this scene enters or leaves with, and its progress.
    transition: Option<(&'a Transition, f32, bool)>,
}

impl Renderer {
    pub fn new(video: &Video, files: Rc<Files>, fonts: Rc<FontBook>) -> Result<Self> {
        let assets = Assets::new(files, fonts);
        let tree = build(video, &assets)?;
        let fps = video.fps as f64;
        Ok(Self {
            width: video.width,
            height: video.height,
            fps: video.fps,
            frames: video.duration_in_frames,
            assets,
            tree,
            stage: Stage { fps, distance: video.width.min(video.height) as f64 * 0.3 },
            placements: RefCell::default(),
        })
    }

    fn layers(&self, frame: i32) -> Vec<Layer<'_>> {
        let mut layers = Vec::new();
        let mut entering: Option<&Transition> = None;
        for SceneElement { from, transition_after, root } in &self.tree.scenes {
            let local = frame - from;
            if root.is_mounted(local) {
                let exit = transition_after
                    .as_ref()
                    .map(|t| (t, local - (root.duration - t.duration_in_frames)))
                    .filter(|(_, since)| *since >= 0);
                let transition = match (entering, exit) {
                    (Some(t), _) if local < t.duration_in_frames => {
                        Some((t, local as f32 / t.duration_in_frames as f32, true))
                    }
                    (_, Some((t, since))) => Some((t, since as f32 / t.duration_in_frames as f32, false)),
                    _ => None,
                };
                layers.push(Layer { root, frame: local, transition });
            }
            entering = transition_after.as_ref();
        }
        for pages in &self.tree.captions {
            let page = pages.iter().map(|p| (p, frame - p.from)).find(|(p, local)| p.is_mounted(*local));
            layers.extend(page.map(|(root, frame)| Layer { root, frame, transition: None }));
        }
        layers
    }

    /// Frames with equal signatures show the same picture.
    pub fn signature(&self, frame: i32) -> u64 {
        let mut hash = DefaultHasher::new();
        for layer in self.layers(frame) {
            self.sign(layer.root, layer.frame, &mut hash);
            if let Some((_, progress, _)) = layer.transition {
                hash.write_u32(progress.to_bits());
            }
        }
        hash.finish()
    }

    fn sign(&self, element: &Element, frame: i32, hash: &mut DefaultHasher) {
        hash.write_usize(element.id);
        let pose = element.pose(frame, self.stage);
        if !element.animations.is_empty() {
            for value in [pose.opacity, pose.scale, pose.x, pose.y, pose.rotate, pose.draw] {
                hash.write_u64(value.to_bits());
            }
        }
        if pose.opacity == 0.0 {
            return;
        }
        let moment = Moment { frame, fps: self.stage.fps, pose, assets: &self.assets };
        element.content.state(&moment, hash);
        for (child, local) in element.mounted(frame) {
            self.sign(child, local, hash);
        }
    }

    /// Layout changes only when elements come and go, or text changes weight.
    fn placement(&self, root: &Element, frame: i32) -> Result<Rc<Placement>> {
        let mut key = DefaultHasher::new();
        mounted_key(root, frame, 1000.0 / self.stage.fps, &mut key);
        let key = key.finish();
        if let Some(placement) = self.placements.borrow().get(&key) {
            return Ok(placement.clone());
        }
        let size = (self.width as f32, self.height as f32);
        let placement = Rc::new(compute(root, frame, size, self.stage.fps, &self.assets.fonts)?);
        let mut placements = self.placements.borrow_mut();
        if placements.len() > 256 {
            placements.clear();
        }
        placements.insert(key, placement.clone());
        Ok(placement)
    }

    pub fn set_pace(&self, pace: Pace) {
        self.assets.pace.set(pace);
    }

    /// Draws `frame` in video pixels; scale the canvas for other sizes.
    pub fn draw(&self, canvas: &Canvas, frame: i32) -> Result<()> {
        canvas.clear(Color::BLACK);
        let stage = Rect::from_iwh(self.width, self.height);
        for layer in self.layers(frame) {
            let placement = self.placement(layer.root, layer.frame)?;
            let painter = Painter { canvas, placement: &placement, assets: &self.assets, stage: self.stage };
            let saved = canvas.save();
            canvas.clip_rect(stage, None, false);
            let origin = placement.get(&layer.root.id).map_or(Point::default(), |p| Point::new(p.x, p.y));
            if let Some((transition, progress, entering)) = layer.transition {
                enter_or_leave(canvas, transition, progress, entering, stage);
            }
            painter.context(layer.root, layer.frame, origin);
            canvas.restore_to_count(saved);
        }
        Ok(())
    }
}

fn mounted_key(element: &Element, frame: i32, ms_per_frame: f64, key: &mut DefaultHasher) {
    key.write_usize(element.id);
    if let Content::Text(text) = &element.content
        && text.reflows()
    {
        for piece in text.inline_at(frame as f64 * ms_per_frame).pieces {
            key.write_u8(piece.weight.is_some() as u8);
        }
    }
    for (child, local) in element.mounted(frame) {
        mounted_key(child, local, ms_per_frame, key);
    }
    key.write_u8(0xff);
}

/// The scene that leaves keeps its place below; the one that enters fades,
/// slides or wipes in on top.
fn enter_or_leave(canvas: &Canvas, t: &Transition, progress: f32, entering: bool, stage: Rect) {
    let direction = t.direction.unwrap_or(Direction::Right);
    let (w, h) = (stage.width(), stage.height());
    match t.kind {
        TransitionKind::Fade => {
            if entering {
                let mut paint = Paint::default();
                paint.set_alpha_f(progress);
                canvas.save_layer(&SaveLayerRec::default().paint(&paint));
            }
        }
        TransitionKind::Slide => {
            let travel = if entering { progress - 1.0 } else { progress };
            canvas.translate(match direction {
                Direction::Left => (travel * w, 0.0),
                Direction::Right => (-travel * w, 0.0),
                Direction::Up => (0.0, travel * h),
                Direction::Down => (0.0, -travel * h),
            });
        }
        TransitionKind::Wipe => {
            let covered = match direction {
                Direction::Left => Rect::new(0.0, 0.0, progress * w, h),
                Direction::Right => Rect::new((1.0 - progress) * w, 0.0, w, h),
                Direction::Up => Rect::new(0.0, 0.0, w, progress * h),
                Direction::Down => Rect::new(0.0, (1.0 - progress) * h, w, h),
            };
            canvas.clip_rect(covered, if entering { ClipOp::Intersect } else { ClipOp::Difference }, true);
        }
    }
}
