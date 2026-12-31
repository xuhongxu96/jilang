//! Keeps playback fluent. Sound never waits for the picture: frames that come
//! too late are skipped, and when that happens often the picture is drawn with
//! fewer pixels until playback pauses.

use anyhow::Result;
use jilang_core::assets::Pace;
use jilang_gpu::Texture;

use crate::{app::Project, player::Player, screen::Screen};

const QUALITIES: [f32; 3] = [1.0, 0.7, 0.5];
/// Late frames, minus frames in time, that lower the quality.
const PATIENCE: i32 = 4;
/// How far ahead frames are prepared, and how many of them are skipped.
const AHEAD: i32 = 60;
const STRIDE: i32 = 6;

#[derive(Default)]
pub struct Pacer {
    shown: Option<i32>,
    was_playing: bool,
    quality: usize,
    late: i32,
    /// Frames before this one are prepared.
    prepared: i32,
    scratch: Option<Texture>,
}

impl Pacer {
    /// Whether the picture on the screen is out of date.
    pub fn is_due(&self, player: &Player) -> bool {
        self.was_playing != player.is_playing() || self.shown != Some(player.frame())
    }

    /// Call before drawing; returns the quality to draw with.
    pub fn start(&mut self, player: &Player, project: &Project, scrubbing: bool) -> f32 {
        let (playing, frame) = (player.is_playing(), player.frame());
        project.renderer.set_pace(if playing || scrubbing { Pace::Live } else { Pace::Exact });
        if !playing {
            (self.quality, self.late) = (0, 0);
        } else if let Some(shown) = self.shown.filter(|_| self.was_playing) {
            let step = frame - shown;
            // Fast playback skips frames on purpose, and jumps are not lateness.
            let expected = (project.renderer.fps as f64 * player.speed() / 60.0).ceil() as i32;
            if step > expected && step < project.renderer.fps {
                self.late += 1;
            } else if step > 0 {
                self.late = (self.late - 1).max(0);
            }
            if self.late >= PATIENCE {
                self.quality = (self.quality + 1).min(QUALITIES.len() - 1);
                self.late = 0;
            }
            if !(0..AHEAD).contains(&step) {
                self.prepared = frame;
            }
        } else {
            self.prepared = frame;
        }
        (self.shown, self.was_playing) = (Some(frame), playing);
        QUALITIES[self.quality]
    }

    /// Lays out one coming frame and uploads its pictures, so that a new scene
    /// does not interrupt playback.
    pub fn prepare(&mut self, project: &Project, screen: &mut Screen, fit: f32) -> Result<()> {
        let next = self.prepared + STRIDE;
        if next > self.shown.unwrap_or(0) + AHEAD || next >= project.renderer.frames {
            return Ok(());
        }
        self.prepared = next;
        let scale = fit * screen.scale();
        let side = |n: i32| ((n as f32 * scale) as i32).max(1);
        let size = (side(project.renderer.width), side(project.renderer.height));
        let fits = |t: &Texture| jilang_gpu::size(t) == size;
        let texture = match self.scratch.take().filter(fits) {
            Some(texture) => texture,
            None => screen.gpu.texture(size.0, size.1)?,
        };
        project.renderer.set_pace(Pace::Ahead);
        let result = screen.gpu.draw(&texture, size, |canvas| {
            canvas.scale((scale, scale));
            project.renderer.draw(canvas, next)
        });
        project.renderer.set_pace(Pace::Live);
        self.scratch = Some(texture);
        result
    }
}
