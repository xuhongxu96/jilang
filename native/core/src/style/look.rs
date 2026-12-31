//! Properties that change how a box is painted, but not where.

use anyhow::{Context, Result, bail};
use serde_json::Value;
use skia_safe::{BlendMode, Color};

use super::{BackgroundClip, BackgroundLayer, BorderSide, Fit, LineStyle, Property, Style, line_style};
use crate::css::{self, Length};

/// Returns whether the property is one of these.
pub(super) fn set(style: &mut Style, p: &Property) -> Result<bool> {
    let s = p.text;
    match p.key {
        "zIndex" => style.z_index = if s == "auto" { None } else { Some(p.number()? as i32) },
        "opacity" => {
            style.opacity = match s.strip_suffix('%') {
                Some(percent) => percent.parse::<f32>()? / 100.0,
                None => p.number()?,
            }
            .clamp(0.0, 1.0)
        }
        "transform" => style.transform = css::transforms(s)?,
        "transformOrigin" => style.origin = css::point(s)?,
        "filter" => style.filters = css::filters(s, p.color)?,
        "backdropFilter" | "WebkitBackdropFilter" => style.backdrop = css::filters(s, p.color)?,
        "mixBlendMode" => style.blend = blend_mode(s)?,
        "isolation" => style.isolated = s == "isolate",
        "clipPath" => style.clip_path = css::clip_path(s)?,
        "mask" | "maskImage" | "WebkitMask" | "WebkitMaskImage" => {
            style.mask = match css::calls(s) {
                Ok(calls) if calls.len() == 1 => Some(css::gradient(calls[0].0, calls[0].1, p.color)?),
                _ if s == "none" => None,
                _ => bail!("use one gradient"),
            }
        }
        "boxShadow" => style.shadows = css::shadows(s, p.color)?,
        "objectFit" => {
            style.fit = match s {
                "fill" => Fit::Fill,
                "contain" => Fit::Contain,
                "cover" => Fit::Cover,
                "none" => Fit::None,
                "scale-down" => Fit::ScaleDown,
                _ => bail!("use fill, contain, cover, none or scale-down"),
            }
        }
        "objectPosition" => style.fit_position = css::point(s)?,
        _ => return Ok(background(style, p)? || border(style, p)?),
    }
    Ok(true)
}

fn background(style: &mut Style, p: &Property) -> Result<bool> {
    let s = p.text;
    match p.key {
        "background" => {
            style.background_color = Color::TRANSPARENT;
            style.background_clip = BackgroundClip::Border;
            style.backgrounds.clear();
            for layer in css::split_top(s, ',').into_iter().filter(|layer| *layer != "none") {
                background_layer(style, p, layer)?;
            }
        }
        "backgroundColor" => style.background_color = p.color()?,
        "backgroundImage" => {
            style.backgrounds.clear();
            for layer in css::split_top(s, ',').into_iter().filter(|layer| *layer != "none") {
                let image = image(layer, p)?.context("use gradients, or an image node behind the others")?;
                style.backgrounds.push(BackgroundLayer::new(image));
            }
        }
        "backgroundPosition" => each_layer(style, s, |layer, s| {
            layer.position = css::point(s)?;
            Ok(())
        })?,
        "backgroundPositionX" => each_layer(style, s, |layer, s| {
            layer.position.0 = css::point(s)?.0;
            Ok(())
        })?,
        "backgroundPositionY" => each_layer(style, s, |layer, s| {
            layer.position.1 = css::point(&format!("0 {s}")).or_else(|_| css::point(s))?.1;
            Ok(())
        })?,
        "backgroundSize" => {
            // A number is a single length.
            let text = if let Value::Number(n) = p.value { format!("{n}px") } else { s.to_owned() };
            each_layer(style, &text, |layer, s| {
                layer.size = background_size(s, p.font_size)?;
                Ok(())
            })?;
        }
        "backgroundRepeat" => each_layer(style, s, |layer, s| {
            layer.repeat = repeat(s).context("use repeat, repeat-x, repeat-y or no-repeat")?;
            Ok(())
        })?,
        "backgroundClip" | "WebkitBackgroundClip" => {
            style.background_clip = match s {
                "border-box" => BackgroundClip::Border,
                "padding-box" => BackgroundClip::Padding,
                "content-box" => BackgroundClip::Content,
                "text" => BackgroundClip::Text,
                _ => bail!("use border-box, padding-box, content-box or text"),
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// The values of a list belong to the layers in turn, over and over.
fn each_layer(
    style: &mut Style,
    s: &str,
    apply: impl Fn(&mut BackgroundLayer, &str) -> Result<()>,
) -> Result<()> {
    let values = css::split_top(s, ',');
    style.backgrounds.iter_mut().zip(values.iter().cycle()).try_for_each(|(layer, value)| apply(layer, value))
}

fn image(s: &str, p: &Property) -> Result<Option<css::Gradient>> {
    if !s.contains("gradient(") {
        return Ok(None);
    }
    let (name, arguments) = css::calls(s)?[0];
    css::gradient(name, arguments, p.color).map(Some)
}

/// One layer of the shorthand: `<gradient> <position> / <size> <repeat>` or a color.
fn background_layer(style: &mut Style, p: &Property, s: &str) -> Result<()> {
    let mut layer = None;
    let mut position = Vec::new();
    let mut size = Vec::new();
    let mut tiling = Vec::new();
    let mut after_slash = false;
    for word in css::split_top(s, ' ') {
        if let Some(image) = image(word, p)? {
            layer = Some(BackgroundLayer::new(image));
        } else if word == "/" {
            after_slash = true;
        } else if repeat(word).is_some() {
            tiling.push(word);
        } else if css::is_position(word, p.font_size) {
            if after_slash { size.push(word) } else { position.push(word) }
        } else {
            style.background_color = color(word, p)?;
        }
    }
    let Some(mut layer) = layer else { return Ok(()) };
    if !position.is_empty() {
        layer.position = css::point(&position.join(" "))?;
    }
    if !size.is_empty() {
        layer.size = background_size(&size.join(" "), p.font_size)?;
    }
    if !tiling.is_empty() {
        layer.repeat = repeat(&tiling.join(" ")).context("unknown repetition")?;
    }
    style.backgrounds.push(layer);
    Ok(())
}

fn color(word: &str, p: &Property) -> Result<Color> {
    css::color(word, p.color)
}

fn background_size(s: &str, font_size: f32) -> Result<(Option<Length>, Option<Length>)> {
    if matches!(s, "cover" | "contain") {
        return Ok((None, None));
    }
    match css::lengths(s, font_size)?[..] {
        [w] => Ok((w, w)),
        [w, h] => Ok((w, h)),
        _ => bail!("expected one or two lengths"),
    }
}

fn repeat(s: &str) -> Option<(bool, bool)> {
    let one = |s: &str| match s {
        "repeat" => Some(true),
        "no-repeat" => Some(false),
        _ => None,
    };
    match s {
        "repeat-x" => Some((true, false)),
        "repeat-y" => Some((false, true)),
        _ => {
            let (x, y) = s.split_once(' ').unwrap_or((s, s));
            Some((one(x)?, one(y)?))
        }
    }
}

fn border(style: &mut Style, p: &Property) -> Result<bool> {
    let s = p.text;
    match p.key {
        "border" => style.borders = [side(p)?; 4],
        "borderWidth" => {
            for (side, width) in style.borders.iter_mut().zip(p.sides()?) {
                side.width = width.unwrap_or_default().px;
            }
        }
        "borderStyle" => {
            let lines = s.split_whitespace().map(line_style).collect::<Result<Vec<_>>>()?;
            let lines = css::four(&lines).context("expected 1 – 4 styles")?;
            for (side, line) in style.borders.iter_mut().zip(lines) {
                side.line = line;
            }
        }
        "borderColor" => {
            let colors =
                css::split_top(s, ' ').into_iter().map(|c| color(c, p)).collect::<Result<Vec<_>>>()?;
            let colors = css::four(&colors).context("expected 1 – 4 colors")?;
            for (side, color) in style.borders.iter_mut().zip(colors) {
                side.color = color;
            }
        }
        "outline" => style.outline = side(p)?,
        "outlineWidth" => style.outline.width = p.px()?,
        "outlineStyle" => style.outline.line = line_style(s)?,
        "outlineColor" => style.outline.color = p.color()?,
        "outlineOffset" => style.outline_offset = p.px()?,
        "borderRadius" => {
            let radii = |s: &str| -> Result<[Length; 4]> {
                let list: Vec<_> =
                    css::lengths(s, p.font_size)?.into_iter().map(Option::unwrap_or_default).collect();
                css::four(&list).context("expected 1 – 4 radii")
            };
            let (x, y) = s.split_once('/').unwrap_or((s, s));
            let (x, y) = (radii(x)?, radii(y)?);
            style.radii = std::array::from_fn(|i| (x[i], y[i]));
        }
        "borderTopLeftRadius" | "borderStartStartRadius" => style.radii[0] = corner(p)?,
        "borderTopRightRadius" | "borderStartEndRadius" => style.radii[1] = corner(p)?,
        "borderBottomRightRadius" | "borderEndEndRadius" => style.radii[2] = corner(p)?,
        "borderBottomLeftRadius" | "borderEndStartRadius" => style.radii[3] = corner(p)?,
        key => {
            let sides = [("borderTop", 0), ("borderRight", 1), ("borderBottom", 2), ("borderLeft", 3)];
            let Some((detail, i)) = sides.iter().find_map(|(name, i)| Some((key.strip_prefix(name)?, *i)))
            else {
                return Ok(false);
            };
            match detail {
                "" => style.borders[i] = side(p)?,
                "Width" => style.borders[i].width = p.px()?,
                "Style" => style.borders[i].line = line_style(s)?,
                "Color" => style.borders[i].color = p.color()?,
                _ => return Ok(false),
            }
        }
    }
    Ok(true)
}

fn corner(p: &Property) -> Result<(Length, Length)> {
    let (x, y) = p.pair()?;
    Ok((x.unwrap_or_default(), y.unwrap_or_default()))
}

fn side(p: &Property) -> Result<BorderSide> {
    let mut side = BorderSide { width: 3.0, color: p.color, line: LineStyle::None };
    for word in css::split_top(p.text, ' ') {
        if let Ok(line) = line_style(word) {
            side.line = line;
        } else if let Ok(Some(width)) = css::parse_length(word, p.font_size) {
            side.width = width.px;
        } else {
            side.color = color(word, p)?;
        }
    }
    Ok(side)
}

fn blend_mode(s: &str) -> Result<BlendMode> {
    Ok(match s {
        "normal" => BlendMode::SrcOver,
        "multiply" => BlendMode::Multiply,
        "screen" => BlendMode::Screen,
        "overlay" => BlendMode::Overlay,
        "darken" => BlendMode::Darken,
        "lighten" => BlendMode::Lighten,
        "color-dodge" => BlendMode::ColorDodge,
        "color-burn" => BlendMode::ColorBurn,
        "hard-light" => BlendMode::HardLight,
        "soft-light" => BlendMode::SoftLight,
        "difference" => BlendMode::Difference,
        "exclusion" => BlendMode::Exclusion,
        "hue" => BlendMode::Hue,
        "saturation" => BlendMode::Saturation,
        "color" => BlendMode::Color,
        "luminosity" => BlendMode::Luminosity,
        "plus-lighter" => BlendMode::Plus,
        _ => bail!("unknown blend mode"),
    })
}
