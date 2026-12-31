//! Paints an image on along a stroke: a wide brush with rough edges follows
//! the path and uncovers what is under it.

use anyhow::{Context, Result};
use serde::Deserialize;
use skia_safe::{
    BlendMode, Canvas, Color, ColorChannel, Paint, PaintCap, PaintJoin, PaintStyle, Path, Rect,
    SamplingOptions, canvas::SaveLayerRec, image_filters, shaders,
};

use super::shape::partial;
use crate::css;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Props {
    d: String,
    view_box: String,
    thickness: f32,
}

pub struct Reveal {
    path: Path,
    view_box: [f32; 4],
    thickness: f32,
}

impl Reveal {
    pub fn new(p: Props) -> Result<Self> {
        Ok(Self {
            path: Path::from_svg(&p.d).context("reveal: invalid path")?,
            view_box: css::view_box(&p.view_box).context("reveal: invalid viewBox")?,
            thickness: p.thickness,
        })
    }

    pub fn paint(&self, canvas: &Canvas, rect: Rect, draw: f64, content: impl Fn(&Canvas)) {
        if draw >= 1.0 {
            return content(canvas);
        }
        if draw <= 0.0 {
            return;
        }
        let [x, y, w, h] = self.view_box;
        canvas.save_layer(&SaveLayerRec::default());
        content(canvas);
        let mut mask = Paint::default();
        mask.set_blend_mode(BlendMode::DstIn).set_image_filter(self.rough_edge());
        canvas.save();
        canvas.translate((rect.left, rect.top));
        canvas.scale((rect.width() / w, rect.height() / h));
        canvas.translate((-x, -y));
        canvas.save_layer(&SaveLayerRec::default().paint(&mask));
        let mut brush = Paint::default();
        brush
            .set_anti_alias(true)
            .set_color(Color::WHITE)
            .set_style(PaintStyle::Stroke)
            .set_stroke_width(self.thickness)
            .set_stroke_cap(PaintCap::Round)
            .set_stroke_join(PaintJoin::Round);
        canvas.draw_path(&partial(&self.path, draw as f32), &brush);
        canvas.restore();
        canvas.restore();
        canvas.restore();
    }

    fn rough_edge(&self) -> Option<skia_safe::ImageFilter> {
        let noise = shaders::fractal_noise((0.02, 0.05), 2, 7.0, None)?;
        let noise = image_filters::shader(noise, None)?;
        let displaced = image_filters::displacement_map(
            (ColorChannel::A, ColorChannel::A),
            self.thickness * 0.22,
            noise,
            None,
            None,
        )?;
        let sigma = self.thickness * 0.025;
        image_filters::blur((sigma, sigma), None, displaced, None)
    }
}

/// Smooth scaling for anything that is not drawn at its own size.
pub fn smooth() -> SamplingOptions {
    SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::Linear)
}
