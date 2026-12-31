//! Turns a node's CSS map into typed values. The supported keys are listed
//! in the modules below; anything else is an error.

mod layout;
mod look;
mod text;
mod variables;

use anyhow::{Context, Result, bail};
use serde_json::Value;
use skia_safe::{BlendMode, Color};
use taffy::prelude::{Display, LengthPercentage, Position};

pub use text::{Align, Case, Decoration, LineHeight, TextStyle, WhiteSpace};
pub use variables::Variables;

use crate::{
    css::{self, ClipPath, Filter, Gradient, Length, Shadow, Transform},
    spec::StyleMap,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    Fill,
    Contain,
    Cover,
    None,
    ScaleDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineStyle {
    None,
    Solid,
    Dashed,
    Dotted,
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BorderSide {
    pub width: f32,
    pub color: Color,
    pub line: LineStyle,
}

impl BorderSide {
    pub fn visible_width(&self) -> f32 {
        if self.line == LineStyle::None { 0.0 } else { self.width }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundLayer {
    pub image: Gradient,
    pub position: (Length, Length),
    /// `None` is as large as the box.
    pub size: (Option<Length>, Option<Length>),
    pub repeat: (bool, bool),
}

impl BackgroundLayer {
    fn new(image: Gradient) -> Self {
        let zero = Length::default();
        Self { image, position: (zero, zero), size: (None, None), repeat: (true, true) }
    }
}

/// What the background is cut to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundClip {
    Border,
    Padding,
    Content,
    Text,
}

/// Sizes such as `calc(100% - 40px)`, which only the parent's size resolves.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MixedSizes {
    pub size: (Option<Length>, Option<Length>),
    pub min: (Option<Length>, Option<Length>),
    pub max: (Option<Length>, Option<Length>),
}

#[derive(Debug, Clone)]
pub struct Style {
    pub layout: taffy::Style,
    pub mixed: MixedSizes,
    pub order: i32,
    pub text: TextStyle,
    pub z_index: Option<i32>,
    pub opacity: f32,
    pub transform: Vec<Transform>,
    pub origin: (Length, Length),
    pub background_color: Color,
    /// Topmost first.
    pub backgrounds: Vec<BackgroundLayer>,
    pub background_clip: BackgroundClip,
    /// Top, right, bottom, left.
    pub borders: [BorderSide; 4],
    pub outline: BorderSide,
    pub outline_offset: f32,
    /// Horizontal and vertical radius, from the top left corner clockwise.
    pub radii: [(Length, Length); 4],
    pub shadows: Vec<Shadow>,
    pub filters: Vec<Filter>,
    pub backdrop: Vec<Filter>,
    pub blend: BlendMode,
    pub clip_path: Option<ClipPath>,
    pub mask: Option<Gradient>,
    pub clips: bool,
    pub isolated: bool,
    pub fit: Fit,
    pub fit_position: (Length, Length),
    pub decoration: Decoration,
}

/// One property on its way into a style, with what its units refer to.
struct Property<'a> {
    key: &'a str,
    value: &'a Value,
    text: &'a str,
    font_size: f32,
    /// `currentColor`.
    color: Color,
}

impl Property<'_> {
    /// `None` is `auto`.
    fn length(&self) -> Result<Option<Length>> {
        css::length(self.value, self.font_size)
    }

    fn fixed_length(&self) -> Result<Length> {
        self.length()?.context("auto is not allowed here")
    }

    fn px(&self) -> Result<f32> {
        Ok(self.fixed_length()?.px)
    }

    fn number(&self) -> Result<f32> {
        css::number(self.value)
    }

    fn lengths(&self) -> Result<Vec<Option<Length>>> {
        match self.value {
            Value::Number(_) => Ok(vec![self.length()?]),
            _ => css::lengths(self.text, self.font_size),
        }
    }

    /// Top, right, bottom, left.
    fn sides(&self) -> Result<[Option<Length>; 4]> {
        css::four(&self.lengths()?).context("expected 1 – 4 lengths")
    }

    fn pair(&self) -> Result<(Option<Length>, Option<Length>)> {
        match self.lengths()?[..] {
            [a] => Ok((a, a)),
            [a, b] => Ok((a, b)),
            _ => bail!("expected one or two lengths"),
        }
    }

    fn color(&self) -> Result<Color> {
        css::color(self.text, self.color)
    }
}

impl Style {
    /// A block that only passes its parent's text style on.
    pub fn inherit(parent: &TextStyle) -> Self {
        let center = Length::percent(0.5);
        let side = BorderSide { width: 3.0, color: parent.color, line: LineStyle::None };
        Self {
            layout: taffy::Style { display: Display::Block, ..Default::default() },
            mixed: MixedSizes::default(),
            order: 0,
            text: parent.clone(),
            z_index: None,
            opacity: 1.0,
            transform: Vec::new(),
            origin: (center, center),
            background_color: Color::TRANSPARENT,
            backgrounds: Vec::new(),
            background_clip: BackgroundClip::Border,
            borders: [side; 4],
            outline: side,
            outline_offset: 0.0,
            radii: Default::default(),
            shadows: Vec::new(),
            filters: Vec::new(),
            backdrop: Vec::new(),
            blend: BlendMode::SrcOver,
            clip_path: None,
            mask: None,
            clips: false,
            isolated: false,
            fit: Fit::Fill,
            fit_position: (center, center),
            decoration: Decoration::default(),
        }
    }

    pub fn absolute(&self) -> bool {
        self.layout.position == Position::Absolute
    }

    pub fn parse(map: &StyleMap, parent: &TextStyle, variables: &Variables) -> Result<Self> {
        let mut style = Self::inherit(parent);
        let map = variables.substitute(map);
        // `em` lengths and `currentColor` depend on these two.
        if let Some(size) = map.get("fontSize") {
            let size = css::length(size, parent.size)?.context("fontSize cannot be auto")?;
            style.text.size = size.resolve(parent.size);
        }
        if let Some(color) = map.get("color") {
            style.text.color = css::color(&css::text(color), parent.color)?;
        }
        for side in style.borders.iter_mut().chain([&mut style.outline]) {
            side.color = style.text.color;
        }
        // Shorthands come before the longhands that refine them.
        let mut properties: Vec<_> = map.iter().map(|(key, value)| (rank(key), key, value)).collect();
        properties.sort_by_key(|(rank, ..)| *rank);
        for (_, key, value) in properties {
            style.set(key, value).with_context(|| format!("{key}: {}", css::text(value)))?;
        }
        // These apply around `transform`, in this order.
        for key in ["scale", "rotate", "translate"] {
            if let Some(value) = map.get(key).map(css::text).filter(|v| v != "none") {
                let arguments = value.split_whitespace().collect::<Vec<_>>().join(",");
                let outer = css::transforms(&format!("{key}({arguments})")).context(key)?;
                style.transform.splice(0..0, outer);
            }
        }
        let border = |i: usize| LengthPercentage::length(style.borders[i].visible_width());
        style.layout.border =
            taffy::Rect { top: border(0), right: border(1), bottom: border(2), left: border(3) };
        Ok(style)
    }

    fn set(&mut self, key: &str, value: &Value) -> Result<()> {
        let string = css::text(value);
        let property =
            Property { key, value, text: string.trim(), font_size: self.text.size, color: self.text.color };
        let known = text::set(self, &property)?
            || layout::set(self, &property)?
            || look::set(self, &property)?
            || is_handled_elsewhere(key);
        if !known {
            bail!("unsupported style key \"{key}\"");
        }
        Ok(())
    }

    /// Padding above the content, if it does not depend on the parent.
    pub fn padding_top(&self) -> f32 {
        match self.layout.padding.top.expand() {
            taffy::style::ExpandedLengthPercentage::Length(px) => px,
            _ => 0.0,
        }
    }
}

/// Keys that `parse` reads itself, and those without an effect on a picture.
fn is_handled_elsewhere(key: &str) -> bool {
    key.starts_with("--")
        || matches!(
            key,
            "fontSize"
                | "color"
                | "translate"
                | "rotate"
                | "scale"
                | "cursor"
                | "pointerEvents"
                | "userSelect"
                | "WebkitUserSelect"
                | "willChange"
                | "textRendering"
                | "WebkitFontSmoothing"
                | "MozOsxFontSmoothing"
        )
}

/// Properties of a higher rank refine those of a lower one.
fn rank(key: &str) -> usize {
    const SHORTHANDS: [&str; 5] = ["padding", "margin", "border", "background", "textDecoration"];
    const LOGICAL: [&str; 6] =
        ["paddingInline", "paddingBlock", "marginInline", "marginBlock", "insetInline", "insetBlock"];
    const SIDES: [&str; 4] = ["borderTop", "borderRight", "borderBottom", "borderLeft"];
    const REFINING: [&str; 30] = [
        "top",
        "right",
        "bottom",
        "left",
        "rowGap",
        "columnGap",
        "flexGrow",
        "flexShrink",
        "flexBasis",
        "flexDirection",
        "flexWrap",
        "alignItems",
        "justifyItems",
        "alignContent",
        "justifyContent",
        "alignSelf",
        "justifySelf",
        "gridRow",
        "gridColumn",
        "gridTemplateRows",
        "gridTemplateColumns",
        "gridTemplateAreas",
        "overflowX",
        "overflowY",
        "outlineWidth",
        "outlineStyle",
        "outlineColor",
        "paintOrder",
        "textOverflow",
        "whiteSpace",
    ];
    let extends = |s: &&str| key.len() > s.len() && key.starts_with(*s);
    if key.starts_with("grid") && (key.ends_with("Start") || key.ends_with("End")) {
        return 3;
    }
    if LOGICAL.contains(&key) || SIDES.contains(&key) || REFINING.contains(&key) {
        return 1;
    }
    if LOGICAL.iter().any(extends) || SIDES.iter().any(extends) {
        return 3;
    }
    if key.starts_with("backgroundPosition") && key != "backgroundPosition"
        || key.starts_with("WebkitTextStroke") && key != "WebkitTextStroke"
    {
        return 3;
    }
    if SHORTHANDS.iter().any(extends) { 2 } else { 0 }
}

fn line_style(s: &str) -> Result<LineStyle> {
    Ok(match s {
        "none" | "hidden" => LineStyle::None,
        "solid" => LineStyle::Solid,
        "dashed" => LineStyle::Dashed,
        "dotted" => LineStyle::Dotted,
        "double" => LineStyle::Double,
        _ => bail!("use solid, dashed, dotted, double or none"),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn parse(css: Value) -> Result<Style> {
        let map: StyleMap = serde_json::from_value(css).unwrap();
        Style::parse(&map, &TextStyle::default(), &Variables::new((1920.0, 1080.0)))
    }

    /// The TypeScript side checks authors' styles against this list.
    #[test]
    fn supports_every_listed_key() {
        let keys: Vec<String> =
            serde_json::from_str(include_str!("../../../../src/engine/style-keys.json")).unwrap();
        for key in keys {
            let message =
                parse(json!({ (key.as_str()): "?" })).map_or_else(|e| format!("{e:#}"), |_| String::new());
            assert!(!message.contains("unsupported style key"), "{message}");
        }
        assert!(parse(json!({ "colour": "red" })).is_err());
    }

    #[test]
    fn longhands_refine_shorthands() {
        let style = parse(json!({
            "borderTopColor": "#00f", "borderTop": "2px dotted red", "border": "8px solid lime",
            "marginLeft": 5, "marginInline": 7, "margin": 9,
        }))
        .unwrap();
        assert_eq!(style.borders[0].width, 2.0);
        assert_eq!(style.borders[0].line, LineStyle::Dotted);
        assert_eq!(style.borders[0].color, Color::BLUE);
        assert_eq!(style.borders[1].width, 8.0);
        let margin = |px| taffy::LengthPercentageAuto::length(px);
        assert_eq!(style.layout.margin.left, margin(5.0));
        assert_eq!(style.layout.margin.right, margin(7.0));
        assert_eq!(style.layout.margin.top, margin(9.0));
    }

    #[test]
    fn backgrounds_have_layers() {
        let style = parse(json!({
            "background": "linear-gradient(red, blue) 10px 20px / 30px 40px no-repeat, conic-gradient(from 90deg, red, blue 180deg), white",
        }))
        .unwrap();
        let [first, second] = &style.backgrounds[..] else { panic!("two layers") };
        assert_eq!(first.position, (Length::px(10.0), Length::px(20.0)));
        assert_eq!(first.size, (Some(Length::px(30.0)), Some(Length::px(40.0))));
        assert_eq!(first.repeat, (false, false));
        assert_eq!(second.image.stops[1].0, Some(Length::percent(0.5)));
        assert_eq!(style.background_color, Color::WHITE);
    }

    #[test]
    fn lengths_may_depend_on_the_video_or_the_parent() {
        let style = parse(json!({ "height": "50vh", "width": "calc(100% - 40px)" })).unwrap();
        assert_eq!(style.layout.size.height, taffy::Dimension::length(540.0));
        assert_eq!(style.mixed.size.0, Some(Length { px: -40.0, percent: 1.0 }));
    }
}
