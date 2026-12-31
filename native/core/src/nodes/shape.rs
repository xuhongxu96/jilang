//! Hand-drawn annotations and free paths: drawn on, dashed, or morphing.

use std::{borrow::Cow, hash::Hasher};

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use skia_safe::{
    Canvas, ContourMeasureIter, Matrix, Paint, PaintCap, PaintJoin, PaintStyle, Path, PathBuilder,
    PathEffect, Rect,
};

use super::{Moment, pencil, props};
use crate::{
    animate::keyframe_value,
    css,
    curve::{self, Curve, svg_numbers},
    spec::{Direction, Keyframe, Node},
    style::Style,
};

const ANNOTATION_BOX: [f32; 4] = [0.0, 0.0, 240.0, 120.0];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Props {
    shape: String,
    thickness: f32,
    direction: Option<Direction>,
    d: Option<String>,
    view_box: Option<String>,
    dash: Option<String>,
    brush: Option<String>,
    morph_keyframes: Option<Vec<Keyframe>>,
}

pub struct Shape {
    d: String,
    /// The path split into strokes: the line itself, then e.g. arrow heads.
    strokes: Vec<Path>,
    view_box: [f32; 4],
    thickness: f32,
    dash: Option<Vec<f32>>,
    pencil: bool,
    curve: Option<Curve>,
    morph: Option<Vec<Keyframe>>,
}

fn annotation(shape: &str, direction: Direction) -> Result<&'static str> {
    Ok(match (shape, direction) {
        ("circle", _) => {
            "M120 10 C185 6 230 28 228 58 C226 90 178 113 112 109 C48 105 10 86 12 54 C14 25 62 13 120 10 Z"
        }
        ("underline", _) => {
            "M7 71 C24 64 39 77 56 70 C73 63 87 67 103 72 C122 78 139 66 156 70 C177 75 197 73 233 66"
        }
        ("arrow", Direction::Left) => "M222 32 C170 18 95 30 31 75 M31 75 L55 45 M31 75 L69 83",
        ("arrow", Direction::Up) => "M57 105 C47 72 60 36 119 18 M119 18 L95 43 M119 18 L143 47",
        ("arrow", Direction::Down) => "M52 16 C48 48 68 91 130 103 M130 103 L100 81 M130 103 L151 72",
        ("arrow", Direction::Right) => "M18 78 C70 22 151 25 214 70 M214 70 L178 50 M214 70 L184 95",
        _ => bail!("unknown shape \"{shape}\""),
    })
}

impl Shape {
    pub fn new(node: &Node, _style: &Style) -> Result<Self> {
        let p: Props = props(node)?;
        let d = match p.d {
            Some(d) => d,
            None => annotation(&p.shape, p.direction.unwrap_or(Direction::Right))?.to_owned(),
        };
        let strokes = d
            .match_indices('M')
            .map(|(start, _)| {
                let end = d[start + 1..].find('M').map_or(d.len(), |n| start + 1 + n);
                Path::from_svg(&d[start..end]).with_context(|| format!("invalid path \"{}\"", &d[start..end]))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            strokes,
            view_box: match &p.view_box {
                Some(v) => css::view_box(v).with_context(|| format!("invalid viewBox \"{v}\""))?,
                None => ANNOTATION_BOX,
            },
            thickness: p.thickness,
            dash: p.dash.map(|dash| svg_numbers(&dash).map(|n| n as f32).collect()),
            pencil: p.brush.as_deref() == Some("pencil"),
            curve: curve::parse(&d),
            morph: p.morph_keyframes,
            d,
        })
    }

    fn morphed(&self, moment: &Moment) -> Option<Curve> {
        self.morph.as_ref().map(|k| keyframe_value(k, moment.frame as f64, moment.fps))
    }

    pub fn state(&self, moment: &Moment, hash: &mut dyn Hasher) {
        for value in self.morphed(moment).into_iter().flatten() {
            hash.write_u64(value.to_bits());
        }
        if self.pencil {
            hash.write_u32(pencil::seed(moment.frame));
        }
    }

    pub fn paint(&self, canvas: &Canvas, rect: Rect, style: &Style, moment: &Moment) {
        let draw = moment.pose.draw;
        if draw <= 0.0 {
            return;
        }
        let [x, y, w, h] = self.view_box;
        let mut to_box = Matrix::translate((rect.left, rect.top));
        to_box.pre_scale((rect.width() / w, rect.height() / h), None);
        to_box.pre_translate((-x, -y));
        let morphed = self.morphed(moment);

        if self.pencil {
            if let Some(curve) = morphed.as_ref().or(self.curve.as_ref()) {
                canvas.save();
                canvas.concat(&to_box);
                pencil::paint(
                    canvas,
                    curve,
                    draw,
                    self.thickness,
                    style.text.color,
                    self.view_box,
                    moment.frame,
                );
                canvas.restore();
            }
            return;
        }

        let strokes: Cow<[Path]> = match &morphed {
            Some(curve) => Cow::Owned(vec![curve::to_path(curve)]),
            None => Cow::Borrowed(&self.strokes),
        };
        // The stroke keeps its width however the box stretches the path.
        let mut paint = Paint::default();
        paint
            .set_anti_alias(true)
            .set_color(style.text.color)
            .set_style(PaintStyle::Stroke)
            .set_stroke_width(self.thickness)
            .set_stroke_cap(PaintCap::Round)
            .set_stroke_join(PaintJoin::Round);
        if let Some(dash) = &self.dash {
            let mut intervals = dash.clone();
            if intervals.len() % 2 == 1 {
                intervals.extend(dash);
            }
            paint.set_path_effect(PathEffect::dash(&intervals, 0.0));
        }
        for (i, stroke) in strokes.iter().enumerate() {
            let visible = share(i, strokes.len(), draw);
            if visible > 0.0 {
                canvas.draw_path(&partial(&stroke.make_transform(&to_box), visible as f32), &paint);
            }
        }
    }

    pub fn path_data(&self) -> &str {
        &self.d
    }
}

/// The line draws over the first 80% of the progress, any arrow heads over
/// the rest, so a head never appears before its line arrives.
fn share(index: usize, count: usize, draw: f64) -> f64 {
    let (start, end) = match (count, index) {
        (1, _) => (0.0, 1.0),
        (_, 0) => (0.0, 0.8),
        (_, i) => {
            let heads = (count - 1) as f64;
            (0.8 + 0.2 * (i - 1) as f64 / heads, 0.8 + 0.2 * i as f64 / heads)
        }
    };
    ((draw - start) / (end - start)).clamp(0.0, 1.0)
}

/// The first `fraction` of a path, by length.
pub fn partial(path: &Path, fraction: f32) -> Path {
    if fraction >= 1.0 {
        return path.clone();
    }
    let contours: Vec<_> = ContourMeasureIter::new(path, false, None).collect();
    let mut left = contours.iter().map(|c| c.length()).sum::<f32>() * fraction;
    let mut out = PathBuilder::new();
    for contour in contours {
        if left <= 0.0 {
            break;
        }
        let _ = contour.get_segment(0.0, left.min(contour.length()), &mut out, true);
        left -= contour.length();
    }
    out.detach()
}
