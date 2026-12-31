//! Video clips.

use std::hash::Hasher;

use anyhow::Result;
use serde::Deserialize;
use skia_safe::{Canvas, Rect};

use super::{Moment, image::fitted, props, reveal::smooth};
use crate::{
    assets::{Assets, ClipInfo},
    spec::Node,
    style::Style,
};

#[derive(Deserialize)]
struct Props {
    src: String,
    #[serde(rename = "loop")]
    looped: bool,
}

pub struct Movie {
    key: String,
    src: String,
    looped: bool,
    info: ClipInfo,
}

impl Movie {
    pub fn new(node: &Node, assets: &Assets) -> Result<Self> {
        let p: Props = props(node)?;
        Ok(Self {
            key: node.key.clone(),
            info: assets.files.clip_info(&p.src)?,
            src: p.src,
            looped: p.looped,
        })
    }

    pub fn natural_size(&self) -> (f32, f32) {
        (self.info.width as f32, self.info.height as f32)
    }

    fn index(&self, moment: &Moment) -> usize {
        let index = (moment.frame as f64 / moment.fps * self.info.fps + 1e-6) as usize;
        let count = self.info.frames.max(1);
        if self.looped { index % count } else { index.min(count - 1) }
    }

    pub fn state(&self, moment: &Moment, hash: &mut dyn Hasher) {
        hash.write_usize(self.index(moment));
    }

    pub fn paint(&self, canvas: &Canvas, rect: Rect, style: &Style, moment: &Moment) {
        let Some(image) = moment.assets.clip_frame(&self.key, &self.src, &self.info, self.index(moment))
        else {
            return;
        };
        let target = fitted(style.fit, self.natural_size(), rect, style.fit_position);
        canvas.save();
        canvas.clip_rect(rect, None, true);
        canvas.draw_image_rect_with_sampling_options(&image, None, target, smooth(), &Default::default());
        canvas.restore();
    }
}
