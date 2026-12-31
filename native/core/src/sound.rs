//! Mixes narration, music, effects and the sound of video clips.

use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    thread,
    time::SystemTime,
};

use anyhow::{Context, Result, anyhow, ensure};
use serde::Deserialize;

use crate::spec::{Node, Track, Video, VolumePoint};

pub const RATE: u32 = 48_000;

/// One stereo sample.
pub type Sample = [f32; 2];

type Samples = Arc<Vec<[i16; 2]>>;

/// Decoded files, kept until they change on disk.
pub struct Library {
    root: PathBuf,
    sounds: HashMap<String, (SystemTime, Samples)>,
}

impl Library {
    pub fn new(root: PathBuf) -> Self {
        Self { root, sounds: HashMap::new() }
    }

    fn load<'a>(&mut self, sources: impl Iterator<Item = &'a str>) -> Result<()> {
        let mut missing = Vec::new();
        for src in sources.collect::<BTreeSet<_>>() {
            let path = self.root.join(src);
            let changed = path
                .metadata()
                .and_then(|m| m.modified())
                .with_context(|| format!("cannot read sound \"{src}\""))?;
            if self.sounds.get(src).is_none_or(|(loaded, _)| *loaded != changed) {
                missing.push((src, path, changed));
            }
        }
        let decoded = thread::scope(|scope| {
            let running: Vec<_> = missing
                .into_iter()
                .map(|(src, path, changed)| (src, changed, scope.spawn(move || decode(&path))))
                .collect();
            running
                .into_iter()
                .map(|(src, changed, thread)| {
                    let samples = thread
                        .join()
                        .map_err(|_| anyhow!("the decoder crashed"))
                        .flatten()
                        .with_context(|| format!("cannot decode sound \"{src}\""))?;
                    Ok((src.to_owned(), (changed, Arc::new(samples))))
                })
                .collect::<Result<Vec<_>>>()
        })?;
        self.sounds.extend(decoded);
        Ok(())
    }
}

fn decode(path: &Path) -> Result<Vec<[i16; 2]>> {
    let probed = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "a:0", "-show_entries", "stream=channels", "-of", "csv=p=0"])
        .arg(path)
        .output()
        .context("ffprobe is not installed")?;
    let channels = String::from_utf8_lossy(&probed.stdout);
    let channels = channels.trim();
    if channels.is_empty() {
        return Ok(Vec::new());
    }
    // Left to itself, ffmpeg makes a mono file 3 dB quieter.
    let layout = if channels == "1" { "pan=stereo|c0=c0|c1=c0" } else { "aformat=channel_layouts=stereo" };
    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-map", "0:a:0", "-af", layout, "-f", "s16le", "-ar", &RATE.to_string(), "-"])
        .output()
        .context("ffmpeg is not installed")?;
    ensure!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr).trim());
    let sample = |b: &[u8; 4]| [i16::from_le_bytes([b[0], b[1]]), i16::from_le_bytes([b[2], b[3]])];
    Ok(output.stdout.as_chunks().0.iter().map(sample).collect())
}

/// A file that plays in a window of the video. Times are in frames.
pub struct Cue {
    src: String,
    from: i32,
    duration: i32,
    looped: bool,
    volume: Vec<VolumePoint>,
}

impl Cue {
    fn steady(volume: f64) -> Vec<VolumePoint> {
        vec![VolumePoint { frame: 0.0, volume }]
    }
}

#[derive(Deserialize)]
struct ClipProps {
    src: String,
    volume: f64,
    #[serde(rename = "loop")]
    looped: bool,
    #[serde(default)]
    muted: bool,
}

fn cues(video: &Video) -> Result<Vec<Cue>> {
    let mut cues = Vec::new();
    for track in &video.tracks {
        if let Track::Audio(track) = track {
            cues.push(Cue {
                src: track.src.clone(),
                from: track.start_frame,
                duration: track.duration_in_frames,
                looped: track.looped,
                volume: track.volume_points.clone().unwrap_or_else(|| Cue::steady(track.volume)),
            });
        }
    }
    for scene in &video.scenes {
        for node in &scene.children {
            clips(node, scene.from, scene.from + scene.duration_in_frames, &mut cues)?;
        }
    }
    Ok(cues)
}

fn clips(node: &Node, parent: i32, end: i32, cues: &mut Vec<Cue>) -> Result<()> {
    let from = parent + node.from;
    let end = end.min(from + node.duration_in_frames);
    if matches!(node.kind.as_str(), "audio" | "video") {
        let clip: ClipProps = crate::nodes::props(node)?;
        if !clip.muted {
            cues.push(Cue {
                src: clip.src,
                from,
                duration: end - from,
                looped: clip.looped,
                volume: Cue::steady(clip.volume),
            });
        }
    }
    node.children.iter().try_for_each(|child| clips(child, from, end, cues))
}

/// All sounds of a video, ready to be mixed at any time. Cheap to clone and
/// safe to use from an audio thread.
#[derive(Clone, Default)]
pub struct Mix(Arc<Vec<(Cue, Samples)>>, f64);

impl Mix {
    pub fn of(video: &Video, library: &mut Library) -> Result<Self> {
        Self::new(Self::cues(video)?, video.fps, library)
    }

    /// Everything in a video that makes a sound.
    pub fn cues(video: &Video) -> Result<Vec<Cue>> {
        cues(video)
    }

    pub fn new(cues: Vec<Cue>, fps: i32, library: &mut Library) -> Result<Self> {
        library.load(cues.iter().map(|c| c.src.as_str()))?;
        let cues = cues.into_iter().map(|cue| {
            let samples = library.sounds[&cue.src].1.clone();
            (cue, samples)
        });
        Ok(Self(Arc::new(cues.collect()), RATE as f64 / fps as f64))
    }

    /// Fills `out` with the sound from sample `start` of the video on.
    pub fn render(&self, start: usize, out: &mut [Sample]) {
        let Self(cues, per_frame) = self;
        out.fill([0.0; 2]);
        for (cue, samples) in cues.iter().filter(|(_, samples)| !samples.is_empty()) {
            let first = (cue.from as f64 * per_frame).round().max(0.0) as usize;
            let length = (cue.duration.max(0) as f64 * per_frame).round() as usize;
            let length = if cue.looped { length } else { length.min(samples.len()) };
            let begin = first.max(start);
            let end = (first + length).min(start + out.len());
            for at in begin..end.max(begin) {
                let local = at - first;
                let volume = volume_at(&cue.volume, local as f64 / per_frame) as f32 / 32768.0;
                let [left, right] = samples[local % samples.len()];
                let target = &mut out[at - start];
                target[0] += left as f32 * volume;
                target[1] += right as f32 * volume;
            }
        }
        for sample in out.iter_mut().flatten() {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }

    pub fn is_silent(&self) -> bool {
        self.0.iter().all(|(_, samples)| samples.is_empty())
    }
}

/// Linear between points, constant outside them.
fn volume_at(points: &[VolumePoint], frame: f64) -> f64 {
    let next = points.partition_point(|p| p.frame <= frame);
    match (next.checked_sub(1).map(|i| points[i]), points.get(next)) {
        (Some(a), Some(b)) => a.volume + (b.volume - a.volume) * (frame - a.frame) / (b.frame - a.frame),
        (Some(p), None) => p.volume,
        (None, Some(p)) => p.volume,
        (None, None) => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(from: i32, duration: i32, looped: bool, volume: Vec<VolumePoint>) -> Cue {
        Cue { src: String::new(), from, duration, looped, volume }
    }

    fn mix(cue: Cue, samples: Vec<[i16; 2]>) -> Mix {
        Mix(Arc::new(vec![(cue, Arc::new(samples))]), 4.0)
    }

    #[test]
    fn volume_is_linear_between_points() {
        let points = [VolumePoint { frame: 10.0, volume: 0.0 }, VolumePoint { frame: 20.0, volume: 1.0 }];
        assert_eq!(volume_at(&points, 5.0), 0.0);
        assert_eq!(volume_at(&points, 15.0), 0.5);
        assert_eq!(volume_at(&points, 25.0), 1.0);
    }

    #[test]
    fn mono_files_keep_their_level() {
        let file = std::env::temp_dir().join(format!("jilang-mono-{}.wav", std::process::id()));
        let tone = format!("aevalsrc=0.5:s={RATE}:d=0.1");
        let made = Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", &tone, "-c:a", "pcm_s16le"])
            .arg(&file)
            .status()
            .unwrap();
        assert!(made.success());
        let samples = decode(&file);
        std::fs::remove_file(&file).unwrap();
        let samples = samples.unwrap();
        assert_eq!(samples.len(), 4800);
        assert!(samples.iter().flatten().all(|s| (s - 16384).abs() < 8));
    }

    #[test]
    fn loops_fill_their_window_and_others_stop() {
        let half = 16384;
        let mut out = vec![[0.0; 2]; 12];
        mix(cue(1, 2, true, Cue::steady(1.0)), vec![[half, 0]; 3]).render(0, &mut out);
        assert_eq!(out.iter().filter(|s| s[0] == 0.5).count(), 8);
        assert_eq!(out[3], [0.0; 2]);
        mix(cue(1, 2, false, Cue::steady(1.0)), vec![[half, 0]; 3]).render(0, &mut out);
        assert_eq!(out.iter().filter(|s| s[0] == 0.5).count(), 3);
    }

    #[test]
    fn mixing_may_start_anywhere() {
        let samples: Vec<_> = (0..40).map(|i| [i * 100, 0]).collect();
        let mix = mix(cue(0, 10, false, Cue::steady(0.5)), samples);
        let (mut whole, mut part) = (vec![[0.0; 2]; 40], vec![[0.0; 2]; 7]);
        mix.render(0, &mut whole);
        mix.render(13, &mut part);
        assert_eq!(part, whole[13..20]);
    }
}
