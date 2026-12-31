//! Text with ruby annotations and karaoke styling.

use std::hash::Hasher;

use anyhow::Result;
use serde::Deserialize;
use serde_json::Value;
use skia_safe::{Canvas, Color, HSV, Rect};

use super::{Moment, props};
use crate::{
    css,
    layout::Placed,
    spec::{KaraokeRange, Node, Segment},
    style::Style,
    text::{Inline, Paints, Piece, RubyStyle},
};

const DEFAULT_HIGHLIGHT: &str = "#39E508";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct Props {
    segments: Vec<Segment>,
    karaoke_ranges: Vec<KaraokeRange>,
    highlight_color: Option<String>,
    highlight_weight: Option<Value>,
    karaoke_spotlight: Value,
    karaoke_wave: Value,
    karaoke_wave_height: Value,
    karaoke_wave_duration_ms: Value,
    karaoke_wave_rainbow: Value,
    #[serde(flatten)]
    ruby: RubyProps,
}

/// The `ruby*` style keys, which arrive as props.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RubyProps {
    ruby_size: Option<Value>,
    ruby_color: Option<String>,
    ruby_font: Option<String>,
    ruby_gap: Option<Value>,
}

impl RubyProps {
    pub fn resolve(&self, style: &Style) -> Result<RubyStyle> {
        let size = style.text.size;
        let px = |value: &Option<Value>, reference: f32| -> Result<Option<f32>> {
            let Some(value) = value else { return Ok(None) };
            Ok(css::length(value, size)?.map(|l| l.resolve(reference)))
        };
        let annotation = px(&self.ruby_size, size)?.unwrap_or(size * 0.5);
        Ok(RubyStyle {
            size: Some(annotation),
            color: self.ruby_color.as_deref().map(|c| css::color(c, style.text.color)).transpose()?,
            families: self.ruby_font.as_deref().map(|f| {
                css::split_top(f, ',').into_iter().map(|f| f.trim_matches(['"', '\'']).to_owned()).collect()
            }),
            gap: px(&self.ruby_gap, size)?.unwrap_or(0.0),
        })
    }
}

/// JavaScript's idea of a true flag: styles can only hold numbers and strings.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// How the look of single characters follows the clock.
pub enum Look {
    Plain,
    /// Characters change colour once spoken, or only while spoken.
    Highlight {
        ranges: Vec<KaraokeRange>,
        color: Color,
        weight: Option<i32>,
        spotlight: bool,
    },
    Wave {
        ranges: Vec<KaraokeRange>,
        height: f64,
        duration_ms: f64,
        rainbow: bool,
    },
    /// Each piece has its own rule (captions).
    Timed(Vec<Timed>),
}

pub struct Timed {
    pub before: Color,
    pub during: Color,
    pub after: Color,
    pub from_ms: f64,
    pub to_ms: f64,
    pub annotation: Option<Color>,
}

pub struct Text {
    pub inline: Inline,
    pub look: Look,
}

/// The look of every piece at one moment.
struct Now<'a> {
    pieces: Vec<(Color, f32)>,
    text: &'a Text,
}

impl Paints for Now<'_> {
    fn color(&self, piece: usize) -> Color {
        self.pieces[piece].0
    }

    fn annotation_color(&self, piece: usize) -> Color {
        if let Look::Timed(rules) = &self.text.look
            && let Some(color) = rules[piece].annotation
        {
            return color;
        }
        self.text.inline.ruby.color.unwrap_or(self.pieces[piece].0)
    }

    fn lift(&self, piece: usize) -> f32 {
        self.pieces[piece].1
    }
}

/// The same glyphs in black, to cut something else to their shape.
struct Silhouette<'a>(Now<'a>);

impl Paints for Silhouette<'_> {
    fn color(&self, _: usize) -> Color {
        Color::BLACK
    }

    fn annotation_color(&self, _: usize) -> Color {
        Color::BLACK
    }

    fn lift(&self, piece: usize) -> f32 {
        self.0.lift(piece)
    }
}

impl Text {
    pub fn new(node: &Node, style: &Style) -> Result<Self> {
        let p: Props = props(node)?;
        let wave = truthy(&p.karaoke_wave);
        let mut pieces = Vec::new();
        for segment in &p.segments {
            for (i, c) in segment.text.chars().enumerate() {
                let ruby = segment.ruby.as_ref().map(|r| r.get(i).cloned().unwrap_or_default());
                pieces.push(Piece { ruby, atomic: wave && !c.is_whitespace(), ..Piece::plain(c) });
            }
        }
        let positive = |value: &Value, default: f64| match css::number(value) {
            Ok(n) if n != 0.0 => n as f64,
            _ => default,
        };
        let look = if wave {
            Look::Wave {
                ranges: p.karaoke_ranges,
                height: positive(&p.karaoke_wave_height, 18.0),
                duration_ms: positive(&p.karaoke_wave_duration_ms, 320.0),
                rainbow: truthy(&p.karaoke_wave_rainbow),
            }
        } else if p.karaoke_ranges.is_empty() {
            Look::Plain
        } else {
            Look::Highlight {
                ranges: p.karaoke_ranges,
                color: css::color(
                    p.highlight_color.as_deref().unwrap_or(DEFAULT_HIGHLIGHT),
                    style.text.color,
                )?,
                weight: p.highlight_weight.as_ref().map(css::number).transpose()?.map(|w| w as i32),
                spotlight: truthy(&p.karaoke_spotlight),
            }
        };
        Ok(Self {
            inline: Inline {
                pieces,
                style: style.text.clone(),
                ruby: p.ruby.resolve(style)?,
                space_above: style.padding_top(),
            },
            look,
        })
    }

    /// Whether the widths of the characters depend on the clock.
    pub fn reflows(&self) -> bool {
        matches!(self.look, Look::Highlight { weight: Some(_), .. })
    }

    /// The text to lay out at `ms`.
    pub fn inline_at(&self, ms: f64) -> Inline {
        let mut inline = self.inline.clone();
        if let Look::Highlight { ranges, weight: weight @ Some(_), spotlight, .. } = &self.look {
            for (i, piece) in inline.pieces.iter_mut().enumerate() {
                if is_lit(ranges, i, ms, *spotlight) {
                    piece.weight = *weight;
                }
            }
        }
        inline
    }

    fn now(&self, ms: f64) -> Now<'_> {
        let base = self.inline.style.fill_color();
        let count = self.inline.pieces.len();
        let pieces = match &self.look {
            Look::Plain => vec![(base, 0.0); count],
            Look::Highlight { ranges, color, spotlight, .. } => (0..count)
                .map(|i| (if is_lit(ranges, i, ms, *spotlight) { *color } else { base }, 0.0))
                .collect(),
            Look::Wave { ranges, height, duration_ms, rainbow } => {
                let visible: Vec<bool> = self.inline.pieces.iter().map(|p| p.atomic).collect();
                let count_in = |from: usize, to: usize| {
                    visible[from.min(count)..to.min(count)].iter().filter(|v| **v).count()
                };
                let total = count_in(0, count).max(1);
                (0..count)
                    .map(|i| {
                        if !visible[i] {
                            return (base, 0.0);
                        }
                        let lift = range_of(ranges, i).map_or(0.0, |r| {
                            let rank = count_in(r.from_char, i) as f64
                                / count_in(r.from_char, r.to_char).max(1) as f64;
                            let start = r.start_ms + (r.end_ms - r.start_ms).max(1.0) * rank;
                            let t = (ms - start) / duration_ms;
                            if (0.0..=1.0).contains(&t) {
                                -height * (std::f64::consts::PI * t).sin()
                            } else {
                                0.0
                            }
                        });
                        let color = if *rainbow {
                            hsl(5.0 + 320.0 * count_in(0, i + 1) as f32 / total as f32, 0.78, 0.5)
                        } else {
                            base
                        };
                        (color, lift as f32)
                    })
                    .collect()
            }
            Look::Timed(rules) => rules
                .iter()
                .map(|r| {
                    let color = match ms {
                        _ if ms < r.from_ms => r.before,
                        _ if ms < r.to_ms => r.during,
                        _ => r.after,
                    };
                    (color, 0.0)
                })
                .collect(),
        };
        Now { pieces, text: self }
    }

    pub fn state(&self, moment: &Moment, hash: &mut dyn Hasher) {
        if matches!(self.look, Look::Plain) {
            return;
        }
        for (color, lift) in self.now(moment.ms()).pieces {
            hash.write_u32(u32::from_ne_bytes([color.a(), color.r(), color.g(), color.b()]));
            hash.write_u32(lift.to_bits());
        }
    }

    pub fn paint_silhouette(&self, canvas: &Canvas, rect: Rect, placed: &Placed, moment: &Moment) {
        if let Some(layout) = &placed.text {
            let paints = Silhouette(self.now(moment.ms()));
            layout.paint_glyphs(canvas, (rect.left, rect.top).into(), &paints);
        }
    }

    pub fn paint(&self, canvas: &Canvas, rect: Rect, style: &Style, placed: &Placed, moment: &Moment) {
        if let Some(layout) = &placed.text {
            layout.paint(
                canvas,
                (rect.left, rect.top).into(),
                &style.text,
                &self.now(moment.ms()),
                &style.decoration,
            );
        }
    }
}

fn range_of(ranges: &[KaraokeRange], i: usize) -> Option<&KaraokeRange> {
    ranges.iter().find(|r| (r.from_char..r.to_char).contains(&i))
}

fn is_lit(ranges: &[KaraokeRange], i: usize, ms: f64, spotlight: bool) -> bool {
    range_of(ranges, i).is_some_and(|r| ms >= r.start_ms && (!spotlight || ms < r.end_ms))
}

fn hsl(hue: f32, saturation: f32, lightness: f32) -> Color {
    let value = lightness + saturation * lightness.min(1.0 - lightness);
    let s = if value == 0.0 { 0.0 } else { 2.0 * (1.0 - lightness / value) };
    HSV::from((hue % 360.0, s, value)).to_color(255)
}
