//! Lays out and draws the frames of a resolved video. The input is the plain
//! JSON that the TypeScript resolver produces; the output goes to any Skia
//! canvas. Preview and export share this crate, so they show the same pixels.

pub mod animate;
pub mod assets;
pub mod cache;
pub mod css;
pub mod curve;
pub mod easing;
pub mod element;
pub mod fonts;
pub mod layout;
pub mod nodes;
pub mod paint;
pub mod provision;
pub mod proxy;
pub mod renderer;
pub mod sound;
pub mod spec;
pub mod style;
pub mod text;

pub use renderer::Renderer;
pub use spec::Video;
