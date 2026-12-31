//! The resolved video, exactly as `src/dsl/types.ts` describes it.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

pub type StyleMap = BTreeMap<String, Value>;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Video {
    pub width: i32,
    pub height: i32,
    pub fps: i32,
    pub duration_in_frames: i32,
    pub fonts: Vec<Font>,
    pub tracks: Vec<Track>,
    pub scenes: Vec<Scene>,
}

#[derive(Debug, Deserialize)]
pub struct Font {
    pub family: String,
    pub source: FontSource,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum FontSource {
    Google { name: String, weights: Option<Vec<String>> },
    File { file: String, weight: Option<String>, style: Option<String> },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    pub id: String,
    pub from: i32,
    pub duration_in_frames: i32,
    pub css: StyleMap,
    pub children: Vec<Node>,
    pub transition_after: Option<Transition>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransitionKind {
    Fade,
    Slide,
    Wipe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transition {
    #[serde(rename = "type")]
    pub kind: TransitionKind,
    pub duration_in_frames: i32,
    pub direction: Option<Direction>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    #[serde(rename = "type")]
    pub kind: String,
    pub key: String,
    /// Relative to the parent's window.
    pub from: i32,
    pub duration_in_frames: i32,
    pub css: StyleMap,
    pub props: BTreeMap<String, Value>,
    pub animations: Vec<Animation>,
    pub children: Vec<Node>,
    /// Names the part of the video that begins with this node.
    pub chapter: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Easing {
    Linear,
    In,
    Out,
    InOut,
    Smooth,
    Bouncy,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Animation {
    pub preset: String,
    pub start_frame: i32,
    pub duration_in_frames: i32,
    pub easing: Easing,
    pub direction: Option<Direction>,
    #[serde(default)]
    pub options: BTreeMap<String, f64>,
}

/// One segment of a keyframe chain (image crop rect, morphing curve).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Keyframe {
    pub from: Vec<f64>,
    pub to: Vec<f64>,
    pub start_frame: i32,
    pub duration_in_frames: i32,
    pub easing: Easing,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KaraokeRange {
    pub from_char: usize,
    pub to_char: usize,
    pub start_ms: f64,
    pub end_ms: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Segment {
    pub text: String,
    pub ruby: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Track {
    Audio(AudioTrack),
    Captions(CaptionsTrack),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioTrack {
    pub id: String,
    pub src: String,
    pub volume: f64,
    #[serde(rename = "loop")]
    pub looped: bool,
    pub start_frame: i32,
    pub duration_in_frames: i32,
    pub volume_points: Option<Vec<VolumePoint>>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct VolumePoint {
    pub frame: f64,
    pub volume: f64,
}

#[derive(Debug, Deserialize)]
pub struct CaptionsTrack {
    pub pages: Vec<CaptionPage>,
    pub css: StyleMap,
    pub props: BTreeMap<String, Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionPage {
    pub from: i32,
    pub duration_in_frames: i32,
    pub start_ms: f64,
    pub text: String,
    pub tokens: Vec<CaptionToken>,
    pub glyphs: Option<Vec<CaptionGlyph>>,
    pub translation: Option<Vec<TranslationSpan>>,
    #[serde(default)]
    pub continued: bool,
    pub held_open: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionToken {
    pub text: String,
    pub from_ms: f64,
    pub to_ms: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionGlyph {
    pub char: String,
    pub ruby: Option<String>,
    #[serde(default)]
    pub accent: bool,
    pub from_ms: f64,
}

#[derive(Debug, Deserialize)]
pub struct TranslationSpan {
    pub text: String,
    #[serde(default)]
    pub accent: bool,
}
