//! CSS filter functions as Skia image filters.

use skia_safe::{ColorFilter, ImageFilter, TileMode, color_filters, image_filters};

use crate::css::Filter;

pub fn filters(list: &[Filter]) -> Option<ImageFilter> {
    list.iter().fold(None, |input, filter| {
        let recolor = |matrix: [f32; 20], input: Option<ImageFilter>| {
            image_filters::color_filter(color_matrix(&matrix), input, None)
        };
        match *filter {
            Filter::Blur(sigma) => image_filters::blur((sigma, sigma), TileMode::Decal, input, None),
            Filter::DropShadow(s) => {
                let sigma = s.blur / 2.0;
                image_filters::drop_shadow((s.x, s.y), (sigma, sigma), s.color, None, input, None)
            }
            Filter::Saturate(s) => recolor(saturation(s), input),
            Filter::Grayscale(amount) => recolor(saturation(1.0 - amount.min(1.0)), input),
            Filter::Brightness(b) => recolor(linear(b, 0.0), input),
            Filter::Contrast(c) => recolor(linear(c, 0.5 - 0.5 * c), input),
            Filter::Invert(i) => recolor(linear(1.0 - 2.0 * i, i), input),
            Filter::Sepia(amount) => recolor(sepia(1.0 - amount.min(1.0)), input),
            Filter::HueRotate(degrees) => recolor(hue(degrees), input),
            Filter::Opacity(o) => {
                let mut m = linear(1.0, 0.0);
                m[18] = o;
                recolor(m, input)
            }
        }
    })
}

fn color_matrix(m: &[f32; 20]) -> ColorFilter {
    color_filters::matrix_row_major(m, None)
}

fn linear(slope: f32, intercept: f32) -> [f32; 20] {
    let (s, i) = (slope, intercept);
    [s, 0., 0., 0., i, 0., s, 0., 0., i, 0., 0., s, 0., i, 0., 0., 0., 1., 0.]
}

fn rgb([a, b, c]: [[f32; 3]; 3]) -> [f32; 20] {
    [a[0], a[1], a[2], 0., 0., b[0], b[1], b[2], 0., 0., c[0], c[1], c[2], 0., 0., 0., 0., 0., 1., 0.]
}

fn saturation(s: f32) -> [f32; 20] {
    let (r, g, b) = (0.213, 0.715, 0.072);
    rgb([
        [r + (1. - r) * s, g - g * s, b - b * s],
        [r - r * s, g + (1. - g) * s, b - b * s],
        [r - r * s, g - g * s, b + (1. - b) * s],
    ])
}

fn sepia(k: f32) -> [f32; 20] {
    rgb([
        [0.393 + 0.607 * k, 0.769 - 0.769 * k, 0.189 - 0.189 * k],
        [0.349 - 0.349 * k, 0.686 + 0.314 * k, 0.168 - 0.168 * k],
        [0.272 - 0.272 * k, 0.534 - 0.534 * k, 0.131 + 0.869 * k],
    ])
}

fn hue(degrees: f32) -> [f32; 20] {
    let (s, c) = degrees.to_radians().sin_cos();
    rgb([
        [0.213 + c * 0.787 - s * 0.213, 0.715 - c * 0.715 - s * 0.715, 0.072 - c * 0.072 + s * 0.928],
        [0.213 - c * 0.213 + s * 0.143, 0.715 + c * 0.285 + s * 0.140, 0.072 - c * 0.072 - s * 0.283],
        [0.213 - c * 0.213 - s * 0.787, 0.715 - c * 0.715 + s * 0.715, 0.072 + c * 0.928 + s * 0.072],
    ])
}
