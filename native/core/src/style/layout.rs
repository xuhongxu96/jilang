//! Properties that size and place boxes.

use std::{fmt::Debug, str::FromStr};

use anyhow::{Context, Result, anyhow, bail};
use taffy::{
    prelude::{
        AlignItems, Dimension, Display, FlexDirection, FlexWrap, JustifyContent, LengthPercentage,
        LengthPercentageAuto, Position, TaffyAuto,
    },
    style::{
        GridAutoTracks, GridPlacement, GridTemplateArea, GridTemplateAreas, GridTemplateComponent,
        GridTemplateTracks,
    },
};

use super::{Property, Style};
use crate::css::{self, Length};

/// Returns whether the property is one of these.
pub(super) fn set(style: &mut Style, p: &Property) -> Result<bool> {
    let Style { layout, mixed, .. } = style;
    let s = p.text;
    match p.key {
        "display" => {
            layout.display = match s {
                "flex" | "inline-flex" => Display::Flex,
                "grid" | "inline-grid" => Display::Grid,
                "block" | "inline-block" | "inline" => Display::Block,
                "none" => Display::None,
                _ => bail!("use flex, grid, block or none"),
            }
        }
        "position" => {
            layout.position = match s {
                "absolute" | "fixed" => Position::Absolute,
                "relative" | "sticky" => Position::Relative,
                "static" => Position::Static,
                _ => bail!("use absolute, relative or static"),
            }
        }
        "boxSizing" => {
            layout.box_sizing = match s {
                "border-box" => taffy::BoxSizing::BorderBox,
                "content-box" => taffy::BoxSizing::ContentBox,
                _ => bail!("use border-box or content-box"),
            }
        }
        "order" => style.order = p.number()? as i32,

        "width" | "inlineSize" => layout.size.width = dimension(s, p.font_size, &mut mixed.size.0)?,
        "height" | "blockSize" => layout.size.height = dimension(s, p.font_size, &mut mixed.size.1)?,
        "minWidth" => layout.min_size.width = limit(p, &mut mixed.min.0)?,
        "minHeight" => layout.min_size.height = limit(p, &mut mixed.min.1)?,
        "maxWidth" => layout.max_size.width = limit(p, &mut mixed.max.0)?,
        "maxHeight" => layout.max_size.height = limit(p, &mut mixed.max.1)?,
        "aspectRatio" => {
            let (w, h) = s.split_once('/').unwrap_or((s, "1"));
            layout.aspect_ratio = match s {
                "auto" => None,
                _ => Some(w.trim().parse::<f32>()? / h.trim().parse::<f32>()?),
            };
        }

        "inset" => {
            let [top, right, bottom, left] = p.sides()?;
            inset(&mut layout.inset.top, &mut layout.margin.top, top);
            inset(&mut layout.inset.right, &mut layout.margin.right, right);
            inset(&mut layout.inset.bottom, &mut layout.margin.bottom, bottom);
            inset(&mut layout.inset.left, &mut layout.margin.left, left);
        }
        "insetInline" => {
            let (start, end) = p.pair()?;
            inset(&mut layout.inset.left, &mut layout.margin.left, start);
            inset(&mut layout.inset.right, &mut layout.margin.right, end);
        }
        "insetBlock" => {
            let (start, end) = p.pair()?;
            inset(&mut layout.inset.top, &mut layout.margin.top, start);
            inset(&mut layout.inset.bottom, &mut layout.margin.bottom, end);
        }
        "top" | "insetBlockStart" => inset(&mut layout.inset.top, &mut layout.margin.top, p.length()?),
        "right" | "insetInlineEnd" => inset(&mut layout.inset.right, &mut layout.margin.right, p.length()?),
        "bottom" | "insetBlockEnd" => inset(&mut layout.inset.bottom, &mut layout.margin.bottom, p.length()?),
        "left" | "insetInlineStart" => inset(&mut layout.inset.left, &mut layout.margin.left, p.length()?),

        "margin" => {
            let [top, right, bottom, left] = p.sides()?;
            layout.margin = taffy::Rect {
                top: auto(top)?,
                right: auto(right)?,
                bottom: auto(bottom)?,
                left: auto(left)?,
            };
        }
        "marginInline" => {
            let (start, end) = p.pair()?;
            (layout.margin.left, layout.margin.right) = (auto(start)?, auto(end)?);
        }
        "marginBlock" => {
            let (start, end) = p.pair()?;
            (layout.margin.top, layout.margin.bottom) = (auto(start)?, auto(end)?);
        }
        "marginTop" | "marginBlockStart" => layout.margin.top = auto(p.length()?)?,
        "marginRight" | "marginInlineEnd" => layout.margin.right = auto(p.length()?)?,
        "marginBottom" | "marginBlockEnd" => layout.margin.bottom = auto(p.length()?)?,
        "marginLeft" | "marginInlineStart" => layout.margin.left = auto(p.length()?)?,

        "padding" => {
            let [top, right, bottom, left] = p.sides()?;
            layout.padding = taffy::Rect {
                top: fixed(top)?,
                right: fixed(right)?,
                bottom: fixed(bottom)?,
                left: fixed(left)?,
            };
        }
        "paddingInline" => {
            let (start, end) = p.pair()?;
            (layout.padding.left, layout.padding.right) = (fixed(start)?, fixed(end)?);
        }
        "paddingBlock" => {
            let (start, end) = p.pair()?;
            (layout.padding.top, layout.padding.bottom) = (fixed(start)?, fixed(end)?);
        }
        "paddingTop" | "paddingBlockStart" => layout.padding.top = fixed(p.length()?)?,
        "paddingRight" | "paddingInlineEnd" => layout.padding.right = fixed(p.length()?)?,
        "paddingBottom" | "paddingBlockEnd" => layout.padding.bottom = fixed(p.length()?)?,
        "paddingLeft" | "paddingInlineStart" => layout.padding.left = fixed(p.length()?)?,

        "gap" => {
            let (row, column) = p.pair()?;
            layout.gap = taffy::Size { width: fixed(column)?, height: fixed(row)? };
        }
        "rowGap" => layout.gap.height = fixed(p.length()?)?,
        "columnGap" => layout.gap.width = fixed(p.length()?)?,

        "flexFlow" => {
            for word in s.split_whitespace() {
                match direction(word) {
                    Ok(direction) => layout.flex_direction = direction,
                    Err(_) => layout.flex_wrap = wrap(word)?,
                }
            }
        }
        "flexDirection" => layout.flex_direction = direction(s)?,
        "flexWrap" => layout.flex_wrap = wrap(s)?,
        "flex" => {
            (layout.flex_grow, layout.flex_shrink, layout.flex_basis) = match s {
                "none" => (0.0, 0.0, Dimension::auto()),
                "auto" => (1.0, 1.0, Dimension::auto()),
                "initial" => (0.0, 1.0, Dimension::auto()),
                _ => {
                    let parts = css::split_top(s, ' ');
                    let factor = |i: usize| parts.get(i).and_then(|p| p.parse::<f32>().ok());
                    let factors = if factor(1).is_some() { 2 } else { 1 };
                    let basis = match parts.get(factors) {
                        Some(basis) => dimension(basis, p.font_size, &mut None)?,
                        None => Dimension::percent(0.0),
                    };
                    (factor(0).context("flex starts with a number")?, factor(1).unwrap_or(1.0), basis)
                }
            }
        }
        "flexGrow" => layout.flex_grow = p.number()?,
        "flexShrink" => layout.flex_shrink = p.number()?,
        "flexBasis" => layout.flex_basis = dimension(s, p.font_size, &mut None)?,

        "alignItems" => layout.align_items = align(s)?,
        "alignSelf" => layout.align_self = align_self(s)?,
        "alignContent" => layout.align_content = distribute(s)?,
        "justifyItems" => layout.justify_items = align(s)?,
        "justifySelf" => layout.justify_self = align_self(s)?,
        "justifyContent" => layout.justify_content = distribute(s)?,
        "placeItems" => {
            let (block, inline) = twice(s);
            (layout.align_items, layout.justify_items) = (align(block)?, align(inline)?);
        }
        "placeSelf" => {
            let (block, inline) = twice(s);
            (layout.align_self, layout.justify_self) = (align_self(block)?, align_self(inline)?);
        }
        "placeContent" => {
            let (block, inline) = twice(s);
            (layout.align_content, layout.justify_content) = (distribute(block)?, distribute(inline)?);
        }

        "gridTemplateColumns" => {
            (layout.grid_template_columns, layout.grid_template_column_names) = tracks(s)?
        }
        "gridTemplateRows" => (layout.grid_template_rows, layout.grid_template_row_names) = tracks(s)?,
        "gridTemplateAreas" => layout.grid_template_areas = areas(s)?,
        "gridTemplate" => {
            let (rows, columns) = s.split_once('/').context("expected \"rows / columns\"")?;
            (layout.grid_template_rows, layout.grid_template_row_names) = tracks(rows.trim())?;
            (layout.grid_template_columns, layout.grid_template_column_names) = tracks(columns.trim())?;
        }
        "gridAutoRows" => layout.grid_auto_rows = parse::<GridAutoTracks>(&with_px(s))?.0,
        "gridAutoColumns" => layout.grid_auto_columns = parse::<GridAutoTracks>(&with_px(s))?.0,
        "gridAutoFlow" => layout.grid_auto_flow = parse(s)?,
        "gridRow" => layout.grid_row = lines(s)?,
        "gridColumn" => layout.grid_column = lines(s)?,
        "gridRowStart" => layout.grid_row.start = parse(s)?,
        "gridRowEnd" => layout.grid_row.end = parse(s)?,
        "gridColumnStart" => layout.grid_column.start = parse(s)?,
        "gridColumnEnd" => layout.grid_column.end = parse(s)?,
        "gridArea" => {
            let parts: Vec<_> = s.split('/').map(str::trim).collect();
            let side = |start: usize| -> Result<taffy::Line<GridPlacement>> {
                let first = parts.get(start).copied().unwrap_or(implied(parts[0]));
                let last = parts.get(start + 2).copied().unwrap_or(implied(first));
                Ok(taffy::Line { start: parse(first)?, end: parse(last)? })
            };
            (layout.grid_row, layout.grid_column) = (side(0)?, side(1)?);
        }

        "overflow" | "overflowX" | "overflowY" => {
            let clips = match s {
                "hidden" | "clip" => true,
                "visible" => false,
                _ => bail!("use hidden or visible"),
            };
            let overflow = if clips { taffy::Overflow::Hidden } else { taffy::Overflow::Visible };
            if p.key != "overflowY" {
                layout.overflow.x = overflow;
            }
            if p.key != "overflowX" {
                layout.overflow.y = overflow;
            }
            // As in CSS, one hidden axis hides the other as well.
            style.clips = [layout.overflow.x, layout.overflow.y].contains(&taffy::Overflow::Hidden);
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn parse<T: FromStr<Err: Debug>>(s: &str) -> Result<T> {
    s.parse().map_err(|_| anyhow!("\"{s}\" is not understood"))
}

/// Grid tracks may be written as plain numbers, like all lengths.
fn with_px(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit() || c == '.') {
        let attached = rest[..start].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_'));
        let end = rest[start..]
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .map_or(rest.len(), |length| start + length);
        out.push_str(&rest[..end]);
        rest = &rest[end..];
        let unit = rest.starts_with(|c: char| c.is_alphabetic() || c == '%');
        if !attached && !unit && !out.ends_with("repeat(") && !is_count(&out) {
            out.push_str("px");
        }
    }
    out + rest
}

/// Whether the number that ends `s` is the first argument of `repeat()`.
fn is_count(s: &str) -> bool {
    s.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end().ends_with("repeat(")
}

type Tracks = (Vec<GridTemplateComponent<String>>, Vec<Vec<String>>);

fn tracks(s: &str) -> Result<Tracks> {
    if s == "none" {
        return Ok(Default::default());
    }
    let tracks: GridTemplateTracks<String, GridTemplateComponent<String>> = parse(&with_px(s))?;
    Ok((tracks.tracks, tracks.line_names))
}

/// `"a a" "b c"`: one string per row, one name per column.
fn areas(s: &str) -> Result<Option<GridTemplateAreas<String>>> {
    if s == "none" {
        return Ok(None);
    }
    let rows: Vec<Vec<&str>> = s
        .split(['"', '\''])
        .map(|row| row.split_whitespace().collect())
        .filter(|row: &Vec<_>| !row.is_empty())
        .collect();
    let columns = rows.first().context("no areas")?.len();
    if rows.iter().any(|row| row.len() != columns) {
        bail!("every row needs the same number of areas");
    }
    let mut areas: Vec<GridTemplateArea<String>> = Vec::new();
    for (row, names) in rows.iter().enumerate() {
        for (column, name) in names.iter().enumerate().filter(|(_, name)| !name.starts_with('.')) {
            let (row, column) = (row as u16 + 1, column as u16 + 1);
            match areas.iter_mut().find(|area| area.name == *name) {
                Some(area) => {
                    area.row_end = area.row_end.max(row + 1);
                    area.column_end = area.column_end.max(column + 1);
                }
                None => areas.push(GridTemplateArea {
                    name: (*name).to_owned(),
                    row_start: row,
                    row_end: row + 1,
                    column_start: column,
                    column_end: column + 1,
                }),
            }
        }
    }
    Ok(Some(GridTemplateAreas { areas, row_count: rows.len() as u16, column_count: columns as u16 }))
}

/// `1 / 3`, `span 2` or the name of an area.
fn lines(s: &str) -> Result<taffy::Line<GridPlacement>> {
    let (start, end) = s.split_once('/').map_or((s, implied(s)), |(a, b)| (a.trim(), b.trim()));
    Ok(taffy::Line { start: parse(start)?, end: parse(end)? })
}

/// What an omitted line is: the same name, or automatic.
fn implied(line: &str) -> &str {
    if line.starts_with(|c: char| c.is_alphabetic()) && !line.starts_with("span") { line } else { "auto" }
}

fn twice(s: &str) -> (&str, &str) {
    s.split_once(' ').unwrap_or((s, s))
}

const MIXED: &str = "calc() can mix % and px only in sizes and positions";

fn fixed(l: Option<Length>) -> Result<LengthPercentage> {
    let l = l.unwrap_or_default();
    match (l.percent != 0.0, l.px != 0.0) {
        (true, true) => bail!(MIXED),
        (true, false) => Ok(LengthPercentage::percent(l.percent)),
        _ => Ok(LengthPercentage::length(l.px)),
    }
}

fn auto(l: Option<Length>) -> Result<LengthPercentageAuto> {
    match l {
        Some(l) if l.percent != 0.0 && l.px != 0.0 => bail!(MIXED),
        l => Ok(approximate(l)),
    }
}

/// Leaves out the pixels of a mixed length.
fn approximate(l: Option<Length>) -> LengthPercentageAuto {
    match l {
        None => LengthPercentageAuto::AUTO,
        Some(l) if l.percent != 0.0 => LengthPercentageAuto::percent(l.percent),
        Some(l) => LengthPercentageAuto::length(l.px),
    }
}

/// `calc(50% + 10px)` becomes a percentage inset plus a margin.
fn inset(inset: &mut LengthPercentageAuto, margin: &mut LengthPercentageAuto, l: Option<Length>) {
    *inset = approximate(l);
    if let Some(l) = l
        && l.percent != 0.0
        && l.px != 0.0
    {
        *margin = LengthPercentageAuto::length(l.px);
    }
}

fn note_mixed(l: Option<Length>, mixed: &mut Option<Length>) {
    *mixed = l.filter(|l| l.percent != 0.0 && l.px != 0.0);
}

fn limit(p: &Property, mixed: &mut Option<Length>) -> Result<LengthPercentageAuto> {
    let length = p.length()?;
    note_mixed(length, mixed);
    Ok(approximate(length))
}

fn dimension(s: &str, font_size: f32, mixed: &mut Option<Length>) -> Result<Dimension> {
    Ok(match s {
        "fit-content" => Dimension::fit_content(),
        "max-content" => Dimension::max_content(),
        "min-content" => Dimension::min_content(),
        _ => {
            let length = css::parse_length(s, font_size)?;
            note_mixed(length, mixed);
            match length {
                None => Dimension::auto(),
                Some(l) if l.percent != 0.0 => Dimension::percent(l.percent),
                Some(l) => Dimension::length(l.px),
            }
        }
    })
}

fn direction(s: &str) -> Result<FlexDirection> {
    Ok(match s {
        "row" => FlexDirection::Row,
        "column" => FlexDirection::Column,
        "row-reverse" => FlexDirection::RowReverse,
        "column-reverse" => FlexDirection::ColumnReverse,
        _ => bail!("use row, column, row-reverse or column-reverse"),
    })
}

fn wrap(s: &str) -> Result<FlexWrap> {
    Ok(match s {
        "wrap" => FlexWrap::Wrap,
        "nowrap" => FlexWrap::NoWrap,
        "wrap-reverse" => FlexWrap::WrapReverse,
        _ => bail!("use wrap, nowrap or wrap-reverse"),
    })
}

fn align(s: &str) -> Result<AlignItems> {
    Ok(match s {
        "flex-start" => AlignItems::FLEX_START,
        "start" | "left" | "self-start" => AlignItems::START,
        "flex-end" => AlignItems::FLEX_END,
        "end" | "right" | "self-end" => AlignItems::END,
        "center" => AlignItems::CENTER,
        "baseline" => AlignItems::BASELINE,
        "stretch" | "normal" => AlignItems::STRETCH,
        _ => bail!("use flex-start, center, flex-end, baseline or stretch"),
    })
}

fn align_self(s: &str) -> Result<Option<AlignItems>> {
    if s == "auto" { Ok(None) } else { align(s).map(Some) }
}

fn distribute(s: &str) -> Result<JustifyContent> {
    Ok(match s {
        "flex-start" => JustifyContent::FLEX_START,
        "start" | "left" | "normal" => JustifyContent::START,
        "flex-end" => JustifyContent::FLEX_END,
        "end" | "right" => JustifyContent::END,
        "center" => JustifyContent::CENTER,
        "stretch" => JustifyContent::STRETCH,
        "space-between" => JustifyContent::SPACE_BETWEEN,
        "space-around" => JustifyContent::SPACE_AROUND,
        "space-evenly" => JustifyContent::SPACE_EVENLY,
        _ => bail!("use flex-start, center, flex-end, space-between, space-around or space-evenly"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_tracks_may_omit_px() {
        assert_eq!(
            with_px("100 1fr repeat(2, 40) minmax(0, 1fr)"),
            "100px 1fr repeat(2, 40px) minmax(0px, 1fr)"
        );
        assert_eq!(tracks("[a] 100 [b] repeat(3, 1fr)").unwrap().0.len(), 2);
        assert!(tracks("100 banana").is_err());
    }

    #[test]
    fn areas_span_rows_and_columns() {
        let areas = areas(r#""head head" "side main" "side .""#).unwrap().unwrap();
        assert_eq!((areas.row_count, areas.column_count), (3, 2));
        let side = areas.areas.iter().find(|a| a.name == "side").unwrap();
        assert_eq!((side.row_start, side.row_end, side.column_start, side.column_end), (2, 4, 1, 2));
    }
}
