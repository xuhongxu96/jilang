//! One module per component type. Each prepares its props once, then reports
//! what changes over time and paints itself into its box.

pub mod captions;
pub mod image;
pub mod lottie;
pub mod movie;
pub mod pencil;
pub mod reveal;
pub mod shape;
pub mod text;

use std::hash::Hasher;

use anyhow::{Context as _, Result, bail};
use serde::de::DeserializeOwned;
use skia_safe::{Canvas, Rect};

use crate::{
    animate::Pose,
    assets::Assets,
    layout::Placed,
    spec::{Node, StyleMap},
    style::Style,
};

pub enum Content {
    /// Any box that only holds children.
    Container,
    Text(text::Text),
    Image(image::Image),
    Shape(shape::Shape),
    Lottie(lottie::Lottie),
    Movie(movie::Movie),
    /// Takes no space (audio).
    Nothing,
}

/// The moment being drawn, from the node's point of view.
pub struct Moment<'a> {
    pub frame: i32,
    pub fps: f64,
    pub pose: Pose,
    pub assets: &'a Assets,
}

impl Moment<'_> {
    pub fn ms(&self) -> f64 {
        self.frame as f64 / self.fps * 1000.0
    }
}

pub fn props<T: DeserializeOwned>(node: &Node) -> Result<T> {
    let object = node.props.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    serde_json::from_value(serde_json::Value::Object(object)).context("invalid props")
}

/// The node's styles, including those its component always sets.
pub fn base_css(node: &Node) -> StyleMap {
    let mut css = StyleMap::new();
    match node.kind.as_str() {
        "stack" => {
            css.insert("display".into(), "grid".into());
            css.insert("placeItems".into(), "center".into());
        }
        "grid" => {
            let columns = node.props.get("columns").and_then(|c| c.as_u64()).unwrap_or(2);
            css.insert("gridTemplateColumns".into(), format!("repeat({columns}, 1fr)").into());
        }
        // Plain pictures never outgrow their container unless told to.
        "image"
            if !["crop", "cropKeyframes", "reveal", "gif"].iter().any(|k| node.props.contains_key(*k)) =>
        {
            css.insert("maxWidth".into(), "100%".into());
        }
        _ => {}
    }
    css.extend(node.css.iter().map(|(k, v)| (k.clone(), v.clone())));
    css
}

pub fn prepare(node: &Node, style: &mut Style, assets: &Assets) -> Result<Content> {
    Ok(match node.kind.as_str() {
        "box" | "row" | "column" | "stack" | "grid" | "badge" | "card" | "banner" => Content::Container,
        "text" => Content::Text(text::Text::new(node, style)?),
        "image" => Content::Image(image::Image::new(node, style, assets)?),
        "shape" => Content::Shape(shape::Shape::new(node, style)?),
        "lottie" => Content::Lottie(lottie::Lottie::new(node)?),
        "video" => Content::Movie(movie::Movie::new(node, assets)?),
        "audio" => Content::Nothing,
        kind => bail!("unknown component type \"{kind}\""),
    })
}

impl Content {
    /// Size of content that has one of its own (images and the like).
    pub fn natural_size(&self) -> Option<(f32, f32)> {
        match self {
            Self::Image(image) => Some(image.natural_size()),
            Self::Lottie(lottie) => Some(lottie.natural_size()),
            Self::Movie(movie) => Some(movie.natural_size()),
            Self::Shape(_) => Some((240.0, 120.0)),
            Self::Container | Self::Text(_) | Self::Nothing => None,
        }
    }

    /// Feeds everything that changes over time (other than the pose) to `hash`.
    pub fn state(&self, moment: &Moment, hash: &mut dyn Hasher) {
        match self {
            Self::Text(text) => text.state(moment, hash),
            Self::Image(image) => image.state(moment, hash),
            Self::Shape(shape) => shape.state(moment, hash),
            Self::Lottie(lottie) => lottie.state(moment, hash),
            Self::Movie(movie) => movie.state(moment, hash),
            Self::Container | Self::Nothing => {}
        }
    }

    /// Paints the shape of a text in black.
    pub fn paint_silhouette(&self, canvas: &Canvas, rect: Rect, placed: &Placed, moment: &Moment) {
        if let Self::Text(text) = self {
            text.paint_silhouette(canvas, rect, placed, moment);
        }
    }

    /// Paints into the content box `rect`.
    pub fn paint(&self, canvas: &Canvas, rect: Rect, style: &Style, placed: &Placed, moment: &Moment) {
        match self {
            Self::Text(text) => text.paint(canvas, rect, style, placed, moment),
            Self::Image(image) => image.paint(canvas, rect, style, moment),
            Self::Shape(shape) => shape.paint(canvas, rect, style, moment),
            Self::Lottie(lottie) => lottie.paint(canvas, rect, moment),
            Self::Movie(movie) => movie.paint(canvas, rect, style, moment),
            Self::Container | Self::Nothing => {}
        }
    }
}
