//! Caption pages: spoken tokens, or a hanzi line over its translation.

use std::collections::BTreeMap;

use anyhow::Result;
use serde::Deserialize;
use serde_json::{Value, json};
use skia_safe::Color;

use super::{
    Content,
    text::{Look, RubyProps, Text, Timed},
};
use crate::{
    css,
    element::{Builder, Element, fill},
    spec::{Animation, CaptionPage, CaptionsTrack, Easing, StyleMap},
    style::{Style, TextStyle, Variables, WhiteSpace},
    text::{Inline, Piece, RubyStyle, layout},
};

const FADE_FRAMES: i32 = 6;
const POP_FRAMES: i32 = 5;
const DEFAULT_SIZE: f32 = 105.0;

/// Keys that position the block; everything else styles the text.
const CONTAINER_KEYS: [&str; 9] =
    ["top", "bottom", "left", "right", "width", "height", "padding", "justifyContent", "alignItems"];

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Options {
    highlight_color: Option<String>,
    accent_color: Option<String>,
    token_colors: BTreeMap<String, String>,
    fit_width: Option<f32>,
    translation_color: Option<String>,
    translation_size: Option<f32>,
    translation_weight: Option<Value>,
    translation_gap: Option<f32>,
    caption_entrance: Option<String>,
    text_padding: Option<Value>,
    #[serde(flatten)]
    ruby: RubyProps,
}

struct Palette {
    base: Color,
    highlight: Color,
    accent: Color,
}

pub fn page(builder: &mut Builder, track: &CaptionsTrack, page: &CaptionPage) -> Result<Element> {
    let options: Options = serde_json::from_value(serde_json::to_value(&track.props)?)?;
    let (mut container, mut text) = split(&track.css);
    if let Some(padding) = &options.text_padding {
        text.insert("padding".into(), padding.clone());
    }
    text.entry("color".into()).or_insert_with(|| "white".into());
    text.insert("fontSize".into(), json!(fitted_size(builder, page, &text, &options)?));

    let root = TextStyle::default();
    let none = Variables::new(builder.stage);
    let mut style = Style::parse(&text, &root, &none)?;
    let current = style.text.color;
    let color = |value: &Option<String>, default: Color| match value {
        Some(value) => css::color(value, current),
        None => Ok(default),
    };
    let highlight = color(&options.highlight_color, Color::from_rgb(0x39, 0xe5, 0x08))?;
    let palette = Palette { base: current, highlight, accent: color(&options.accent_color, highlight)? };

    let mut lines = match &page.glyphs {
        Some(_) => {
            let children = bilingual(builder, page, &style, &options, &palette)?;
            style.layout.display = taffy::Display::Flex;
            style.layout.flex_direction = taffy::FlexDirection::Column;
            style.layout.align_items = taffy::AlignItems::CENTER;
            style.layout.gap.height =
                taffy::LengthPercentage::length(options.translation_gap.unwrap_or(14.0));
            builder.element(style, Content::Container, children)
        }
        None => {
            let content = spoken(page, &style, &options, &palette)?;
            builder.element(style, Content::Text(content), Vec::new())
        }
    };
    lines.animations = entrance(page, options.caption_entrance.as_deref() == Some("fade"));

    if !container.contains_key("top") && !container.contains_key("bottom") {
        container.insert("inset".into(), 0.into());
    }
    let container = Style::parse(&container, &root, &none)?;
    let block = builder.element(container, Content::Container, vec![lines]);
    let stage = Style::parse(&fill(&StyleMap::new()), &root, &none)?;
    let mut page_element = builder.element(stage, Content::Container, vec![block]);
    page_element.from = page.from;
    page_element.duration = page.duration_in_frames;
    Ok(page_element)
}

fn split(css: &StyleMap) -> (StyleMap, StyleMap) {
    let mut container: StyleMap = [
        ("position", json!("absolute")),
        ("left", json!(0)),
        ("right", json!(0)),
        ("display", json!("flex")),
        ("justifyContent", json!("center")),
        ("alignItems", json!("center")),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    let mut text = StyleMap::new();
    for (key, value) in css {
        let target = if CONTAINER_KEYS.contains(&key.as_str()) { &mut container } else { &mut text };
        target.insert(key.clone(), value.clone());
    }
    (container, text)
}

/// The wanted size, or whatever keeps the page on one line.
fn fitted_size(builder: &Builder, page: &CaptionPage, css: &StyleMap, options: &Options) -> Result<f32> {
    const SAMPLE: f32 = 100.0;
    let wanted = match css.get("fontSize") {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) as f32,
        _ => DEFAULT_SIZE,
    };
    let mut sample = css.clone();
    sample.insert("fontSize".into(), json!(SAMPLE));
    let mut style = Style::parse(&sample, &TextStyle::default(), &Variables::new(builder.stage))?.text;
    style.white_space = WhiteSpace::Pre;
    let inline = Inline {
        pieces: vec![Piece::plain(&page.text)],
        style,
        ruby: RubyStyle::default(),
        space_above: 0.0,
    };
    let width = layout(&builder.assets.fonts, &inline, f32::INFINITY).width;
    Ok(wanted.min(builder.stage.0 * options.fit_width.unwrap_or(0.9) / width * SAMPLE))
}

/// "pop" springs in, "fade" is calmer. A page that continues the previous one
/// swaps in place.
fn entrance(page: &CaptionPage, fades: bool) -> Vec<Animation> {
    let animation = |preset: &str, start: i32, duration: i32| Animation {
        preset: preset.into(),
        start_frame: start,
        duration_in_frames: duration,
        easing: Easing::Linear,
        direction: None,
        options: BTreeMap::new(),
    };
    let mut list = Vec::new();
    if fades {
        if !page.continued {
            list.push(animation("fadeIn", 0, FADE_FRAMES));
        }
        if page.held_open == Some(false) {
            list.push(animation("fadeOut", page.duration_in_frames - FADE_FRAMES, FADE_FRAMES));
        }
    } else if !page.continued {
        list.push(animation("captionPop", 0, POP_FRAMES));
    }
    list
}

fn timed(color: Color) -> Timed {
    Timed { before: color, during: color, after: color, from_ms: 0.0, to_ms: 0.0, annotation: None }
}

fn spoken(page: &CaptionPage, style: &Style, options: &Options, palette: &Palette) -> Result<Text> {
    let mut rules = Vec::new();
    let mut pieces = Vec::new();
    for token in &page.tokens {
        pieces.push(Piece::plain(&token.text));
        rules.push(match options.token_colors.get(&normalized(&token.text)) {
            Some(color) => timed(css::color(color, palette.base)?),
            None => Timed {
                during: palette.highlight,
                from_ms: token.from_ms - page.start_ms,
                to_ms: token.to_ms - page.start_ms,
                ..timed(palette.base)
            },
        });
    }
    let text = TextStyle { white_space: WhiteSpace::Pre, ..style.text.clone() };
    Ok(Text {
        inline: Inline { pieces, style: text, ruby: RubyStyle::default(), space_above: 0.0 },
        look: Look::Timed(rules),
    })
}

/// Letters and digits only, lower case: how the resolver keys token colours.
fn normalized(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn bilingual(
    builder: &mut Builder,
    page: &CaptionPage,
    style: &Style,
    options: &Options,
    palette: &Palette,
) -> Result<Vec<Element>> {
    let mut pieces = Vec::new();
    let mut rules = Vec::new();
    let ruby = options.ruby.resolve(style)?;
    for glyph in page.glyphs.iter().flatten() {
        pieces
            .push(Piece { ruby: glyph.ruby.clone().filter(|r| !r.is_empty()), ..Piece::plain(&glyph.char) });
        rules.push(if glyph.accent {
            Timed { annotation: Some(palette.accent), ..timed(palette.accent) }
        } else {
            let reached = glyph.from_ms - page.start_ms;
            Timed { after: palette.highlight, from_ms: reached, to_ms: reached, ..timed(palette.base) }
        });
    }
    let centered = TextStyle { align: crate::style::Align::Center, ..style.text.clone() };
    let line = Style::inherit(&centered);
    let text = Text {
        inline: Inline { pieces, style: line.text.clone(), ruby, space_above: 0.0 },
        look: Look::Timed(rules),
    };
    let line = builder.element(line, Content::Text(text), Vec::new());

    let mut translation = centered;
    translation.size = options.translation_size.unwrap_or((style.text.size * 0.5).round());
    if let Some(weight) = &options.translation_weight {
        translation.weight = css::number(weight)? as i32;
    }
    translation.line_height = crate::style::LineHeight::Factor(1.2);
    translation.color = match &options.translation_color {
        Some(color) => css::color(color, palette.base)?,
        None => palette.base,
    };
    let spans = page.translation.as_deref().unwrap_or_default();
    let look = Look::Timed(
        spans.iter().map(|s| timed(if s.accent { palette.accent } else { translation.color })).collect(),
    );
    let pieces = spans.iter().map(|s| Piece::plain(&s.text)).collect();
    let under = Style::inherit(&translation);
    let text = Text {
        inline: Inline { pieces, style: translation, ruby: RubyStyle::default(), space_above: 0.0 },
        look,
    };
    let under = builder.element(under, Content::Text(text), Vec::new());
    Ok(vec![line, under])
}
