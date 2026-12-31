//! Plays sound faster or slower without changing its pitch: short overlapping
//! grains, each taken from where it continues the previous one best (WSOLA).

use std::collections::VecDeque;

use jilang_core::sound::{Mix, Sample};

const HOP: usize = 960; // 20 ms
const SEARCH: usize = 480;
/// Samples skipped when comparing grains; enough to match a voice's pitch.
const STEP: usize = 4;

#[derive(Default)]
pub struct Stretch {
    /// The end of the last grain, which fades out over the next one.
    tail: Vec<Sample>,
    ready: VecDeque<Sample>,
}

impl Stretch {
    pub fn reset(&mut self) {
        self.tail.clear();
        self.ready.clear();
    }

    /// Output samples that are ready before the next grain.
    pub fn buffered(&self) -> usize {
        self.ready.len()
    }

    pub fn pop(&mut self) -> Option<Sample> {
        self.ready.pop_front()
    }

    /// Makes [`HOP`] samples of output from the sound around `position`.
    pub fn grain(&mut self, mix: &Mix, position: usize) {
        let start = position.saturating_sub(SEARCH);
        let mut source = vec![[0.0; 2]; 2 * HOP + 2 * SEARCH];
        mix.render(start, &mut source);
        let offset = if self.tail.is_empty() { position - start } else { self.best_offset(&source) };
        let grain = &source[offset..offset + 2 * HOP];
        for (i, new) in grain[..HOP].iter().enumerate() {
            let old = self.tail.get(i).copied().unwrap_or(*new);
            let t = i as f32 / HOP as f32;
            self.ready.push_back([0, 1].map(|c| old[c] * (1.0 - t) + new[c] * t));
        }
        self.tail = grain[HOP..].to_vec();
    }

    fn best_offset(&self, source: &[Sample]) -> usize {
        let score = |offset: usize| -> f32 {
            let pairs = self.tail.iter().zip(&source[offset..offset + HOP]).step_by(STEP);
            let (dot, energy) = pairs.fold((0.0, 1e-6), |(dot, energy), (a, b)| {
                let (a, b) = (a[0] + a[1], b[0] + b[1]);
                (dot + a * b, energy + b * b)
            });
            dot / energy.sqrt()
        };
        let mut best = (SEARCH, score(SEARCH));
        for offset in (0..2 * SEARCH).step_by(STEP) {
            let score = score(offset);
            if score > best.1 {
                best = (offset, score);
            }
        }
        best.0
    }
}

pub const GRAIN: usize = HOP;
