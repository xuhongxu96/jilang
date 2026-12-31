//! The clock. While sound plays, the time follows the samples that leave the
//! speakers, and the picture follows the time.

use std::{
    ops::Range,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use cpal::{
    SampleFormat, Stream,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use jilang_core::sound::{Mix, RATE, Sample};

use crate::stretch::{GRAIN, Stretch};

pub const SPEEDS: [f64; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

struct State {
    mix: Mix,
    playing: bool,
    speed: f64,
    /// The next sample to read, and what may play, in samples of the video.
    position: f64,
    range: Range<f64>,
    looped: bool,
    /// When `anchor.1` could be heard; the time in between is interpolated.
    anchor: (Instant, f64),
    stretch: Stretch,
}

impl State {
    fn seek(&mut self, position: f64) {
        self.position = position;
        self.anchor = (Instant::now(), position);
        self.stretch.reset();
    }

    fn advance(&mut self, samples: f64) {
        self.position += samples;
        if self.position >= self.range.end {
            if self.looped {
                self.position = self.range.start;
            } else {
                self.position = self.range.end;
                self.playing = false;
            }
        }
    }

    fn next(&mut self) -> Sample {
        if self.stretch.buffered() == 0 {
            let position = self.position as usize;
            self.stretch.grain(&self.mix, position);
            self.advance(GRAIN as f64 * self.speed);
        }
        self.stretch.pop().unwrap_or_default()
    }

    /// Fills the speakers' buffer, which will be heard after `delay`.
    fn fill(&mut self, out: &mut [Sample], delay: Duration) {
        out.fill([0.0; 2]);
        if !self.playing {
            return;
        }
        let ahead = self.stretch.buffered() as f64 * self.speed;
        self.anchor = (Instant::now() + delay, (self.position - ahead).max(self.range.start));
        if self.speed == 1.0 && self.stretch.buffered() == 0 {
            let start = self.position as usize;
            let left = (self.range.end - self.position).max(0.0) as usize;
            let count = left.min(out.len());
            self.mix.render(start, &mut out[..count]);
            self.advance(out.len() as f64);
            return;
        }
        for sample in out {
            if !self.playing {
                break;
            }
            *sample = self.next();
        }
    }
}

/// A picture that is drawn now appears about this much later.
const DISPLAY_DELAY: f64 = 0.012;

pub struct Player {
    state: Arc<Mutex<State>>,
    /// Absent without a sound device; the time then runs by itself.
    _stream: Option<Stream>,
    silent: bool,
    per_frame: f64,
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Player {
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new(State {
            mix: Mix::default(),
            playing: false,
            speed: 1.0,
            position: 0.0,
            range: 0.0..0.0,
            looped: false,
            anchor: (Instant::now(), 0.0),
            stretch: Stretch::default(),
        }));
        let stream = open(state.clone());
        if let Err(error) = &stream {
            eprintln!("[studio] no sound: {error:#}");
        }
        Self { state, silent: stream.is_err(), _stream: stream.ok(), per_frame: 1.0 }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    pub fn set_fps(&mut self, fps: i32) {
        self.per_frame = RATE as f64 / fps as f64;
    }

    pub fn set_mix(&self, mix: Mix) {
        self.lock().mix = mix;
    }

    /// Limits playback to some frames, and repeats them if `looped`.
    pub fn set_range(&self, frames: Range<i32>, looped: bool) {
        let mut state = self.lock();
        state.range = frames.start as f64 * self.per_frame..frames.end as f64 * self.per_frame;
        state.looped = looped;
    }

    pub fn is_playing(&self) -> bool {
        self.lock().playing
    }

    pub fn play(&self) {
        let mut state = self.lock();
        if state.position >= state.range.end - self.per_frame || state.position < state.range.start {
            let start = state.range.start;
            state.seek(start);
        }
        state.anchor = (Instant::now(), state.position);
        state.playing = true;
    }

    pub fn pause(&self) {
        let frame = self.frame();
        self.lock().playing = false;
        self.seek(frame);
    }

    pub fn seek(&self, frame: i32) {
        self.lock().seek(frame as f64 * self.per_frame);
    }

    pub fn speed(&self) -> f64 {
        self.lock().speed
    }

    pub fn set_speed(&self, speed: f64) {
        let frame = self.frame();
        let mut state = self.lock();
        state.speed = speed;
        state.seek(frame as f64 * self.per_frame);
    }

    /// How long the current frame still lasts.
    pub fn until_next_frame(&self) -> Duration {
        let (position, speed) = (self.position(), self.lock().speed);
        let left = self.per_frame - position % self.per_frame;
        Duration::from_secs_f64(left / speed / RATE as f64)
    }

    /// The frame that belongs to what can be heard right now.
    pub fn frame(&self) -> i32 {
        let position = self.position();
        let last = (self.lock().range.end / self.per_frame).round() as i32 - 1;
        ((position / self.per_frame + 1e-6) as i32).min(last).max(0)
    }

    fn position(&self) -> f64 {
        let mut state = self.lock();
        if state.playing {
            let (since, position) = state.anchor;
            let now = Instant::now();
            let elapsed = now.saturating_duration_since(since).as_secs_f64()
                - since.saturating_duration_since(now).as_secs_f64();
            let mut position = position + elapsed * RATE as f64 * state.speed;
            if self.silent {
                let moved = position - state.position;
                state.advance(moved);
                position = state.position;
                state.anchor = (now, position);
            }
            position += DISPLAY_DELAY * RATE as f64 * state.speed;
            position.clamp(state.range.start, state.range.end)
        } else {
            state.position
        }
    }
}

fn open(state: Arc<Mutex<State>>) -> Result<Stream> {
    let device = cpal::default_host().default_output_device().context("no sound device")?;
    let config = device.default_output_config()?;
    anyhow::ensure!(config.sample_format() == SampleFormat::F32, "unsupported sample format");
    let config = config.config();
    let channels = config.channels as usize;
    let ratio = RATE as f64 / config.sample_rate as f64;
    let mut block: Vec<Sample> = Vec::new();
    let stream = device.build_output_stream(
        config,
        move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
            let times = info.timestamp();
            let delay = times.playback.duration_since(times.callback);
            let frames = out.len() / channels;
            // One sample more than needed, to interpolate towards.
            block.resize((frames as f64 * ratio).ceil() as usize, [0.0; 2]);
            lock(&state).fill(&mut block, delay);
            for (i, target) in out.chunks_exact_mut(channels).enumerate() {
                let at = i as f64 * ratio;
                let (index, t) = (at as usize, at.fract() as f32);
                let a = block[index.min(block.len() - 1)];
                let b = block[(index + 1).min(block.len() - 1)];
                target.fill(0.0);
                for (channel, target) in target.iter_mut().take(2).enumerate() {
                    *target = a[channel] + (b[channel] - a[channel]) * t;
                }
            }
        },
        |error| eprintln!("[studio] sound: {error}"),
        None,
    )?;
    stream.play()?;
    Ok(stream)
}
