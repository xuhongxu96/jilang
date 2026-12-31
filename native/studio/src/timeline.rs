//! The bars below the picture: scenes, captions and sounds over time.

use jilang_core::spec::{Track, Video};
use skia_safe::{Color, Rect};

use crate::{
    app::Action,
    pen::{Label, Pen, colors},
};

const RULER: f32 = 22.0;
const ROW: f32 = 24.0;
const GAP: f32 = 3.0;

struct Bar {
    from: i32,
    frames: i32,
    text: String,
}

struct Row {
    color: Color,
    bars: Vec<Bar>,
}

pub struct Timeline {
    rows: Vec<Row>,
    fps: f64,
    frames: i32,
    /// The first visible frame, and pixels per frame; 0 shows everything.
    start: f64,
    zoom: f64,
}

impl Timeline {
    pub fn new(video: &Video) -> Self {
        let scenes = video.scenes.iter().map(|s| Bar {
            from: s.from,
            frames: s.duration_in_frames,
            text: s.id.clone(),
        });
        let mut rows = vec![Row { color: colors::SCENE, bars: scenes.collect() }];
        let mut sounds = Vec::new();
        for track in &video.tracks {
            match track {
                Track::Captions(track) => {
                    let pages = track.pages.iter().map(|p| Bar {
                        from: p.from,
                        frames: p.duration_in_frames,
                        text: p.text.trim().to_owned(),
                    });
                    rows.push(Row { color: colors::CAPTION, bars: pages.collect() });
                }
                Track::Audio(track) => sounds.push(Bar {
                    from: track.start_frame,
                    frames: track.duration_in_frames,
                    text: track.id.clone(),
                }),
            }
        }
        rows.extend(stack(sounds));
        Self { rows, fps: video.fps as f64, frames: video.duration_in_frames, start: 0.0, zoom: 0.0 }
    }

    /// Keeps the visible part when the video changed.
    pub fn keep_view(&mut self, old: &Self) {
        (self.start, self.zoom) = (old.start, old.zoom);
    }

    pub fn height(&self) -> f32 {
        RULER + self.rows.len() as f32 * (ROW + GAP) + 10.0
    }

    fn scale(&self, width: f32) -> f64 {
        let all = width as f64 / self.frames.max(1) as f64;
        self.zoom.max(all)
    }

    pub fn frame_at(&self, x: f32, area: Rect) -> i32 {
        let frame = self.start + (x - area.left) as f64 / self.scale(area.width());
        (frame as i32).clamp(0, self.frames - 1)
    }

    fn limit(&mut self, area: Rect) {
        let visible = area.width() as f64 / self.scale(area.width());
        self.start = self.start.clamp(0.0, (self.frames as f64 - visible).max(0.0));
    }

    pub fn scroll(&mut self, pixels: f32, area: Rect) {
        self.start -= pixels as f64 / self.scale(area.width());
        self.limit(area);
    }

    /// Zooms around the pointer.
    pub fn zoom(&mut self, factor: f64, x: f32, area: Rect) {
        let scale = self.scale(area.width());
        let anchor = self.start + (x - area.left) as f64 / scale;
        self.zoom = (scale * factor).min(24.0);
        self.start = anchor - (x - area.left) as f64 / self.scale(area.width());
        self.limit(area);
    }

    /// Scrolls so that a playing position stays in view.
    pub fn follow(&mut self, frame: i32, area: Rect) {
        let visible = area.width() as f64 / self.scale(area.width());
        let at = frame as f64 - self.start;
        if at < 0.0 || at > visible {
            self.start = frame as f64 - visible * 0.1;
            self.limit(area);
        }
    }

    pub fn draw(&self, pen: &mut Pen<Action>, area: Rect, frame: i32, range: Option<(i32, i32)>) {
        let scale = self.scale(area.width());
        let x = |frame: f64| area.left + ((frame - self.start) * scale) as f32;
        pen.canvas.save();
        pen.canvas.clip_rect(area, None, true);
        pen.zone(area, Action::Scrub);

        // Seconds, at a distance that leaves room for their labels.
        let steps = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0];
        let step = steps.into_iter().find(|s| s * self.fps * scale >= 56.0).unwrap_or(1200.0);
        let mut second = (self.start / self.fps / step).floor() * step;
        while x(second * self.fps) < area.right {
            let left = x(second * self.fps);
            pen.fill(Rect::from_xywh(left, area.top, 1.0, area.height()), 0.0, colors::LINE);
            let text = format!("{}:{:02}", second as i32 / 60, second as i32 % 60);
            let label = Label { size: 10.0, color: colors::DIM, ..Label::default() };
            pen.label(&text, Rect::from_xywh(left + 4.0, area.top, 50.0, RULER), &label);
            second += step;
        }

        for (i, row) in self.rows.iter().enumerate() {
            let top = area.top + RULER + i as f32 * (ROW + GAP);
            for bar in &row.bars {
                let (left, right) = (x(bar.from as f64), x((bar.from + bar.frames) as f64));
                if right < area.left || left > area.right {
                    continue;
                }
                let rect = Rect::new(left + 0.5, top, (right - 0.5).max(left + 1.5), top + ROW);
                let current = (bar.from..bar.from + bar.frames).contains(&frame);
                let color = if current || pen.hovers(rect) { lighter(row.color) } else { row.color };
                pen.fill(rect, 4.0, color);
                let text = Rect::new(left.max(area.left) + 6.0, top, right - 4.0, top + ROW);
                if text.width() > 14.0 {
                    pen.label(&bar.text, text, &Label { size: 11.0, ..Label::default() });
                }
                if row.color != colors::SOUND {
                    pen.zone(rect, Action::Seek(bar.from));
                }
            }
        }

        if let Some((from, to)) = range {
            let shade = Color::from_argb(150, 24, 24, 26);
            pen.fill(Rect::new(area.left, area.top, x(from as f64).max(area.left), area.bottom), 0.0, shade);
            pen.fill(Rect::new(x(to as f64).min(area.right), area.top, area.right, area.bottom), 0.0, shade);
        }
        let head = x(frame as f64);
        pen.fill(Rect::from_xywh(head - 1.0, area.top, 2.0, area.height()), 1.0, colors::ACCENT);
        pen.fill(Rect::from_xywh(head - 5.0, area.top, 10.0, 10.0), 5.0, colors::ACCENT);
        // The ruler always scrubs, also above bars.
        pen.zone(Rect::from_xywh(area.left, area.top, area.width(), RULER), Action::Scrub);
        pen.canvas.restore();
    }
}

/// Puts sounds that do not overlap next to each other in one row.
fn stack(mut sounds: Vec<Bar>) -> Vec<Row> {
    const MOST: usize = 4;
    sounds.sort_by_key(|bar| (bar.from, -bar.frames));
    let mut rows: Vec<Row> = Vec::new();
    for bar in sounds {
        let free = |row: &Row| row.bars.last().is_none_or(|last| last.from + last.frames <= bar.from);
        match rows.iter().position(free) {
            Some(row) => rows[row].bars.push(bar),
            None if rows.len() < MOST => rows.push(Row { color: colors::SOUND, bars: vec![bar] }),
            None => rows[MOST - 1].bars.push(bar),
        }
    }
    rows
}

fn lighter(color: Color) -> Color {
    let up = |v: u8| v.saturating_add(34);
    Color::from_rgb(up(color.r()), up(color.g()), up(color.b()))
}
