//! Talks to the Node process that finds, parses and exports videos: one JSON
//! message per line, over standard input and output.

use std::{
    collections::HashSet,
    io::{BufRead, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use jilang_core::{
    Video,
    fonts::FontFile,
    provision,
    sound::{Library, Mix},
};
use serde::Deserialize;
use serde_json::json;

use crate::transcript::Line;

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub id: String,
    pub file: String,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Message {
    Videos { videos: Vec<Entry> },
    Video { id: String, video: serde_json::Value, transcript: Vec<Line> },
    Error { id: String, message: String },
    Export { id: String, state: ExportState },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportState {
    /// Finished frames, of all.
    Running(i32, i32),
    Done(String),
    Failed(String),
}

pub enum Event {
    Videos(Vec<Entry>),
    Video(Box<Loaded>),
    Sound {
        id: String,
        mix: Mix,
    },
    Error {
        id: String,
        message: String,
    },
    Export {
        id: String,
        state: ExportState,
    },
    /// Something that is shown can be drawn better now.
    Refresh,
    Closed,
}

/// A resolved video with its fonts, prepared away from the window's thread.
pub struct Loaded {
    pub id: String,
    pub video: Video,
    pub fonts: Vec<FontFile>,
    pub transcript: Vec<Line>,
}

pub fn listen(public_dir: PathBuf, cache: PathBuf, send: impl Fn(Event)) {
    let mut library = Library::new(public_dir.clone());
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let message = match serde_json::from_str(&line) {
            Ok(message) => message,
            Err(error) => {
                eprintln!("[studio] unreadable message: {error}");
                continue;
            }
        };
        match message {
            Message::Videos { videos } => send(Event::Videos(videos)),
            Message::Error { id, message } => send(Event::Error { id, message }),
            Message::Export { id, state } => send(Event::Export { id, state }),
            Message::Video { id, video, transcript } => {
                let used = provision::characters(&video);
                let loaded = parse(&id, video, transcript, &used, &public_dir, &cache);
                if let Err(error) = loaded.and_then(|loaded| show(loaded, &mut library, &send)) {
                    send(Event::Error { id, message: format!("{error:#}") });
                }
            }
        }
    }
    send(Event::Closed);
}

fn parse(
    id: &str,
    video: serde_json::Value,
    transcript: Vec<Line>,
    used: &HashSet<char>,
    public_dir: &Path,
    cache: &Path,
) -> Result<Loaded> {
    let video: Video =
        serde_json::from_value(video).context("the resolved video does not fit this version")?;
    let fonts = provision::fonts(&video.fonts, used, public_dir, cache)?;
    Ok(Loaded { id: id.to_owned(), video, fonts, transcript })
}

/// Sends the picture first: decoding long sounds takes a moment.
fn show(loaded: Loaded, library: &mut Library, send: &impl Fn(Event)) -> Result<()> {
    let (id, windows, fps) = (loaded.id.clone(), Mix::cues(&loaded.video)?, loaded.video.fps);
    send(Event::Video(Box::new(loaded)));
    let mix = Mix::new(windows, fps, library)?;
    send(Event::Sound { id, mix });
    Ok(())
}

fn tell(message: serde_json::Value) {
    let mut out = std::io::stdout().lock();
    // Fails only when Node is gone, and then the window closes anyway.
    let _ = writeln!(out, "{message}").and_then(|()| out.flush());
}

pub fn open(id: &str) {
    tell(json!({ "type": "open", "id": id }));
}

pub fn export(id: &str) {
    tell(json!({ "type": "export", "id": id }));
}

/// Shows the last export of a video in the Finder.
pub fn reveal(file: &str) {
    tell(json!({ "type": "reveal", "file": file }));
}
