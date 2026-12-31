//! Parsers for the CSS values that styles may contain.

use anyhow::{Context, Result, bail};
use serde_json::Value;
use skia_safe::{Color, Color4f};

use crate::curve::svg_numbers;

/// `calc(percent% + px)`; plain lengths leave one of the two at zero.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Length {
    pub px: f32,
    /// 1.0 is 100%.
    pub percent: f32,
}

impl Length {
    pub const fn px(px: f32) -> Self {
        Self { px, percent: 0.0 }
    }

    pub const fn percent(percent: f32) -> Self {
        Self { px: 0.0, percent }
    }

    pub fn resolve(self, reference: f32) -> f32 {
        self.px + self.percent * reference
    }
}

/// `None` is `auto` (or `none` for the maximum sizes).
pub fn length(value: &Value, font_size: f32) -> Result<Option<Length>> {
    match value {
        Value::Number(n) => Ok(Some(Length::px(n.as_f64().unwrap_or(0.0) as f32))),
        Value::String(s) => parse_length(s, font_size),
        _ => bail!("expected a length, got {value}"),
    }
}

pub fn parse_length(s: &str, font_size: f32) -> Result<Option<Length>> {
    let s = s.trim();
    if matches!(s, "auto" | "none") {
        return Ok(None);
    }
    if let Some(body) = s.strip_prefix("calc(").and_then(|s| s.strip_suffix(')')) {
        return calc(body, font_size).map(Some);
    }
    let split = s.find(|c: char| c.is_ascii_alphabetic() || c == '%').unwrap_or(s.len());
    let number: f32 = s[..split].trim().parse().with_context(|| format!("\"{s}\" is not a length"))?;
    Ok(Some(match &s[split..] {
        "" | "px" => Length::px(number),
        "%" => Length::percent(number / 100.0),
        "em" => Length::px(number * font_size),
        "rem" => Length::px(number * 16.0),
        unit => bail!("unsupported unit \"{unit}\" in \"{s}\"; use px, %, em, vw or vh"),
    }))
}

/// Lengths separated by spaces.
pub fn lengths(s: &str, font_size: f32) -> Result<Vec<Option<Length>>> {
    split_top(s, ' ').into_iter().map(|t| parse_length(t, font_size)).collect()
}

/// Replaces `50vw` and the like by pixels.
pub fn viewport(s: &str, (width, height): (f32, f32)) -> String {
    let units = [("vw", width), ("vh", height), ("vmin", width.min(height)), ("vmax", width.max(height))];
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit() || c == '.') {
        let attached = rest[..start].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '#'));
        let length = rest[start..].find(|c: char| !c.is_ascii_digit() && c != '.');
        let end = length.map_or(rest.len(), |length| start + length);
        let word = rest[end..].find(|c: char| !c.is_ascii_alphabetic()).map_or(rest.len(), |l| end + l);
        let unit = units.iter().find(|(unit, _)| !attached && *unit == &rest[end..word]);
        out.push_str(&rest[..start]);
        match (unit, rest[start..end].parse::<f32>()) {
            (Some((_, whole)), Ok(number)) => out.push_str(&format!("{}px", number / 100.0 * whole)),
            _ => out.push_str(&rest[start..word]),
        }
        rest = &rest[word..];
    }
    out + rest
}

/// Sums whose terms are lengths, optionally divided or multiplied by numbers.
fn calc(body: &str, font_size: f32) -> Result<Length> {
    let mut sum = Length::default();
    let mut sign = 1.0;
    let mut term: Option<Length> = None;
    let mut factor = None;
    for token in body.split_whitespace() {
        match token {
            "+" | "-" => {
                let t = term.take().context("calc() has an operator without a value")?;
                sum = Length { px: sum.px + sign * t.px, percent: sum.percent + sign * t.percent };
                sign = if token == "+" { 1.0 } else { -1.0 };
            }
            "*" | "/" => factor = Some(token),
            _ => {
                let value = parse_length(token, font_size)?.context("auto inside calc()")?;
                term = Some(match (term, factor.take()) {
                    (Some(t), Some(op)) => {
                        let by = if op == "*" { value.px } else { 1.0 / value.px };
                        Length { px: t.px * by, percent: t.percent * by }
                    }
                    _ => value,
                });
            }
        }
    }
    let t = term.context("empty calc()")?;
    Ok(Length { px: sum.px + sign * t.px, percent: sum.percent + sign * t.percent })
}

pub fn number(value: &Value) -> Result<f32> {
    match value {
        Value::Number(n) => Ok(n.as_f64().unwrap_or(0.0) as f32),
        Value::String(s) => s.trim().parse().with_context(|| format!("\"{s}\" is not a number")),
        _ => bail!("expected a number, got {value}"),
    }
}

/// Values may be written as numbers where CSS wants text (`fontWeight: 700`).
pub fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

pub fn color(s: &str, current: Color) -> Result<Color> {
    let s = s.trim();
    if s.eq_ignore_ascii_case("currentcolor") || s == "inherit" {
        return Ok(current);
    }
    let [r, g, b, a] =
        csscolorparser::parse(s).with_context(|| format!("\"{s}\" is not a color"))?.to_rgba8();
    Ok(Color::from_argb(a, r, g, b))
}

/// Splits on `separator` outside of parentheses and quotes.
pub fn split_top(s: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0, 0);
    let mut quote = None;
    for (i, c) in s.char_indices() {
        match c {
            _ if quote == Some(c) => quote = None,
            _ if quote.is_some() => {}
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if depth == 0 && c == separator => {
                parts.push(s[start..i].trim());
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(s[start..].trim());
    parts.retain(|part| !part.is_empty());
    parts
}

/// `name(arguments)` calls of a value such as `rotate(3deg) scale(2)`.
pub fn calls(s: &str) -> Result<Vec<(&str, &str)>> {
    split_top(s, ' ')
        .into_iter()
        .map(|call| {
            let (name, rest) =
                call.split_once('(').with_context(|| format!("\"{call}\" is not a function"))?;
            Ok((name, rest.strip_suffix(')').unwrap_or(rest)))
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Color,
    pub inset: bool,
}

pub fn shadows(s: &str, current: Color) -> Result<Vec<Shadow>> {
    if s.trim() == "none" {
        return Ok(Vec::new());
    }
    split_top(s, ',').into_iter().map(|part| shadow(part, current)).collect()
}

pub fn shadow(s: &str, current: Color) -> Result<Shadow> {
    let mut lengths = Vec::new();
    let mut tint = current;
    let mut inset = false;
    for token in split_top(s, ' ') {
        if token == "inset" {
            inset = true;
        } else if let Ok(Some(length)) = parse_length(token, 0.0) {
            lengths.push(length.px);
        } else {
            tint = color(token, current)?;
        }
    }
    let at = |i: usize| lengths.get(i).copied().unwrap_or(0.0);
    Ok(Shadow { x: at(0), y: at(1), blur: at(2), spread: at(3), color: tint, inset })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
    pub shape: GradientShape,
    pub stops: Vec<(Option<Length>, Color4f)>,
    pub repeating: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GradientShape {
    /// Clockwise from "to top", in degrees.
    Linear(f32),
    /// Towards a corner: right or left, bottom or top (1 or -1).
    Corner(f32, f32),
    /// Turns clockwise around a point, from an angle like the one above.
    Conic {
        from: f32,
        x: Length,
        y: Length,
    },
    Radial {
        size: RadialSize,
        x: Length,
        y: Length,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RadialSize {
    Reaching {
        farthest: bool,
        corner: bool,
        /// With one radius instead of the proportions of the box.
        circle: bool,
    },
    Radii(Length, Length),
}

pub fn gradient(name: &str, arguments: &str, current: Color) -> Result<Gradient> {
    let (repeating, kind) = match name.strip_prefix("repeating-") {
        Some(kind) => (true, kind),
        None => (false, name),
    };
    let mut parts = split_top(arguments, ',');
    let first = parts.first().copied().context("empty gradient")?;
    let shape = match kind {
        "linear-gradient" => {
            let shape = match first.strip_prefix("to ") {
                Some(side) => Some(match side.trim() {
                    "top" => GradientShape::Linear(0.0),
                    "right" => GradientShape::Linear(90.0),
                    "bottom" => GradientShape::Linear(180.0),
                    "left" => GradientShape::Linear(270.0),
                    corner => {
                        let towards = |end: &str| if corner.contains(end) { 1.0 } else { -1.0 };
                        GradientShape::Corner(towards("right"), towards("bottom"))
                    }
                }),
                None => angle(first).ok().map(GradientShape::Linear),
            };
            if shape.is_some() {
                parts.remove(0);
            }
            shape.unwrap_or(GradientShape::Linear(180.0))
        }
        "conic-gradient" => {
            let (mut from, mut at) = (0.0, (Length::percent(0.5), Length::percent(0.5)));
            if first.starts_with("from ") || first.starts_with("at ") {
                let (start, position) = first.split_once("at ").unwrap_or((first, ""));
                if let Some(start) = start.trim().strip_prefix("from ") {
                    from = angle(start)?;
                }
                if !position.is_empty() {
                    at = point(position)?;
                }
                parts.remove(0);
            }
            GradientShape::Conic { from, x: at.0, y: at.1 }
        }
        "radial-gradient" => {
            let (mut size, mut x, mut y) = (FARTHEST_CORNER, Length::percent(0.5), Length::percent(0.5));
            let (form, position) = first.split_once("at ").unwrap_or((first, ""));
            if let Some(form) = radial_size(form.trim())?
                && !first.is_empty()
            {
                size = form;
                (x, y) = if position.is_empty() { (x, y) } else { point(position)? };
                parts.remove(0);
            }
            GradientShape::Radial { size, x, y }
        }
        _ => bail!("unsupported image \"{name}()\"; use a color, or a linear, radial or conic gradient"),
    };
    let mut stops = Vec::new();
    for part in parts {
        let tokens = split_top(part, ' ');
        let tint = Color4f::from(color(tokens[0], current)?);
        if tokens.len() == 1 {
            stops.push((None, tint));
        }
        for position in &tokens[1..] {
            let turned =
                position.ends_with(|c: char| c.is_ascii_alphabetic()).then(|| angle(position).ok()).flatten();
            let at = match turned {
                Some(degrees) => Some(Length::percent(degrees / 360.0)),
                None => parse_length(position, 0.0)?,
            };
            stops.push((at, tint));
        }
    }
    Ok(Gradient { shape, stops, repeating })
}

const FARTHEST_CORNER: RadialSize = RadialSize::Reaching { farthest: true, corner: true, circle: false };

/// `None` if the text is the first colour stop instead.
fn radial_size(s: &str) -> Result<Option<RadialSize>> {
    let mut tokens = split_top(s, ' ');
    let shape = tokens.first().copied().filter(|t| matches!(*t, "circle" | "ellipse"));
    if shape.is_some() {
        tokens.remove(0);
    }
    let circle = shape == Some("circle");
    let extent = tokens.iter().copied().find_map(|t| {
        let (reach, end) = t.split_once('-')?;
        let known = matches!(reach, "closest" | "farthest") && matches!(end, "side" | "corner");
        known.then_some((t, reach == "farthest", end == "corner"))
    });
    tokens.retain(|t| !t.is_empty() && extent.is_none_or(|(extent, ..)| extent != *t));
    let mut radii = Vec::new();
    for token in &tokens {
        match parse_length(token, 0.0) {
            Ok(Some(length)) => radii.push(length),
            _ if shape.is_none() && extent.is_none() => return Ok(None),
            _ => bail!("unsupported gradient size \"{token}\"; use lengths"),
        }
    }
    Ok(Some(match radii[..] {
        [] => match extent {
            Some((_, farthest, corner)) => RadialSize::Reaching { farthest, corner, circle },
            None => RadialSize::Reaching { farthest: true, corner: true, circle },
        },
        [r] => RadialSize::Radii(r, r),
        [rx, ry] => RadialSize::Radii(rx, ry),
        _ => bail!("a gradient has at most two radii"),
    }))
}

/// Whether a word is part of a position or size.
pub fn is_position(word: &str, font_size: f32) -> bool {
    matches!(word, "left" | "right" | "top" | "bottom" | "center" | "cover" | "contain")
        || word != "none" && parse_length(word, font_size).is_ok()
}

/// Positions such as `50% 20px`, `center top` or `top`.
pub fn point(s: &str) -> Result<(Length, Length)> {
    let (mut x, mut y) = (None, None);
    let mut plain = Vec::new();
    for token in split_top(s, ' ') {
        match token {
            "left" => x = Some(Length::percent(0.0)),
            "right" => x = Some(Length::percent(1.0)),
            "top" => y = Some(Length::percent(0.0)),
            "bottom" => y = Some(Length::percent(1.0)),
            "center" => plain.push(Length::percent(0.5)),
            _ => plain.push(parse_length(token, 0.0)?.context("auto is not a position")?),
        }
    }
    let mut plain = plain.into_iter();
    if x.is_none() {
        x = plain.next();
    }
    if y.is_none() {
        y = plain.next();
    }
    let center = Length::percent(0.5);
    Ok((x.unwrap_or(center), y.unwrap_or(center)))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Transform {
    /// The last one is the depth.
    Translate(Length, Length, f32),
    Scale(f32, f32),
    /// Around an axis, in degrees.
    Rotate([f32; 3], f32),
    Skew(f32, f32),
    /// The distance of the viewer, for the rotations that follow.
    Perspective(f32),
    Matrix([f32; 6]),
}

pub fn transforms(s: &str) -> Result<Vec<Transform>> {
    if s.trim() == "none" {
        return Ok(Vec::new());
    }
    let zero = Length::default();
    calls(s)?
        .into_iter()
        .map(|(name, arguments)| {
            let list = split_top(arguments, ',');
            let len = |i: usize| -> Result<Length> {
                match list.get(i) {
                    Some(s) => Ok(parse_length(s, 0.0)?.unwrap_or_default()),
                    None => Ok(zero),
                }
            };
            let first = *list.first().with_context(|| format!("{name}() needs a value"))?;
            let num = |s: &str| -> Result<f32> {
                Ok(match s.strip_suffix('%') {
                    Some(percent) => percent.parse::<f32>()? / 100.0,
                    None => s.parse()?,
                })
            };
            let turn = |axis: [f32; 3], s: &str| Ok(Transform::Rotate(axis, angle(s)?));
            Ok(match name {
                "translate" => Transform::Translate(len(0)?, len(1)?, 0.0),
                "translate3d" => Transform::Translate(len(0)?, len(1)?, len(2)?.px),
                "translateZ" => Transform::Translate(zero, zero, len(0)?.px),
                "translateX" => Transform::Translate(len(0)?, zero, 0.0),
                "translateY" => Transform::Translate(zero, len(0)?, 0.0),
                "scale" | "scale3d" => Transform::Scale(num(first)?, num(list.get(1).unwrap_or(&first))?),
                "scaleX" => Transform::Scale(num(first)?, 1.0),
                "scaleY" => Transform::Scale(1.0, num(first)?),
                "rotate" | "rotateZ" => return turn([0.0, 0.0, 1.0], first),
                "rotateX" => return turn([1.0, 0.0, 0.0], first),
                "rotateY" => return turn([0.0, 1.0, 0.0], first),
                "rotate3d" => {
                    let last = *list.get(3).context("rotate3d() needs an axis and an angle")?;
                    return turn([num(list[0])?, num(list[1])?, num(list[2])?], last);
                }
                "perspective" => Transform::Perspective(len(0)?.px),
                "matrix" => {
                    let values = list.iter().map(|s| num(s)).collect::<Result<Vec<_>>>()?;
                    let values = values.try_into().ok().context("matrix() needs six numbers")?;
                    Transform::Matrix(values)
                }
                "skew" => {
                    let y = list.get(1).map_or(Ok(0.0), |s| angle(s))?;
                    Transform::Skew(angle(first)?, y)
                }
                "skewX" => Transform::Skew(angle(first)?, 0.0),
                "skewY" => Transform::Skew(0.0, angle(first)?),
                _ => bail!("unsupported transform \"{name}()\""),
            })
        })
        .collect()
}

pub fn angle(s: &str) -> Result<f32> {
    let s = s.trim();
    if let Some(turns) = s.strip_suffix("turn") {
        return Ok(turns.parse::<f32>()? * 360.0);
    }
    if let Some(radians) = s.strip_suffix("rad") {
        return Ok(radians.parse::<f32>()?.to_degrees());
    }
    s.strip_suffix("deg").unwrap_or(s).parse().with_context(|| format!("\"{s}\" is not an angle"))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Filter {
    Blur(f32),
    DropShadow(Shadow),
    Saturate(f32),
    Brightness(f32),
    Contrast(f32),
    Grayscale(f32),
    Sepia(f32),
    Invert(f32),
    HueRotate(f32),
    Opacity(f32),
}

pub fn filters(s: &str, current: Color) -> Result<Vec<Filter>> {
    if s.trim() == "none" {
        return Ok(Vec::new());
    }
    calls(s)?
        .into_iter()
        .map(|(name, argument)| {
            let amount = || -> Result<f32> {
                let length = parse_length(argument, 0.0)?.context("filters need a number")?;
                Ok(length.px + length.percent)
            };
            Ok(match name {
                "blur" => Filter::Blur(amount()?),
                "drop-shadow" => Filter::DropShadow(shadow(argument, current)?),
                "saturate" => Filter::Saturate(amount()?),
                "brightness" => Filter::Brightness(amount()?),
                "contrast" => Filter::Contrast(amount()?),
                "grayscale" => Filter::Grayscale(amount()?),
                "sepia" => Filter::Sepia(amount()?),
                "invert" => Filter::Invert(amount()?),
                "hue-rotate" => Filter::HueRotate(angle(argument)?),
                "opacity" => Filter::Opacity(amount()?),
                _ => bail!("unsupported filter \"{name}()\""),
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClipPath {
    Polygon(Vec<(Length, Length)>),
    Circle {
        radius: Length,
        x: Length,
        y: Length,
    },
    Ellipse {
        rx: Length,
        ry: Length,
        x: Length,
        y: Length,
    },
    /// Top, right, bottom, left, and the corner radius.
    Inset([Length; 4], f32),
    Path(String),
}

pub fn clip_path(s: &str) -> Result<Option<ClipPath>> {
    let s = s.trim();
    if s == "none" {
        return Ok(None);
    }
    let (name, arguments) = calls(s)?.into_iter().next().context("empty clipPath")?;
    let pair = |s: &str| -> Result<Vec<Length>> {
        split_top(s, ' ').into_iter().map(|t| Ok(parse_length(t, 0.0)?.unwrap_or_default())).collect()
    };
    let centered = |s: &str| -> Result<(Vec<Length>, Length, Length)> {
        let (size, position) = s.split_once("at ").unwrap_or((s, "center"));
        let (x, y) = point(position)?;
        Ok((pair(size)?, x, y))
    };
    Ok(Some(match name {
        "polygon" => ClipPath::Polygon(
            split_top(arguments, ',')
                .into_iter()
                .map(|p| {
                    let p = pair(p)?;
                    Ok((*p.first().context("empty point")?, *p.get(1).context("a point needs x and y")?))
                })
                .collect::<Result<_>>()?,
        ),
        "circle" => {
            let (size, x, y) = centered(arguments)?;
            ClipPath::Circle { radius: *size.first().context("circle() needs a radius")?, x, y }
        }
        "ellipse" => {
            let (size, x, y) = centered(arguments)?;
            let rx = *size.first().context("ellipse() needs two radii")?;
            ClipPath::Ellipse { rx, ry: *size.get(1).unwrap_or(&rx), x, y }
        }
        "inset" => {
            let (sides, round) = arguments.split_once("round").unwrap_or((arguments, "0"));
            let radius = parse_length(round, 0.0)?.unwrap_or_default().px;
            ClipPath::Inset(four(&pair(sides)?).context("inset() needs 1 – 4 values")?, radius)
        }
        "path" => ClipPath::Path(arguments.trim_matches(['\'', '"']).to_owned()),
        _ => bail!("unsupported clipPath \"{name}()\""),
    }))
}

/// Expands the 1 – 4 value shorthand to top, right, bottom, left.
pub fn four<T: Copy>(values: &[T]) -> Option<[T; 4]> {
    match *values {
        [a] => Some([a; 4]),
        [a, b] => Some([a, b, a, b]),
        [a, b, c] => Some([a, b, c, b]),
        [a, b, c, d] => Some([a, b, c, d]),
        _ => None,
    }
}

pub fn view_box(s: &str) -> Option<[f32; 4]> {
    let v: Vec<f32> = svg_numbers(s).map(|n| n as f32).collect();
    v.try_into().ok()
}
