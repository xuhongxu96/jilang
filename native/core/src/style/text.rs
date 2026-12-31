//! Properties of text, most of which children inherit.

use anyhow::{Result, bail};
use serde_json::Value;
use skia_safe::Color;

use super::{LineStyle, Property, Style, line_style};
use crate::css::{self, Shadow};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineHeight {
    /// Multiple of the font size.
    Factor(f32),
    Px(f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Case {
    AsWritten,
    Upper,
    Lower,
    /// Every word starts with a capital letter.
    Capitalize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhiteSpace {
    Normal,
    NoWrap,
    Pre,
    PreWrap,
    PreLine,
}

impl WhiteSpace {
    pub fn wraps(self) -> bool {
        matches!(self, Self::Normal | Self::PreWrap | Self::PreLine)
    }

    pub fn keeps_spaces(self) -> bool {
        matches!(self, Self::Pre | Self::PreWrap)
    }

    pub fn keeps_newlines(self) -> bool {
        matches!(self, Self::Pre | Self::PreWrap | Self::PreLine)
    }
}

/// The properties that children inherit.
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub families: Vec<String>,
    pub size: f32,
    pub weight: i32,
    pub italic: bool,
    pub line_height: LineHeight,
    pub letter_spacing: f32,
    pub word_spacing: f32,
    pub align: Align,
    pub case: Case,
    pub white_space: WhiteSpace,
    pub indent: f32,
    /// Breaks lines so that they are about equally long.
    pub balanced: bool,
    pub max_lines: Option<usize>,
    /// Ends text that does not fit with "…".
    pub ellipsis: bool,
    pub color: Color,
    /// Fills the letters instead of `color`.
    pub fill: Option<Color>,
    pub stroke_width: f32,
    pub stroke_color: Option<Color>,
    pub stroke_first: bool,
    pub shadows: Vec<Shadow>,
    pub features: Vec<(String, i32)>,
    pub visible: bool,
}

impl Default for TextStyle {
    /// The document root under the engine's base styles.
    fn default() -> Self {
        Self {
            families: vec!["system-ui".into(), "sans-serif".into()],
            size: 16.0,
            weight: 400,
            italic: false,
            line_height: LineHeight::Factor(1.5),
            letter_spacing: 0.0,
            word_spacing: 0.0,
            align: Align::Left,
            case: Case::AsWritten,
            white_space: WhiteSpace::Normal,
            indent: 0.0,
            balanced: false,
            max_lines: None,
            ellipsis: false,
            color: Color::BLACK,
            fill: None,
            stroke_width: 0.0,
            stroke_color: None,
            stroke_first: false,
            shadows: Vec::new(),
            features: Vec::new(),
            visible: true,
        }
    }
}

impl TextStyle {
    pub fn line_height_px(&self) -> f32 {
        match self.line_height {
            LineHeight::Factor(factor) => factor * self.size,
            LineHeight::Px(px) => px,
        }
    }

    pub fn fill_color(&self) -> Color {
        self.fill.unwrap_or(self.color)
    }

    fn feature(&mut self, tag: &str, value: i32) {
        self.features.push((tag.to_owned(), value));
    }
}

/// Lines under, over and through the text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decoration {
    pub under: bool,
    pub over: bool,
    pub through: bool,
    pub color: Option<Color>,
    pub line: LineStyle,
    pub wavy: bool,
    /// The font's own unless given.
    pub thickness: Option<f32>,
    pub offset: Option<f32>,
}

impl Default for Decoration {
    fn default() -> Self {
        Self {
            under: false,
            over: false,
            through: false,
            color: None,
            line: LineStyle::Solid,
            wavy: false,
            thickness: None,
            offset: None,
        }
    }
}

impl Decoration {
    /// Applies one word of `textDecoration`; false if it is none of them.
    fn word(&mut self, word: &str) -> bool {
        match word {
            "none" => (self.under, self.over, self.through) = (false, false, false),
            "underline" => self.under = true,
            "overline" => self.over = true,
            "line-through" => self.through = true,
            "wavy" => self.wavy = true,
            _ => match line_style(word) {
                Ok(line) => (self.line, self.wavy) = (line, false),
                Err(_) => return false,
            },
        }
        true
    }
}

/// Returns whether the property is one of these.
pub(super) fn set(style: &mut Style, p: &Property) -> Result<bool> {
    let Style { text, decoration, .. } = style;
    let s = p.text;
    match p.key {
        "fontFamily" => {
            text.families =
                css::split_top(s, ',').into_iter().map(|f| f.trim_matches(['"', '\'']).to_owned()).collect();
        }
        "fontWeight" => {
            text.weight = match s {
                "normal" => 400,
                "bold" => 700,
                "bolder" => (text.weight + 300).min(900),
                "lighter" => (text.weight - 300).max(100),
                _ => p.number()? as i32,
            }
        }
        "fontStyle" => text.italic = s == "italic" || s.starts_with("oblique"),
        "fontFeatureSettings" => {
            for feature in css::split_top(s, ',').into_iter().filter(|f| *f != "normal") {
                let (tag, on) = feature.split_once(' ').unwrap_or((feature, "1"));
                let on = match on.trim() {
                    "on" => 1,
                    "off" => 0,
                    n => n.parse()?,
                };
                text.feature(tag.trim_matches(['"', '\'']), on);
            }
        }
        "fontVariant" | "fontVariantNumeric" | "fontVariantCaps" | "fontVariantLigatures" => {
            for word in s.split_whitespace() {
                match word {
                    "normal" => {}
                    "tabular-nums" => text.feature("tnum", 1),
                    "proportional-nums" => text.feature("pnum", 1),
                    "lining-nums" => text.feature("lnum", 1),
                    "oldstyle-nums" => text.feature("onum", 1),
                    "slashed-zero" => text.feature("zero", 1),
                    "ordinal" => text.feature("ordn", 1),
                    "diagonal-fractions" => text.feature("frac", 1),
                    "small-caps" => text.feature("smcp", 1),
                    "all-small-caps" => {
                        text.feature("smcp", 1);
                        text.feature("c2sc", 1);
                    }
                    "no-common-ligatures" | "none" => text.feature("liga", 0),
                    _ => bail!("unknown variant \"{word}\"; try fontFeatureSettings"),
                }
            }
        }
        "fontKerning" => text.feature("kern", (s != "none") as i32),
        "lineHeight" => {
            text.line_height = match p.value {
                Value::Number(_) => LineHeight::Factor(p.number()?),
                _ if s == "normal" => LineHeight::Factor(1.2),
                _ => match s.parse() {
                    Ok(factor) => LineHeight::Factor(factor),
                    Err(_) => LineHeight::Px(p.fixed_length()?.resolve(p.font_size)),
                },
            }
        }
        "letterSpacing" => text.letter_spacing = if s == "normal" { 0.0 } else { p.px()? },
        "wordSpacing" => text.word_spacing = if s == "normal" { 0.0 } else { p.px()? },
        "textAlign" => {
            text.align = match s {
                "left" | "start" | "justify" => Align::Left,
                "center" => Align::Center,
                "right" | "end" => Align::Right,
                _ => bail!("use left, center or right"),
            }
        }
        "textIndent" => text.indent = p.px()?,
        "textTransform" => {
            text.case = match s {
                "none" => Case::AsWritten,
                "uppercase" => Case::Upper,
                "lowercase" => Case::Lower,
                "capitalize" => Case::Capitalize,
                _ => bail!("use uppercase, lowercase, capitalize or none"),
            }
        }
        "whiteSpace" => {
            text.white_space = match s {
                "normal" => WhiteSpace::Normal,
                "nowrap" => WhiteSpace::NoWrap,
                "pre" => WhiteSpace::Pre,
                "pre-wrap" | "break-spaces" => WhiteSpace::PreWrap,
                "pre-line" => WhiteSpace::PreLine,
                _ => bail!("use normal, nowrap, pre, pre-wrap or pre-line"),
            }
        }
        "textWrap" => match s {
            "wrap" | "pretty" | "stable" => text.balanced = false,
            "balance" => text.balanced = true,
            "nowrap" => text.white_space = WhiteSpace::NoWrap,
            _ => bail!("use wrap, nowrap or balance"),
        },
        // Words that are too long for a line break anyway.
        "overflowWrap" | "wordWrap" => {
            if !matches!(s, "normal" | "break-word" | "anywhere") {
                bail!("use normal, break-word or anywhere");
            }
        }
        "textOverflow" => {
            text.ellipsis = match s {
                "ellipsis" => true,
                "clip" => false,
                _ => bail!("use ellipsis or clip"),
            }
        }
        "lineClamp" | "WebkitLineClamp" => {
            text.max_lines = if s == "none" { None } else { Some((p.number()? as usize).max(1)) };
            text.ellipsis = text.max_lines.is_some();
        }
        "visibility" => {
            text.visible = match s {
                "visible" => true,
                "hidden" | "collapse" => false,
                _ => bail!("use visible or hidden"),
            }
        }
        "WebkitTextStroke" => {
            (text.stroke_width, text.stroke_color) = (0.0, None);
            for word in css::split_top(s, ' ') {
                match css::parse_length(word, p.font_size) {
                    Ok(width) => text.stroke_width = width.unwrap_or_default().px,
                    Err(_) => text.stroke_color = Some(css::color(word, p.color)?),
                }
            }
        }
        "WebkitTextStrokeWidth" => text.stroke_width = p.px()?,
        "WebkitTextStrokeColor" => text.stroke_color = Some(p.color()?),
        "WebkitTextFillColor" => text.fill = Some(p.color()?),
        "paintOrder" => text.stroke_first = s.starts_with("stroke"),
        "textShadow" => text.shadows = css::shadows(s, p.color)?,

        "textDecoration" => {
            *decoration = Decoration::default();
            for word in css::split_top(s, ' ') {
                if decoration.word(word) {
                    continue;
                }
                match css::parse_length(word, p.font_size) {
                    Ok(width) => decoration.thickness = width.map(|w| w.px),
                    Err(_) => decoration.color = Some(css::color(word, p.color)?),
                }
            }
        }
        "textDecorationLine" | "textDecorationStyle" => {
            for word in s.split_whitespace() {
                if !decoration.word(word) {
                    bail!("unknown line \"{word}\"");
                }
            }
        }
        "textDecorationColor" => decoration.color = Some(p.color()?),
        "textDecorationThickness" => {
            decoration.thickness = if s == "from-font" { None } else { p.length()?.map(|l| l.px) }
        }
        "textUnderlineOffset" => decoration.offset = p.length()?.map(|l| l.px),
        _ => return Ok(false),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decorations_take_words_in_any_order() {
        let mut d = Decoration::default();
        for word in ["dotted", "underline", "overline"] {
            assert!(d.word(word));
        }
        assert_eq!((d.under, d.over, d.through, d.line), (true, true, false, LineStyle::Dotted));
        assert!(!d.word("red"));
    }
}
