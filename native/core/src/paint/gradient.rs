//! CSS gradients as Skia shaders.

use skia_safe::{Matrix, Point, Rect, Shader, TileMode, Vector, gradient};

use crate::css::{Gradient, GradientShape, RadialSize};

pub fn shader(gradient: &Gradient, rect: Rect) -> Option<Shader> {
    let center = rect.center();
    let (length, matrix, ends) = match gradient.shape {
        GradientShape::Linear(_) | GradientShape::Corner(..) => {
            let radians = match gradient.shape {
                GradientShape::Linear(degrees) => degrees.to_radians(),
                // The middle colour runs through the other two corners.
                GradientShape::Corner(x, y) => (x * rect.height()).atan2(-y * rect.width()),
                _ => 0.0,
            };
            let (sin, cos) = radians.sin_cos();
            let length = rect.width() * sin.abs() + rect.height() * cos.abs();
            let half = Vector::new(sin * length / 2.0, -cos * length / 2.0);
            (length, None, (center - half, center + half))
        }
        GradientShape::Radial { size, x, y } => {
            let at = Point::new(rect.left + x.resolve(rect.width()), rect.top + y.resolve(rect.height()));
            let (left, right) = ((at.x - rect.left).abs(), (rect.right - at.x).abs());
            let (above, below) = ((at.y - rect.top).abs(), (rect.bottom - at.y).abs());
            // The ellipse through the farthest corner has the side ratio of
            // the farthest-side ellipse, which makes it √2 times as large.
            let (rx, ry) = match size {
                RadialSize::Reaching { farthest, corner, circle } => {
                    let reach = |a: f32, b: f32| if farthest { a.max(b) } else { a.min(b) };
                    let (dx, dy) = (reach(left, right), reach(above, below));
                    match (circle, corner) {
                        (true, true) => (dx.hypot(dy), dx.hypot(dy)),
                        (true, false) => (reach(dx, dy), reach(dx, dy)),
                        (false, true) => (dx * 2f32.sqrt(), dy * 2f32.sqrt()),
                        (false, false) => (dx, dy),
                    }
                }
                RadialSize::Radii(rx, ry) => (rx.resolve(rect.width()), ry.resolve(rect.height())),
            };
            let matrix = (rx != ry && rx > 0.0).then(|| {
                let mut m = Matrix::translate(at);
                m.pre_scale((1.0, ry / rx), None);
                m.pre_translate(-at);
                m
            });
            (rx, matrix, (at, at))
        }
        GradientShape::Conic { from, x, y } => {
            let at = Point::new(rect.left + x.resolve(rect.width()), rect.top + y.resolve(rect.height()));
            // Skia starts on the right, CSS at the top.
            (1.0, Some(Matrix::rotate_deg_pivot(from - 90.0, at)), (at, at))
        }
    };
    let (positions, colors) = stops(gradient, length);
    let last = positions.last().copied().filter(|p| gradient.repeating && *p > 0.0).unwrap_or(1.0);
    let positions: Vec<f32> = positions.iter().map(|p| p / last).collect();
    let mode = if gradient.repeating { TileMode::Repeat } else { TileMode::Clamp };
    // Transparent stops must not darken their neighbours.
    let interpolation =
        gradient::Interpolation { in_premul: gradient::interpolation::InPremul::Yes, ..Default::default() };
    let colors = gradient::Colors::new(&colors, Some(&positions[..]), mode, None);
    let spec = gradient::Gradient::new(colors, interpolation);
    match gradient.shape {
        GradientShape::Linear(_) | GradientShape::Corner(..) => {
            let end = ends.0 + (ends.1 - ends.0) * last;
            skia_safe::shaders::linear_gradient((ends.0, end), &spec, matrix.as_ref())
        }
        GradientShape::Radial { .. } => {
            skia_safe::shaders::radial_gradient((ends.0, length * last), &spec, matrix.as_ref())
        }
        GradientShape::Conic { .. } => {
            skia_safe::shaders::sweep_gradient(ends.0, (0.0, 360.0 * last), &spec, matrix.as_ref())
        }
    }
}

/// Fills in the positions CSS lets authors omit.
fn stops(gradient: &Gradient, length: f32) -> (Vec<f32>, Vec<skia_safe::Color4f>) {
    let count = gradient.stops.len();
    let mut at: Vec<Option<f32>> =
        gradient.stops.iter().map(|(l, _)| l.map(|l| l.px / length.max(1e-6) + l.percent)).collect();
    if count > 0 {
        at[0].get_or_insert(0.0);
        at[count - 1].get_or_insert(1.0);
    }
    let mut highest = f32::MIN;
    for p in at.iter_mut().flatten() {
        highest = highest.max(*p);
        *p = highest;
    }
    let mut i = 0;
    while i < count {
        if at[i].is_none() {
            let end = (i..count).find(|k| at[*k].is_some()).unwrap_or(count - 1);
            let (a, b) = (at[i - 1].unwrap_or(0.0), at[end].unwrap_or(1.0));
            let gaps = (end - i + 1) as f32;
            for (k, position) in at[i..end].iter_mut().enumerate() {
                *position = Some(a + (b - a) * (k + 1) as f32 / gaps);
            }
        }
        i += 1;
    }
    (at.into_iter().map(|p| p.unwrap_or(0.0)).collect(), gradient.stops.iter().map(|(_, c)| *c).collect())
}
