//! A graphite line: a tapered body and a few loose strands, broken up by paper
//! grain. The grain re-seeds several times per second, so the line stays alive
//! the way hand-drawn frames do.

use std::f64::consts::PI;

use skia_safe::{
    BlendMode, Canvas, Color, ColorChannel, ImageFilter, Paint, Path, PathBuilder, Rect,
    canvas::SaveLayerRec, color_filters, image_filters, shaders,
};

use crate::curve::{CurvePoint, sample};

const FRAMES_PER_SEED: i32 = 5;

/// Width and sideways offset relative to the thickness, wobble seed, opacity.
const STRANDS: [(f64, f64, f64, f32); 4] =
    [(1.0, 0.0, 1.0, 0.9), (0.34, 1.5, 2.0, 0.6), (0.3, -1.9, 3.0, 0.5), (0.2, 3.6, 4.0, 0.35)];

pub fn seed(frame: i32) -> u32 {
    (frame.div_euclid(FRAMES_PER_SEED).rem_euclid(4) + 1) as u32
}

/// Paints in view box units; the canvas is already scaled.
pub fn paint(
    canvas: &Canvas,
    curve: &[f64],
    draw: f64,
    thickness: f32,
    color: Color,
    [x, y, w, h]: [f32; 4],
    frame: i32,
) {
    let points = sample(curve);
    let pad = thickness * 4.0;
    let region = Rect::from_xywh(x - pad, y - pad, w + pad * 2.0, h + pad * 2.0);
    let mut layer = Paint::default();
    layer.set_image_filter(graphite(thickness, seed(frame) as f32, region));
    canvas.save_layer(&SaveLayerRec::default().bounds(&region).paint(&layer));
    for (width, offset, wobble_seed, opacity) in STRANDS {
        let mut paint = Paint::default();
        paint.set_anti_alias(true).set_color(color).set_alpha_f(color.a() as f32 / 255.0 * opacity);
        let outline = outline(&points, draw, thickness as f64, width, offset, wobble_seed);
        canvas.draw_path(&outline, &paint);
    }
    canvas.restore();
}

fn wobble(t: f64, seed: f64) -> f64 {
    ((t * 17.3 + seed * 2.1).sin()
        + (t * 41.7 + seed * 5.3).sin() * 0.6
        + (t * 93.1 + seed * 1.7).sin() * 0.4)
        / 2.0
}

/// Full in the middle, tapering to a point at both ends.
fn outline(points: &[CurvePoint], draw: f64, body: f64, width: f64, offset: f64, seed: f64) -> Path {
    let thickness = body * width;
    let mut path = PathBuilder::new();
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for p in points.iter().filter(|p| p.t <= draw) {
        let taper = (PI * p.t).sin().max(0.0).powf(0.55);
        let half = thickness / 2.0 * (0.16 + 0.84 * taper) * (1.0 + 0.16 * wobble(p.t, seed));
        let shift = thickness * offset * (0.35 + 0.65 * taper);
        let at = |d: f64| ((p.x + p.nx * d) as f32, (p.y + p.ny * d) as f32);
        left.push(at(shift + half));
        right.push(at(shift - half));
    }
    if left.len() > 1 {
        path.move_to(left[0]);
        for p in left[1..].iter().chain(right.iter().rev()) {
            path.line_to(*p);
        }
        path.close();
    }
    path.detach()
}

fn graphite(thickness: f32, seed: f32, region: Rect) -> Option<ImageFilter> {
    let noise = |frequency: f32, seed: f32| {
        image_filters::shader(shaders::fractal_noise((frequency, frequency), 2, seed, None)?, region)
    };
    let edge = image_filters::displacement_map(
        (ColorChannel::R, ColorChannel::G),
        thickness * 0.45,
        noise(0.05, seed)?,
        None,
        region,
    )?;
    let mut grain = [0.0; 20];
    (grain[18], grain[19]) = (-4.2, 3.05);
    let grain = image_filters::color_filter(
        color_filters::matrix_row_major(&grain, None),
        noise(0.55, seed + 10.0)?,
        None,
    )?;
    image_filters::blend(BlendMode::SrcIn, grain, edge, region)
}
