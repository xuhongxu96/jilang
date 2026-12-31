//! Inline layout. Skia shapes the text and finds the line breaks; lines,
//! baselines and ruby annotations are placed here, following CSS.

use skia_safe::{
    BlurStyle, Canvas, Color, Font, FontHinting, GlyphId, MaskFilter, Paint, PaintCap, PaintJoin, PaintStyle,
    Path, PathBuilder, PathEffect, Point,
    canvas::GlyphPositions,
    font::Edging,
    textlayout::{
        LineMetrics, Paragraph, ParagraphBuilder, ParagraphStyle, PlaceholderAlignment, PlaceholderStyle,
        RectHeightStyle, RectWidthStyle, TextBaseline, TextStyle as ShapeStyle,
    },
};

use crate::{
    fonts::{FontBook, font_style},
    style::{Align, Case, Decoration, LineStyle, TextStyle, WhiteSpace},
};

/// Chrome lays text out in 1/64 px; a line may exceed its box by this much.
const TOLERANCE: f32 = 1.0 / 32.0;

/// One addressable character. Dynamic styles (karaoke) refer to its index.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub text: String,
    /// Annotation above the character; `Some("")` keeps an empty one.
    pub ruby: Option<String>,
    /// Laid out as an inline block, so it neither kerns nor wraps inside.
    pub atomic: bool,
    /// Overrides the weight of the text.
    pub weight: Option<i32>,
}

impl Piece {
    pub fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), ruby: None, atomic: false, weight: None }
    }

    fn is_box(&self) -> bool {
        self.ruby.is_some() || self.atomic
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Inline {
    pub pieces: Vec<Piece>,
    pub style: TextStyle,
    pub ruby: RubyStyle,
    /// Padding above the text, which annotations of the first line may use.
    pub space_above: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RubyStyle {
    /// Pixels; `None` is half of the base size.
    pub size: Option<f32>,
    pub color: Option<Color>,
    pub families: Option<Vec<String>>,
    pub gap: f32,
}

struct Run {
    font: Font,
    glyphs: Vec<GlyphId>,
    points: Vec<Point>,
    pieces: Vec<u32>,
    annotation: bool,
}

pub struct TextLayout {
    runs: Vec<Run>,
    lines: Vec<Line>,
    pub width: f32,
    pub height: f32,
    pub first_baseline: f32,
}

struct Line {
    left: f32,
    right: f32,
    baseline: f32,
}

/// Per-character overrides, evaluated at paint time.
pub trait Paints {
    fn color(&self, piece: usize) -> Color;
    fn annotation_color(&self, piece: usize) -> Color;
    fn lift(&self, _piece: usize) -> f32 {
        0.0
    }
}

/// Whole-pixel ascent and descent, as Chrome rounds them.
#[derive(Debug, Clone, Copy)]
struct Metrics {
    ascent: f32,
    descent: f32,
    gap: f32,
}

fn metrics(book: &FontBook, style: &TextStyle) -> Metrics {
    let typeface = book.primary(&style.families, style.weight, style.italic);
    let family = typeface.family_name();
    let (_, m) = Font::new(typeface, style.size).metrics();
    let (mut ascent, descent) = ((-m.ascent).round(), m.descent.round());
    if matches!(family.as_str(), "Times" | "Helvetica" | "Courier") {
        // These ship metrics that are too tight; WebKit has always padded them.
        ascent += ((ascent + descent) * 0.15 + 0.5).floor();
    }
    Metrics { ascent, descent, gap: m.leading.max(0.0).round() }
}

/// The part of the em square above and below the baseline, which is what ruby
/// is stacked by, unlike lines. Taken from the fonts the glyphs come from.
fn em_box<'a>(fonts: impl Iterator<Item = &'a Font>) -> (f32, f32) {
    fonts.fold((0.0f32, 0.0f32), |(above, below), font| {
        let ascent = typographic_ascent(font) * font.size();
        (above.max(ascent.ceil()), below.max((font.size() - ascent).ceil()))
    })
}

/// Share of the em square that lies above the baseline.
fn typographic_ascent(font: &Font) -> f32 {
    let table = font.typeface().copy_table_data(u32::from_be_bytes(*b"OS/2"));
    let value = |at: usize| {
        let bytes = table.as_ref()?.as_bytes().get(at..at + 2)?;
        Some(i16::from_be_bytes([bytes[0], bytes[1]]) as f32)
    };
    let (ascent, descent) = match (value(68), value(70)) {
        (Some(ascent), Some(descent)) if ascent - descent > 0.0 => (ascent, -descent),
        _ => {
            let (_, m) = font.metrics();
            (-m.ascent, m.descent)
        }
    };
    ascent / (ascent + descent)
}

/// Collapses white space as CSS does and keeps track of the source pieces.
fn processed(inline: &Inline) -> Vec<(String, usize)> {
    let space = inline.style.white_space;
    let mut out: Vec<(String, usize)> = Vec::new();
    let mut after_space = true;
    let mut in_word = false;
    for (i, piece) in inline.pieces.iter().enumerate() {
        if piece.is_box() {
            out.push((String::new(), i));
            after_space = false;
            continue;
        }
        let mut text = String::new();
        for c in piece.text.chars() {
            match c {
                '\n' if space.keeps_newlines() => {
                    text.push('\n');
                    after_space = true;
                }
                ' ' | '\t' | '\n' if !space.keeps_spaces() => {
                    if !after_space {
                        text.push(' ');
                    }
                    after_space = true;
                }
                _ => {
                    match inline.style.case {
                        Case::Upper => text.extend(c.to_uppercase()),
                        Case::Capitalize if !in_word => text.extend(c.to_uppercase()),
                        Case::Lower => text.extend(c.to_lowercase()),
                        Case::AsWritten | Case::Capitalize => text.push(c),
                    }
                    after_space = false;
                }
            }
            in_word = c.is_alphanumeric() || matches!(c, '\'' | '’');
        }
        out.push((text, i));
    }
    if !space.keeps_spaces()
        && let Some((last, _)) = out.last_mut()
        && last.ends_with(' ')
    {
        last.pop();
    }
    out
}

fn shape_style(book: &FontBook, style: &TextStyle, text: &str) -> (ShapeStyle, bool, bool) {
    let selection = book.select(&style.families, style.weight, style.italic, text);
    let mut shape = ShapeStyle::new();
    shape
        .set_font_size(style.size)
        .set_font_families(&selection.names)
        .set_font_style(font_style(style.weight, style.italic))
        .set_letter_spacing(style.letter_spacing)
        .set_word_spacing(style.word_spacing)
        .set_locale("en")
        .set_font_edging(Edging::SubpixelAntiAlias)
        .set_font_hinting(FontHinting::None)
        .set_subpixel(true);
    for (tag, value) in &style.features {
        shape.add_font_feature(tag, *value);
    }
    (shape, selection.fake_bold, selection.fake_italic)
}

fn builder(book: &FontBook, shape: &ShapeStyle) -> ParagraphBuilder {
    limited_builder(book, shape, None, false)
}

fn limited_builder(
    book: &FontBook,
    shape: &ShapeStyle,
    max_lines: Option<usize>,
    ellipsis: bool,
) -> ParagraphBuilder {
    let mut paragraph = ParagraphStyle::new();
    paragraph.set_max_lines(max_lines);
    if ellipsis {
        paragraph.set_ellipsis("…");
    }
    paragraph
        .set_text_style(shape)
        .set_apply_rounding_hack(false)
        .set_letter_spacing_by_css_spec(true)
        .set_fake_missing_font_styles(false)
        .turn_hinting_off();
    let mut builder = ParagraphBuilder::new(&paragraph, book.collection());
    builder.push_style(shape);
    builder
}

fn dress(font: &Font, bold: bool, italic: bool) -> Font {
    let mut font = font.clone();
    // Hinting does not move outlines on macOS, but without it Skia also turns
    // off the smoothing that gives text its usual weight there.
    font.set_edging(Edging::SubpixelAntiAlias).set_hinting(FontHinting::Normal);
    if bold {
        font.set_embolden(true);
    }
    if italic {
        font.set_skew_x(-0.25);
    }
    font
}

/// A character that is placed as a box, with its annotation.
struct Boxed {
    base: Shaped,
    annotation: Option<Shaped>,
    /// Advance in the line.
    width: f32,
    /// How far the annotation reaches over the neighbours.
    before: f32,
    after: f32,
    /// Width of the base and its annotation together.
    column: f32,
}

struct Shaped {
    runs: Vec<(Font, Vec<GlyphId>, Vec<Point>)>,
    width: f32,
}

fn shape(book: &FontBook, style: &TextStyle, text: &str) -> Shaped {
    let (shape, bold, italic) = shape_style(book, style, text);
    let mut paragraph = builder(book, &shape).add_text(text).build();
    paragraph.layout(f32::INFINITY);
    let mut runs = Vec::new();
    paragraph.visit(|_, info| {
        if let Some(info) = info {
            let points = info.positions().iter().map(|p| Point::new(p.x + info.origin().x, p.y)).collect();
            runs.push((dress(info.font(), bold, italic), info.glyphs().to_vec(), points));
        }
    });
    Shaped { runs, width: paragraph.max_intrinsic_width() }
}

fn annotation_style(inline: &Inline) -> TextStyle {
    TextStyle {
        size: inline.ruby.size.unwrap_or(inline.style.size * 0.5),
        families: inline.ruby.families.clone().unwrap_or_else(|| inline.style.families.clone()),
        letter_spacing: 0.0,
        white_space: WhiteSpace::Pre,
        ..inline.style.clone()
    }
}

fn boxes(book: &FontBook, inline: &Inline) -> Vec<Option<Boxed>> {
    let ruby = annotation_style(inline);
    let pieces = &inline.pieces;
    // An annotation may reach over plain neighbours by half its own size.
    let reach = |neighbour: Option<&Piece>| match neighbour {
        Some(piece) if !piece.is_box() && piece.text != "\n" => ruby.size / 2.0,
        _ => 0.0,
    };
    pieces
        .iter()
        .enumerate()
        .map(|(i, piece)| {
            if !piece.is_box() {
                return None;
            }
            let base = shape(book, &inline.style, &piece.text);
            let annotation = piece.ruby.as_deref().filter(|r| !r.is_empty()).map(|r| shape(book, &ruby, r));
            let column = annotation.as_ref().map_or(base.width, |a| a.width.max(base.width));
            let excess = (column - base.width) / 2.0;
            let before = excess.min(reach(i.checked_sub(1).and_then(|i| pieces.get(i))));
            let after = excess.min(reach(pieces.get(i + 1)));
            Some(Boxed { base, annotation, width: column - before - after, before, after, column })
        })
        .collect()
}

pub fn layout(book: &FontBook, inline: &Inline, available: f32) -> TextLayout {
    let (mut paragraph, place) = prepare(book, inline);
    let style = &inline.style;
    if (style.white_space.wraps() || style.ellipsis) && available.is_finite() {
        let width = if style.balanced { balance(&mut paragraph, available) } else { available };
        paragraph.layout(width + TOLERANCE);
    }
    place.lines(&mut paragraph, if available.is_finite() { Some(available) } else { None })
}

fn spacer(width: f32) -> PlaceholderStyle {
    PlaceholderStyle::new(width, 1.0, PlaceholderAlignment::Baseline, TextBaseline::Alphabetic, 1.0)
}

/// The least width that needs no more lines than `available`.
fn balance(paragraph: &mut Paragraph, available: f32) -> f32 {
    paragraph.layout(available + TOLERANCE);
    let lines = paragraph.line_number();
    let (mut narrow, mut wide) = (paragraph.min_intrinsic_width().min(available), available);
    while lines > 1 && wide - narrow > 1.0 {
        let middle = (narrow + wide) / 2.0;
        paragraph.layout(middle + TOLERANCE);
        if paragraph.line_number() > lines { narrow = middle } else { wide = middle }
    }
    wide
}

/// Shapes the text on a single line.
fn prepare<'a>(book: &'a FontBook, inline: &'a Inline) -> (Paragraph, Placement<'a>) {
    let style = &inline.style;
    let texts = processed(inline);
    let boxes = boxes(book, inline);
    let joined: String = texts.iter().map(|(t, _)| t.as_str()).collect();
    let (shape, bold, italic) = shape_style(book, style, &joined);
    let max_lines = if style.ellipsis && !style.white_space.wraps() { Some(1) } else { style.max_lines };
    let ellipsis = style.ellipsis && max_lines.is_some();
    let mut builder = limited_builder(book, &shape, max_lines, ellipsis);
    // Where every piece ends in the shaped text. Glyphs refer to bytes, lines
    // to UTF-16 units.
    let (mut ends, mut line_ends) = (Vec::with_capacity(texts.len()), Vec::with_capacity(texts.len()));
    let (mut offset, mut units) = (0, 0);
    if style.indent > 0.0 {
        builder.add_placeholder(&spacer(style.indent));
        (offset, units) = ('\u{fffc}'.len_utf8(), 1);
    }
    for (text, i) in &texts {
        match &boxes[*i] {
            Some(b) => {
                builder.add_placeholder(&spacer(b.width));
                offset += '\u{fffc}'.len_utf8();
                units += 1;
            }
            None => {
                match inline.pieces[*i].weight {
                    Some(weight) => {
                        let style = TextStyle { weight, ..style.clone() };
                        builder.push_style(&shape_style(book, &style, text).0).add_text(text).pop();
                    }
                    None => {
                        builder.add_text(text);
                    }
                }
                offset += text.len();
                units += text.encode_utf16().count();
            }
        }
        ends.push(offset);
        line_ends.push(units);
    }
    let mut paragraph = builder.build();
    paragraph.layout(f32::INFINITY);
    (paragraph, Placement { book, inline, texts, boxes, ends, line_ends, bold, italic })
}

struct Measured {
    start: usize,
    end: usize,
    left: f32,
    width: f32,
    /// Room for an annotation that cannot reach past the start of the line.
    indent: f32,
    annotated: bool,
}

struct Placement<'a> {
    book: &'a FontBook,
    inline: &'a Inline,
    texts: Vec<(String, usize)>,
    boxes: Vec<Option<Boxed>>,
    ends: Vec<usize>,
    line_ends: Vec<usize>,
    bold: bool,
    italic: bool,
}

impl Placement<'_> {
    fn piece_at(&self, byte: usize) -> usize {
        self.ends.partition_point(|end| *end <= byte).min(self.ends.len().saturating_sub(1))
    }

    /// Spaces at the end of a line count if they are kept and fit.
    fn width(&self, paragraph: &Paragraph, line: &LineMetrics, available: Option<f32>) -> f32 {
        let width = line.width as f32;
        let space = self.inline.style.white_space;
        let ends =
            line.hard_break || line.end_including_newline >= self.line_ends.last().copied().unwrap_or(0);
        if !space.keeps_spaces() || !ends {
            return width;
        }
        let spaces = line.end_excluding_whitespaces..line.end_index;
        let rects = paragraph.get_rects_for_range(spaces, RectHeightStyle::Tight, RectWidthStyle::Tight);
        let full = width + rects.iter().map(|r| r.rect.width()).sum::<f32>();
        match available {
            Some(available) if space.wraps() => full.min(available.max(width)),
            _ => full,
        }
    }

    fn lines(self, paragraph: &mut Paragraph, available: Option<f32>) -> TextLayout {
        let style = &self.inline.style;
        let base = metrics(self.book, style);
        let line_height = style.line_height_px();
        let half_leading = ((line_height - base.ascent - base.descent) / 2.0).floor();
        let (ascent, descent) = (base.ascent + half_leading, line_height - base.ascent - half_leading);
        let ruby = metrics(self.book, &annotation_style(self.inline));

        let (mut shaped, mut advances) = (Vec::new(), Vec::new());
        paragraph.visit(|line, info| {
            if let Some(info) = info {
                // The visitor lends its data for the duration of the call only.
                let pieces: Vec<u32> = info.utf8_starts()[..info.count()]
                    .iter()
                    .map(|byte| self.texts[self.piece_at(*byte as usize)].1 as u32)
                    .collect();
                advances.push(info.advance_x());
                shaped.push((
                    line,
                    info.origin().x,
                    Run {
                        font: dress(info.font(), self.bold, self.italic),
                        glyphs: info.glyphs().to_vec(),
                        points: info.positions().to_vec(),
                        pieces,
                        annotation: false,
                    },
                ));
            }
        });
        let boxed = || self.boxes.iter().flatten();
        let base_fonts =
            shaped.iter().map(|s| &s.2.font).chain(boxed().flat_map(|b| b.base.runs.iter().map(|r| &r.0)));
        let (em_above, em_below) = em_box(base_fonts);
        let annotations = boxed().filter_map(|b| b.annotation.as_ref());
        let (ruby_above, ruby_below) = em_box(annotations.flat_map(|a| a.runs.iter().map(|r| &r.0)));
        // Baseline to baseline, and what the annotation needs above its own.
        // A gap makes the annotation a box with its full line height.
        let gap = self.inline.ruby.gap;
        let (rise, reach) = if gap > 0.0 {
            (em_above + gap + ruby.descent, ruby.ascent + ruby.gap)
        } else {
            (em_above + ruby_below, ruby_above)
        };

        let mut measured: Vec<Measured> = paragraph
            .get_line_metrics()
            .iter()
            .map(|m| Measured {
                start: m.start_index,
                end: m.end_including_newline.max(m.end_index),
                left: m.left as f32,
                width: self.width(paragraph, m, available),
                indent: 0.0,
                annotated: false,
            })
            .collect();
        // Nothing to reach over at the ends of a line.
        for line in &mut measured {
            let inside = |end: &usize| *end > line.start && *end <= line.end;
            let on_line: Vec<_> = self
                .texts
                .iter()
                .zip(&self.line_ends)
                .filter(|(_, end)| inside(end))
                .map(|((_, i), _)| &self.boxes[*i])
                .collect();
            if let Some(Some(first)) = on_line.first() {
                line.indent = first.before;
                line.width += first.before;
            }
            if let Some(Some(last)) = on_line.last() {
                line.width += last.after;
            }
            line.annotated = on_line.iter().any(|b| b.as_ref().is_some_and(|b| b.annotation.is_some()));
        }
        // Skia leaves the ellipsis out of the width of its line.
        if style.ellipsis && paragraph.did_exceed_max_lines() {
            let last = measured.len() - 1;
            let ends = shaped.iter().zip(&advances).filter(|((line, ..), _)| *line == last);
            let end = ends.map(|((_, origin, _), advance)| origin + advance).fold(0.0, f32::max);
            measured[last].width = measured[last].width.max(end - measured[last].left);
        }
        let widest = measured.iter().map(|m| m.width).fold(0.0, f32::max);
        let box_width = available.unwrap_or(widest);

        let mut lines = Vec::new();
        let (mut y, mut spare) = (0.0, self.inline.space_above);
        for m in &measured {
            let missing = if m.annotated { (rise + reach - ascent - spare).max(0.0) } else { 0.0 };
            let left = match style.align {
                Align::Left => 0.0,
                Align::Center => ((box_width - m.width) / 2.0).max(0.0),
                Align::Right => (box_width - m.width).max(0.0),
            };
            lines.push(Line { left, right: left + m.width, baseline: y + missing + ascent });
            y += missing + ascent + descent;
            spare = (descent - em_below).max(0.0);
        }

        let mut runs = Vec::new();
        for (line, origin, mut run) in shaped {
            let Some(at) = lines.get(line) else { continue };
            let dx = origin - measured[line].left + measured[line].indent + at.left;
            for point in &mut run.points {
                *point += Point::new(dx, at.baseline);
            }
            runs.push(run);
        }

        let indents = (style.indent > 0.0) as usize;
        let rects = paragraph.get_rects_for_placeholders().into_iter().skip(indents);
        let boxed = self.texts.iter().enumerate().filter(|(_, (_, i))| self.boxes[*i].is_some());
        for ((k, (_, i)), rect) in boxed.zip(rects) {
            let b = self.boxes[*i].as_ref().expect("filtered");
            let unit = self.line_ends[k] - 1;
            let line = measured.iter().rposition(|m| m.start <= unit).unwrap_or(0);
            let at = &lines[line];
            let x = rect.rect.left - measured[line].left + measured[line].indent + at.left - b.before;
            let mut push = |shaped: &Shaped, x: f32, y: f32, annotation: bool| {
                for (font, glyphs, points) in &shaped.runs {
                    runs.push(Run {
                        font: font.clone(),
                        glyphs: glyphs.clone(),
                        points: points.iter().map(|p| Point::new(p.x + x, p.y + y)).collect(),
                        pieces: vec![*i as u32; glyphs.len()],
                        annotation,
                    });
                }
            };
            push(&b.base, x + (b.column - b.base.width) / 2.0, at.baseline, false);
            if let Some(annotation) = &b.annotation {
                push(annotation, x + (b.column - annotation.width) / 2.0, at.baseline - rise, true);
            }
        }

        TextLayout {
            first_baseline: lines.first().map_or(0.0, |l| l.baseline),
            runs,
            lines,
            width: widest,
            height: y,
        }
    }
}

/// Width of the longest part that cannot wrap.
pub fn min_content(book: &FontBook, inline: &Inline) -> f32 {
    if inline.style.white_space.wraps() {
        // Skia counts the space after a word; lines do not.
        let widest = prepare(book, inline).0.min_intrinsic_width();
        layout(book, inline, widest).width
    } else {
        layout(book, inline, f32::INFINITY).width
    }
}

impl TextLayout {
    pub fn paint(
        &self,
        canvas: &Canvas,
        origin: Point,
        style: &TextStyle,
        paints: &dyn Paints,
        decoration: &Decoration,
    ) {
        for shadow in style.shadows.iter().rev() {
            let mut paint = Paint::default();
            paint.set_anti_alias(true).set_color(shadow.color);
            if shadow.blur > 0.0 {
                paint.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, shadow.blur / 2.0, true));
            }
            let at = origin + Point::new(shadow.x, shadow.y);
            self.glyphs(canvas, at, paints, |_, _| paint.clone());
        }
        let line = |place| self.decorate(canvas, origin, style, decoration, place);
        if decoration.under {
            line(Place::Under);
        }
        if decoration.over {
            line(Place::Over);
        }
        let outline = || {
            let mut paint = Paint::default();
            paint
                .set_anti_alias(true)
                .set_color(style.stroke_color.unwrap_or(style.color))
                .set_style(PaintStyle::Stroke)
                .set_stroke_width(style.stroke_width)
                .set_stroke_join(PaintJoin::Miter);
            self.glyphs(canvas, origin, paints, |_, _| paint.clone());
        };
        let outlined = style.stroke_width > 0.0;
        if outlined && style.stroke_first {
            outline();
        }
        self.paint_glyphs(canvas, origin, paints);
        if outlined && !style.stroke_first {
            outline();
        }
        if decoration.through {
            line(Place::Through);
        }
    }

    pub fn paint_glyphs(&self, canvas: &Canvas, origin: Point, paints: &dyn Paints) {
        self.glyphs(canvas, origin, paints, |_, color| {
            let mut paint = Paint::default();
            paint.set_anti_alias(true).set_color(color);
            paint
        });
    }

    /// Draws every run, split where the paint or the lift changes.
    fn glyphs(
        &self,
        canvas: &Canvas,
        origin: Point,
        paints: &dyn Paints,
        paint: impl Fn(bool, Color) -> Paint,
    ) {
        for run in &self.runs {
            let look = |i: usize| {
                let piece = run.pieces[i] as usize;
                let color = if run.annotation { paints.annotation_color(piece) } else { paints.color(piece) };
                (color, paints.lift(piece))
            };
            let mut start = 0;
            while start < run.glyphs.len() {
                let (color, lift) = look(start);
                let mut end = start + 1;
                while end < run.glyphs.len() && look(end) == (color, lift) {
                    end += 1;
                }
                canvas.draw_glyphs_at(
                    &run.glyphs[start..end],
                    GlyphPositions::Points(&run.points[start..end]),
                    origin + Point::new(0.0, lift),
                    &run.font,
                    &paint(run.annotation, color),
                );
                start = end;
            }
        }
    }

    fn decorate(
        &self,
        canvas: &Canvas,
        origin: Point,
        style: &TextStyle,
        decoration: &Decoration,
        place: Place,
    ) {
        let Some(run) = self.runs.iter().find(|run| !run.annotation) else { return };
        let (_, m) = run.font.metrics();
        let thickness =
            decoration.thickness.or(m.underline_thickness()).unwrap_or(style.size / 10.0).max(1.0);
        let mut paint = Paint::default();
        paint
            .set_anti_alias(true)
            .set_color(decoration.color.unwrap_or(style.color))
            .set_style(PaintStyle::Stroke)
            .set_stroke_width(thickness);
        match decoration.line {
            LineStyle::Dashed => {
                paint.set_path_effect(PathEffect::dash(&[thickness * 3.0, thickness * 2.0], 0.0));
            }
            LineStyle::Dotted => {
                paint.set_stroke_cap(PaintCap::Round);
                paint.set_path_effect(PathEffect::dash(&[0.01, thickness * 2.0], 0.0));
            }
            _ => {}
        }
        for line in &self.lines {
            let y = line.baseline
                + match place {
                    Place::Under => match decoration.offset {
                        Some(offset) => offset + thickness / 2.0,
                        None => m.underline_position().unwrap_or(style.size / 10.0).max(thickness),
                    },
                    Place::Over => m.ascent + thickness / 2.0,
                    Place::Through => m.ascent / 3.0,
                };
            let (from, to) = (origin + Point::new(line.left, y), origin + Point::new(line.right, y));
            if decoration.wavy {
                canvas.draw_path(&wave(from, to.x, thickness), &paint);
                continue;
            }
            canvas.draw_line(from, to, &paint);
            if decoration.line == LineStyle::Double {
                let below = Point::new(0.0, thickness * 2.0);
                canvas.draw_line(from + below, to + below, &paint);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Place {
    Under,
    Over,
    Through,
}

fn wave(from: Point, end: f32, thickness: f32) -> Path {
    let step = thickness * 2.0;
    let mut path = PathBuilder::new();
    path.move_to(from);
    let (mut x, mut side) = (from.x, 1.0);
    while x < end {
        path.quad_to((x + step / 2.0, from.y + side * step), (x + step, from.y));
        x += step;
        side = -side;
    }
    path.detach()
}
