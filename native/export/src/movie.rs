//! Whole videos, or a range of their frames.

use std::{collections::VecDeque, ops::Range, path::Path};

use anyhow::{Result, ensure};
use jilang_core::{
    Renderer,
    sound::{Mix, RATE},
};

use jilang_gpu::{self as gpu, Fence, Gpu, Texture};

use crate::encoder::{Encoder, Format, Picture, Quality, Soundtrack};

/// Frames the GPU may lag behind.
const IN_FLIGHT: usize = 3;

pub struct Export<'a> {
    pub renderer: &'a Renderer,
    pub mix: &'a Mix,
    pub frames: Range<i32>,
    pub scale: f32,
    pub quality: Quality,
}

pub struct Report {
    pub frames: i32,
    /// Frames that differ from the one before; the others are free.
    pub drawn: usize,
}

impl Export<'_> {
    /// Calls `progress` with the number of finished frames; it may cancel by
    /// returning false.
    pub fn run(&self, gpu: &mut Gpu, output: &Path, mut progress: impl FnMut(i32) -> bool) -> Result<Report> {
        let (renderer, frames) = (self.renderer, self.frames.clone());
        ensure!(!frames.is_empty(), "no frames to export");
        let even = |side: i32| (side as f32 * self.scale / 2.0).round() as i32 * 2;
        let size = (even(renderer.width), even(renderer.height));
        let samples = |frame: i32| frame as usize * RATE as usize / renderer.fps as usize;
        let sound = (!self.mix.is_silent())
            .then(|| Soundtrack::write(self.mix, samples(frames.start)..samples(frames.end)))
            .transpose()?;
        let format = Format { size, fps: renderer.fps, quality: self.quality };
        let mut encoder = Encoder::start(output, &format, sound)?;
        let textures: Vec<Texture> =
            (0..=IN_FLIGHT).map(|_| gpu.texture(size.0, size.1)).collect::<Result<_>>()?;
        let mut waiting: VecDeque<(Picture, Fence)> = VecDeque::new();
        let mut last: Option<(u64, Picture, Fence)> = None;
        let mut drawn = 0;
        for index in frames.clone() {
            let signature = renderer.signature(index);
            let next = match &last {
                Some((same, picture, fence)) if *same == signature => (picture.clone(), fence.clone()),
                _ => {
                    let texture = &textures[drawn % textures.len()];
                    let picture = encoder.picture(gpu)?;
                    gpu.draw(texture, size, |canvas| {
                        canvas.scale((self.scale, self.scale));
                        renderer.draw(canvas, index)
                    })?;
                    let fence = gpu.convert(texture, picture.buffer())?;
                    drawn += 1;
                    last = Some((signature, picture.clone(), fence.clone()));
                    (picture, fence)
                }
            };
            waiting.push_back(next);
            if waiting.len() > IN_FLIGHT
                && let Some((picture, fence)) = waiting.pop_front()
            {
                gpu::wait(&fence)?;
                encoder.push(picture)?;
            }
            ensure!(progress(index + 1 - frames.start), "cancelled");
        }
        for (picture, fence) in waiting {
            gpu::wait(&fence)?;
            encoder.push(picture)?;
        }
        encoder.finish()?;
        Ok(Report { frames: frames.len() as i32, drawn })
    }
}
