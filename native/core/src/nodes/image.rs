//! Still images, GIFs and SVGs, with crops that can glide.

use std::{hash::Hasher, rc::Rc};

use anyhow::Result;
use serde::Deserialize;
use skia_safe::{Canvas, Matrix, Rect};

use super::{Moment, props, reveal::Reveal};
use crate::{
    animate::keyframe_value,
    assets::{Assets, Picture},
    css::Length,
    spec::{Keyframe, Node},
    style::{Fit, Style},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Props {
    src: String,
    playback_rate: Option<f64>,
    #[serde(rename = "loop")]
    looped: Option<bool>,
    crop: Option<Vec<f64>>,
    crop_keyframes: Option<Vec<Keyframe>>,
    reveal: Option<super::reveal::Props>,
}

pub struct Image {
    picture: Rc<Picture>,
    playback_rate: f64,
    looped: bool,
    crop: Option<Vec<f64>>,
    crop_keyframes: Option<Vec<Keyframe>>,
    reveal: Option<Reveal>,
    fit: Fit,
}

impl Image {
    pub fn new(node: &Node, style: &Style, assets: &Assets) -> Result<Self> {
        let p: Props = props(node)?;
        let cropped = p.crop.is_some() || p.crop_keyframes.is_some();
        let default = if p.reveal.is_some() {
            Fit::Contain
        } else if cropped {
            Fit::Cover
        } else {
            Fit::Fill
        };
        Ok(Self {
            picture: assets.files.picture(&p.src)?,
            playback_rate: p.playback_rate.unwrap_or(1.0),
            looped: p.looped.unwrap_or(true),
            crop: p.crop,
            crop_keyframes: p.crop_keyframes,
            reveal: p.reveal.map(Reveal::new).transpose()?,
            fit: if node.css.contains_key("objectFit") { style.fit } else { default },
        })
    }

    pub fn natural_size(&self) -> (f32, f32) {
        self.picture.size()
    }

    fn view(&self, moment: &Moment) -> Option<Vec<f64>> {
        match &self.crop_keyframes {
            Some(keyframes) => Some(keyframe_value(keyframes, moment.frame as f64, moment.fps)),
            None => self.crop.clone(),
        }
    }

    fn seconds(&self, moment: &Moment) -> f64 {
        moment.frame as f64 / moment.fps * self.playback_rate
    }

    pub fn state(&self, moment: &Moment, hash: &mut dyn Hasher) {
        if self.crop_keyframes.is_some() {
            for value in self.view(moment).into_iter().flatten() {
                hash.write_u64(value.to_bits());
            }
        }
        hash.write_usize(self.picture.frame_at(self.seconds(moment), self.looped));
    }

    pub fn paint(&self, canvas: &Canvas, rect: Rect, style: &Style, moment: &Moment) {
        let draw = |canvas: &Canvas| self.draw(canvas, rect, style, moment);
        match &self.reveal {
            Some(reveal) => reveal.paint(canvas, rect, moment.pose.draw, draw),
            None => draw(canvas),
        }
    }

    fn draw(&self, canvas: &Canvas, rect: Rect, style: &Style, moment: &Moment) {
        let frame = self.picture.frame_at(self.seconds(moment), self.looped);
        let target = fitted(self.fit, self.picture.size(), rect, style.fit_position);
        canvas.save();
        canvas.clip_rect(rect, None, true);
        if let Some(view) = self.view(moment) {
            canvas.concat(&view_transform(&view, rect));
            canvas.clip_rect(rect, None, true);
        }
        self.picture.draw(canvas, target, frame);
        canvas.restore();
    }
}

/// Fills the box with a view rect (0 – 1 fractions), centred, undistorted.
fn view_transform(view: &[f64], rect: Rect) -> Matrix {
    let [x, y, w, h] = [view[0], view[1], view[2], view[3]].map(|v| v as f32);
    let scale = (1.0 / w).max(1.0 / h);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let center = rect.center();
    let mut matrix = Matrix::translate((
        center.x - (cx - 0.5) * scale * rect.width(),
        center.y - (cy - 0.5) * scale * rect.height(),
    ));
    matrix.pre_scale((scale, scale), None);
    matrix.pre_translate((-center.x, -center.y));
    matrix
}

/// CSS `object-fit` and `object-position`.
pub fn fitted(fit: Fit, (w, h): (f32, f32), rect: Rect, position: (Length, Length)) -> Rect {
    let (sx, sy) = (rect.width() / w, rect.height() / h);
    let scale = match fit {
        Fit::Fill => return rect,
        Fit::Contain => sx.min(sy),
        Fit::Cover => sx.max(sy),
        Fit::None => 1.0,
        Fit::ScaleDown => sx.min(sy).min(1.0),
    };
    let (w, h) = (w * scale, h * scale);
    Rect::from_xywh(
        rect.left + position.0.resolve(rect.width() - w),
        rect.top + position.1.resolve(rect.height() - h),
        w,
        h,
    )
}
