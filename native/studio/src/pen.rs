//! Draws the interface around the video: boxes, labels and what they do when
//! clicked. Everything is drawn again for every picture, so there is no state
//! to keep in step.

use skia_safe::{
    Canvas, Color, FontMgr, FontStyle, Paint, Point, RRect, Rect,
    font_style::{Slant, Weight, Width},
    textlayout::{FontCollection, ParagraphBuilder, ParagraphStyle, TextAlign, TextStyle},
};

pub mod colors {
    use skia_safe::Color;

    pub const BACKGROUND: Color = Color::from_rgb(24, 24, 26);
    pub const PANEL: Color = Color::from_rgb(32, 32, 35);
    pub const RAISED: Color = Color::from_rgb(46, 46, 50);
    pub const HOVER: Color = Color::from_rgb(58, 58, 63);
    pub const LINE: Color = Color::from_rgb(52, 52, 56);
    pub const TEXT: Color = Color::from_rgb(232, 232, 235);
    pub const DIM: Color = Color::from_rgb(150, 150, 157);
    pub const ACCENT: Color = Color::from_rgb(74, 144, 226);
    pub const SCENE: Color = Color::from_rgb(70, 92, 122);
    pub const CAPTION: Color = Color::from_rgb(74, 104, 82);
    pub const SOUND: Color = Color::from_rgb(105, 84, 122);
    pub const ERROR: Color = Color::from_rgb(196, 62, 58);
}

pub struct Label {
    pub size: f32,
    pub color: Color,
    pub bold: bool,
    pub align: TextAlign,
    pub lines: Option<usize>,
}

impl Default for Label {
    fn default() -> Self {
        Self { size: 12.0, color: colors::TEXT, bold: false, align: TextAlign::Left, lines: Some(1) }
    }
}

pub struct Pen<'a, A> {
    pub canvas: &'a Canvas,
    pub mouse: Point,
    fonts: &'a FontCollection,
    zones: Vec<(Rect, A)>,
}

pub fn inside(rect: &Rect, point: Point) -> bool {
    (rect.left..rect.right).contains(&point.x) && (rect.top..rect.bottom).contains(&point.y)
}

pub fn fonts() -> FontCollection {
    let mut fonts = FontCollection::new();
    fonts.set_default_font_manager(FontMgr::new(), None);
    fonts
}

impl<'a, A> Pen<'a, A> {
    pub fn new(canvas: &'a Canvas, mouse: Point, fonts: &'a FontCollection) -> Self {
        Self { canvas, mouse, fonts, zones: Vec::new() }
    }

    /// What a click does where; later zones lie on top.
    pub fn into_zones(self) -> Vec<(Rect, A)> {
        self.zones
    }

    pub fn zone(&mut self, rect: Rect, action: A) {
        self.zones.push((rect, action));
    }

    pub fn hovers(&self, rect: Rect) -> bool {
        inside(&rect, self.mouse)
    }

    pub fn fill(&self, rect: Rect, radius: f32, color: Color) {
        let mut paint = Paint::default();
        paint.set_color(color).set_anti_alias(true);
        self.canvas.draw_rrect(RRect::new_rect_xy(rect, radius, radius), &paint);
    }

    /// Draws text centred vertically in `rect`; what does not fit ends in "…".
    /// Returns the height of the text.
    pub fn label(&self, text: &str, rect: Rect, label: &Label) -> f32 {
        let mut style = TextStyle::new();
        style.set_color(label.color).set_font_size(label.size).set_font_families(&[".AppleSystemUIFont"]);
        let weight = if label.bold { Weight::SEMI_BOLD } else { Weight::NORMAL };
        style.set_font_style(FontStyle::new(weight, Width::NORMAL, Slant::Upright));
        let mut paragraph = ParagraphStyle::new();
        paragraph.set_text_style(&style).set_text_align(label.align);
        if let Some(lines) = label.lines {
            paragraph.set_max_lines(lines).set_ellipsis("…");
        }
        let mut builder = ParagraphBuilder::new(&paragraph, self.fonts);
        builder.add_text(text);
        let mut paragraph = builder.build();
        paragraph.layout(rect.width().max(0.0));
        let top = rect.top + ((rect.height() - paragraph.height()) / 2.0).max(0.0);
        paragraph.paint(self.canvas, (rect.left, top));
        paragraph.height()
    }

    /// Buttons side by side, for values of which one is active.
    pub fn choice<const N: usize>(&mut self, group: Rect, buttons: [(String, bool, A); N]) {
        self.fill(group, 6.0, colors::RAISED);
        let width = group.width() / N as f32;
        for (i, (text, active, action)) in buttons.into_iter().enumerate() {
            let rect = Rect::from_xywh(group.left + i as f32 * width, group.top, width, group.height());
            if active || self.hovers(rect) {
                self.fill(rect, 6.0, if active { colors::ACCENT } else { colors::HOVER });
            }
            self.label(&text, rect, &Label { align: TextAlign::Center, ..Label::default() });
            self.zone(rect, action);
        }
    }

    pub fn button(&mut self, text: &str, rect: Rect, active: bool, action: A) {
        let color = match (active, self.hovers(rect)) {
            (true, _) => colors::ACCENT,
            (false, true) => colors::HOVER,
            (false, false) => colors::RAISED,
        };
        self.fill(rect, 6.0, color);
        self.label(text, rect, &Label { align: TextAlign::Center, ..Label::default() });
        self.zone(rect, action);
    }
}
