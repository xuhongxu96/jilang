//! The look of a box itself: shadows, background, border and outline.

use skia_safe::{
    BlendMode, BlurStyle, Canvas, ClipOp, Color, ContourMeasureIter, FilterMode, MaskFilter, Matrix, Paint,
    PaintCap, PaintStyle, Path, PathBuilder, PathEffect, PathFillType, PictureRecorder, Point, RRect, Rect,
    Shader, TileMode, Vector, canvas::SaveLayerRec,
};

use super::{gradient, snapped};
use crate::{
    css::{Length, Shadow},
    layout::Placed,
    style::{BackgroundClip, BackgroundLayer, BorderSide, LineStyle, Style},
};

pub fn rounded(style: &Style, rect: Rect) -> RRect {
    let radius = |(x, y): (Length, Length)| Vector::new(x.resolve(rect.width()), y.resolve(rect.height()));
    RRect::new_rect_radii(rect, &style.radii.map(radius))
}

fn widths(style: &Style) -> [f32; 4] {
    style.borders.map(|b| b.visible_width())
}

/// The inside of the border, with correspondingly smaller corners.
fn inner(style: &Style, outer: &RRect) -> RRect {
    inset(outer, widths(style))
}

fn inset(outer: &RRect, [top, right, bottom, left]: [f32; 4]) -> RRect {
    let r = outer.rect();
    let rect = Rect::new(
        r.left + left,
        r.top + top,
        (r.right - right).max(r.left + left),
        (r.bottom - bottom).max(r.top + top),
    );
    use skia_safe::rrect::Corner::*;
    let shrink = |corner, x: f32, y: f32| {
        let v = outer.radii(corner);
        Vector::new((v.x - x).max(0.0), (v.y - y).max(0.0))
    };
    let radii = [
        shrink(UpperLeft, left, top),
        shrink(UpperRight, right, top),
        shrink(LowerRight, right, bottom),
        shrink(LowerLeft, left, bottom),
    ];
    RRect::new_rect_radii(rect, &radii)
}

pub fn padding_box(style: &Style, placed: &Placed, origin: Point) -> RRect {
    let bounds = Rect::from_xywh(origin.x, origin.y, placed.width, placed.height);
    inner(style, &rounded(style, snapped(bounds)))
}

/// Shadows, background and border. `silhouette` draws the text, for
/// backgrounds that are cut to it.
pub fn paint(canvas: &Canvas, style: &Style, outer: &RRect, content: Rect, silhouette: impl FnOnce()) {
    for shadow in style.shadows.iter().rev().filter(|s| !s.inset) {
        drop_shadow(canvas, outer, shadow);
    }
    let inside = inner(style, outer);
    match style.background_clip {
        BackgroundClip::Border => background(canvas, style, outer, &inside),
        BackgroundClip::Padding => background(canvas, style, &inside, &inside),
        BackgroundClip::Content => background(canvas, style, &RRect::new_rect(content), &inside),
        BackgroundClip::Text => {
            canvas.save_layer(&SaveLayerRec::default());
            silhouette();
            let mut paint = Paint::default();
            paint.set_blend_mode(BlendMode::SrcIn);
            canvas.save_layer(&SaveLayerRec::default().paint(&paint));
            background(canvas, style, outer, &inside);
            canvas.restore();
            canvas.restore();
        }
    }
    for shadow in style.shadows.iter().rev().filter(|s| s.inset) {
        inset_shadow(canvas, &inside, shadow);
    }
    borders(canvas, &style.borders, outer, &inside);
}

pub fn outline(canvas: &Canvas, style: &Style, outer: &RRect) {
    let width = style.outline.visible_width();
    if width > 0.0 {
        let around = |distance: f32| {
            // Square corners stay square.
            if outer.is_rect() {
                RRect::new_rect(outer.rect().with_outset((distance, distance)))
            } else {
                outer.with_outset((distance, distance))
            }
        };
        let inside = around(style.outline_offset);
        borders(canvas, &[style.outline; 4], &around(style.outline_offset + width), &inside);
    }
}

fn background(canvas: &Canvas, style: &Style, shape: &RRect, inside: &RRect) {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    if style.background_color.a() > 0 {
        paint.set_color(style.background_color);
        canvas.draw_rrect(shape, &paint);
    }
    for layer in style.backgrounds.iter().rev() {
        paint.set_color(Color::BLACK).set_shader(tiled(layer, *inside.rect()));
        canvas.draw_rrect(shape, &paint);
        paint.set_shader(None);
    }
}

/// Repeats a layer over `area` as its size and position say.
fn tiled(layer: &BackgroundLayer, area: Rect) -> Option<Shader> {
    let side = |length: Option<Length>, whole: f32| length.map_or(whole, |l| l.resolve(whole));
    let (width, height) = (side(layer.size.0, area.width()), side(layer.size.1, area.height()));
    // A percentage aligns the same point of the tile and of the area.
    let place = |at: Length, room: f32| at.px + at.percent * room;
    let x = place(layer.position.0, area.width() - width);
    let y = place(layer.position.1, area.height() - height);
    if layer.size == (None, None) && x == 0.0 && y == 0.0 {
        return gradient::shader(&layer.image, area);
    }
    let tile = Rect::from_wh(width, height);
    let mut recorder = PictureRecorder::new();
    let mut paint = Paint::default();
    paint.set_shader(gradient::shader(&layer.image, tile));
    recorder.begin_recording(tile, false).draw_rect(tile, &paint);
    let picture = recorder.finish_recording_as_picture(None)?;
    let origin = Matrix::translate((area.left + x, area.top + y));
    let mode = |repeats: bool| if repeats { TileMode::Repeat } else { TileMode::Decal };
    Some(picture.to_shader((mode(layer.repeat.0), mode(layer.repeat.1)), FilterMode::Linear, &origin, &tile))
}

fn drop_shadow(canvas: &Canvas, shape: &RRect, shadow: &Shadow) {
    let mut cast = shape.with_outset((shadow.spread, shadow.spread));
    cast.offset((shadow.x, shadow.y));
    canvas.save();
    canvas.clip_rrect(shape, ClipOp::Difference, true);
    canvas.draw_rrect(cast, &blurred(shadow));
    canvas.restore();
}

fn inset_shadow(canvas: &Canvas, shape: &RRect, shadow: &Shadow) {
    let mut hole = shape.with_inset((shadow.spread, shadow.spread));
    hole.offset((shadow.x, shadow.y));
    let reach = shadow.blur * 2.0 + shadow.x.abs() + shadow.y.abs() + shadow.spread.abs() + 1.0;
    let mut frame = PathBuilder::new_with_fill_type(PathFillType::EvenOdd);
    frame.add_rect(shape.rect().with_outset((reach, reach)), None, None);
    frame.add_rrect(hole, None, None);
    canvas.save();
    canvas.clip_rrect(shape, None, true);
    canvas.draw_path(&frame.detach(), &blurred(shadow));
    canvas.restore();
}

fn blurred(shadow: &Shadow) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_color(shadow.color);
    if shadow.blur > 0.0 {
        paint.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, shadow.blur / 2.0, true));
    }
    paint
}

fn borders(canvas: &Canvas, sides: &[BorderSide; 4], outer: &RRect, inner: &RRect) {
    let widths = sides.map(|side| side.visible_width());
    let Some(first) = sides.iter().find(|side| side.visible_width() > 0.0) else { return };
    if sides.iter().any(|side| matches!(side.line, LineStyle::Dashed | LineStyle::Dotted)) {
        return broken(canvas, sides, outer);
    }
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    let mut ring = |side: &BorderSide| {
        paint.set_color(side.color);
        if side.line == LineStyle::Double {
            canvas.draw_drrect(outer, inset(outer, widths.map(|w| w / 3.0)), &paint);
            canvas.draw_drrect(inset(outer, widths.map(|w| w * 2.0 / 3.0)), inner, &paint);
        } else {
            canvas.draw_drrect(outer, inner, &paint);
        }
    };
    let alike = |side: &&BorderSide| (side.color, side.line) == (first.color, first.line);
    if sides.iter().filter(|side| side.visible_width() > 0.0).all(|side| alike(&side)) {
        return ring(first);
    }
    // Differently coloured sides meet along the diagonals of the corners.
    let (o, i) = (outer.rect(), inner.rect());
    let corner = |x: f32, y: f32| Point::new(x, y);
    let quads = [
        [corner(o.left, o.top), corner(o.right, o.top), corner(i.right, i.top), corner(i.left, i.top)],
        [
            corner(o.right, o.top),
            corner(o.right, o.bottom),
            corner(i.right, i.bottom),
            corner(i.right, i.top),
        ],
        [
            corner(o.right, o.bottom),
            corner(o.left, o.bottom),
            corner(i.left, i.bottom),
            corner(i.right, i.bottom),
        ],
        [corner(o.left, o.bottom), corner(o.left, o.top), corner(i.left, i.top), corner(i.left, i.bottom)],
    ];
    for (side, quad) in sides.iter().zip(&quads).filter(|(side, _)| side.visible_width() > 0.0) {
        canvas.save();
        canvas.clip_path(&Path::polygon(quad, true, None, None), None, true);
        ring(side);
        canvas.restore();
    }
}

/// Borders with dashes twice as long as wide, or dots. Round boxes are drawn
/// in one go; on square ones every side starts and ends with a dash.
fn broken(canvas: &Canvas, sides: &[BorderSide; 4], outer: &RRect) {
    let r = outer.rect();
    let round = !outer.is_rect();
    let [top, right, bottom, left] = sides.map(|side| side.visible_width() / 2.0);
    let line = |x0: f32, y0: f32, x1: f32, y1: f32| Path::line((x0, y0), (x1, y1));
    // Dots end where they are round, not where their centre is.
    let end = |i: usize| if sides[i].line == LineStyle::Dotted { sides[i].width / 2.0 } else { 0.0 };
    let lines = [
        line(r.left + end(0), r.top + top, r.right - end(0), r.top + top),
        line(r.right - right, r.top + end(1), r.right - right, r.bottom - end(1)),
        line(r.left + end(2), r.bottom - bottom, r.right - end(2), r.bottom - bottom),
        line(r.left + left, r.top + end(3), r.left + left, r.bottom - end(3)),
    ];
    let whole = Path::rrect(outer.with_inset((top, top)), None);
    let paths = if round { std::slice::from_ref(&whole) } else { &lines[..] };
    for (side, path) in sides.iter().zip(paths).filter(|(side, _)| side.visible_width() > 0.0) {
        let width = side.width;
        let mut paint = Paint::default();
        paint
            .set_anti_alias(true)
            .set_color(side.color)
            .set_style(PaintStyle::Stroke)
            .set_stroke_width(width);
        let length: f32 = ContourMeasureIter::new(path, false, None).map(|c| c.length()).sum();
        match side.line {
            LineStyle::Dashed => {
                let dash = width * if width >= 3.0 { 2.0 } else { 3.0 };
                paint.set_path_effect(PathEffect::dash(&[dash, dash_gap(length, dash, round)], 0.0));
            }
            LineStyle::Dotted => {
                const DOT: f32 = 0.01;
                let steps = (length / (width * 2.0)).round().max(1.0);
                paint.set_stroke_cap(PaintCap::Round);
                paint.set_path_effect(PathEffect::dash(&[DOT, (length - DOT) / steps - DOT], 0.0));
            }
            _ => {}
        }
        canvas.draw_path(path, &paint);
    }
}

/// The gap closest to the dash length that fits a whole number of dashes.
fn dash_gap(length: f32, dash: f32, closed: bool) -> f32 {
    let room = if closed { length } else { length + dash };
    let fewest = (room / (dash * 2.0)).floor();
    let gap = |dashes: f32| (length - dashes * dash) / if closed { dashes } else { dashes - 1.0 };
    let (wide, narrow) = (gap(fewest), gap(fewest + 1.0));
    if narrow <= 0.0 || (wide - dash).abs() < (narrow - dash).abs() { wide.max(0.1) } else { narrow }
}
