//! Lottie animations, one animation frame per video frame.

use std::{cell::RefCell, hash::Hasher};

use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::Value;
use skia_safe::{Canvas, Rect, skottie::Animation};

use super::{Moment, image::fitted, props};
use crate::{css::Length, spec::Node, style::Fit};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Props {
    animation_data: Value,
    #[serde(rename = "loop")]
    looped: bool,
    playback_rate: f64,
    direction: String,
}

pub struct Lottie {
    animation: RefCell<Animation>,
    looped: bool,
    playback_rate: f64,
    backward: bool,
    frames: f64,
}

impl Lottie {
    pub fn new(node: &Node) -> Result<Self> {
        let p: Props = props(node)?;
        let animation =
            Animation::from_str(p.animation_data.to_string()).context("invalid lottie animation")?;
        Ok(Self {
            frames: (animation.out_point() - animation.in_point()) as f64,
            animation: RefCell::new(animation),
            looped: p.looped,
            playback_rate: p.playback_rate,
            backward: p.direction == "backward",
        })
    }

    pub fn natural_size(&self) -> (f32, f32) {
        let size = self.animation.borrow().size();
        (size.width, size.height)
    }

    fn frame(&self, moment: &Moment) -> f64 {
        let frame = moment.frame as f64 * self.playback_rate;
        let frame = if self.looped { frame % self.frames } else { frame.min(self.frames - 1.0) };
        if self.backward { self.frames - frame } else { frame }
    }

    pub fn state(&self, moment: &Moment, hash: &mut dyn Hasher) {
        hash.write_u64(self.frame(moment).to_bits());
    }

    pub fn paint(&self, canvas: &Canvas, rect: Rect, moment: &Moment) {
        let center = Length::percent(0.5);
        let animation = self.animation.borrow_mut();
        animation.seek_frame(self.frame(moment));
        animation
            .render(canvas, fitted(Fit::Contain, self.natural_size_of(&animation), rect, (center, center)));
    }

    fn natural_size_of(&self, animation: &Animation) -> (f32, f32) {
        (animation.size().width, animation.size().height)
    }
}
