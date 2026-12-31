//! Single-stroke cubic curves ("M x y C …"), as used by morphs, the pencil
//! brush and painted reveals. A curve is `[x0, y0, c1x, c1y, c2x, c2y, x, y, …]`.

use skia_safe::{Path, PathBuilder};

pub type Curve = Vec<f64>;

pub fn parse(d: &str) -> Option<Curve> {
    let rest = d.trim().strip_prefix('M')?;
    let mut parts = rest.split('C');
    let mut curve = numbers(parts.next()?);
    if curve.len() != 2 {
        return None;
    }
    curve.extend(parts.flat_map(numbers));
    (curve.len() > 2 && (curve.len() - 2) % 6 == 0).then_some(curve)
}

fn numbers(s: &str) -> Vec<f64> {
    svg_numbers(s).collect()
}

/// Numbers of an SVG attribute, which may touch: "10-5.5.5" is 10, -5.5, .5.
pub fn svg_numbers(s: &str) -> impl Iterator<Item = f64> {
    let bytes = s.as_bytes();
    let mut i = 0;
    std::iter::from_fn(move || {
        while i < bytes.len() && !matches!(bytes[i], b'0'..=b'9' | b'-' | b'+' | b'.') {
            i += 1;
        }
        let start = i;
        let (mut dot, mut exponent) = (false, false);
        while i < bytes.len() {
            match bytes[i] {
                b'0'..=b'9' => {}
                b'-' | b'+' if i == start || matches!(bytes[i - 1], b'e' | b'E') => {}
                b'.' if !dot && !exponent => dot = true,
                b'e' | b'E' if i > start && !exponent => exponent = true,
                _ => break,
            }
            i += 1;
        }
        (i > start).then(|| s[start..i].parse().unwrap_or(0.0))
    })
}

pub fn to_path(curve: &[f64]) -> Path {
    let p = |i: usize| (curve[i] as f32, curve[i + 1] as f32);
    let mut path = PathBuilder::new();
    path.move_to(p(0));
    for i in (2..curve.len()).step_by(6) {
        path.cubic_to(p(i), p(i + 2), p(i + 4));
    }
    path.detach()
}

pub struct CurvePoint {
    pub x: f64,
    pub y: f64,
    /// Unit normal.
    pub nx: f64,
    pub ny: f64,
    /// Fraction of the arc length travelled so far.
    pub t: f64,
}

const SAMPLES_PER_SEGMENT: usize = 16;

pub fn sample(curve: &[f64]) -> Vec<CurvePoint> {
    let mut xy = vec![(curve[0], curve[1])];
    let (mut px, mut py) = xy[0];
    for c in curve[2..].as_chunks::<6>().0 {
        for k in 1..=SAMPLES_PER_SEGMENT {
            let u = k as f64 / SAMPLES_PER_SEGMENT as f64;
            let v = 1.0 - u;
            let w = [v * v * v, 3.0 * v * v * u, 3.0 * v * u * u, u * u * u];
            xy.push((
                w[0] * px + w[1] * c[0] + w[2] * c[2] + w[3] * c[4],
                w[0] * py + w[1] * c[1] + w[2] * c[3] + w[3] * c[5],
            ));
        }
        (px, py) = (c[4], c[5]);
    }
    let mut lengths = vec![0.0];
    for pair in xy.windows(2) {
        let step = (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1);
        lengths.push(lengths[lengths.len() - 1] + step);
    }
    let total = match lengths[lengths.len() - 1] {
        0.0 => 1.0,
        length => length,
    };
    (0..xy.len())
        .map(|i| {
            let a = xy[i.saturating_sub(1)];
            let b = xy[(i + 1).min(xy.len() - 1)];
            let length = match (b.0 - a.0).hypot(b.1 - a.1) {
                0.0 => 1.0,
                length => length,
            };
            CurvePoint {
                x: xy[i].0,
                y: xy[i].1,
                nx: -(b.1 - a.1) / length,
                ny: (b.0 - a.0) / length,
                t: lengths[i] / total,
            }
        })
        .collect()
}
