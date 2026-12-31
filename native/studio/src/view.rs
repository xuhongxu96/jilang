//! Where everything is in the window, and how it looks.

use anyhow::Result;
use skia_safe::{Canvas, Point, Rect, textlayout::TextAlign};

use crate::{
    app::{Action, App, Project},
    link::ExportState,
    pen::{Label, Pen, colors},
    player::SPEEDS,
    transcript,
    videos::Key,
};

const SIDEBAR: f32 = 260.0;
const BAR: f32 = 48.0;
const PAD: f32 = 10.0;
const SORT: f32 = 24.0;
/// A bar at least this wide has room for a button per speed.
const WIDE_BAR: f32 = 950.0;
/// Narrower windows have no room for the transcript.
const WIDE_WINDOW: f32 = 1030.0;
/// The height of one video in the list.
pub const ITEM: f32 = 42.0;

#[derive(Default)]
pub struct Layout {
    /// The space for the picture.
    pub stage: Rect,
    pub list: Rect,
    pub timeline: Rect,
    /// Empty when it is closed.
    pub transcript: Rect,
}

type Zones = Vec<(Rect, Action)>;

pub fn draw(app: &App, canvas: &Canvas, (width, height): (f32, f32)) -> Result<(Layout, Zones)> {
    let mut pen = Pen::new(canvas, app.mouse, &app.fonts);
    canvas.clear(colors::BACKGROUND);
    let timeline_height = app.project.as_ref().map_or(0.0, |p| p.timeline.height());
    let bottom = height - timeline_height;
    let side = Rect::new(width - PAD - transcript::WIDTH, PAD, width - PAD, bottom - BAR);
    let transcript = if app.shows_transcript && width >= WIDE_WINDOW { side } else { Rect::default() };
    let right = if transcript.is_empty() { width } else { transcript.left };
    let layout = Layout {
        stage: Rect::new(SIDEBAR + PAD, PAD, right - PAD, bottom - BAR),
        transcript,
        list: Rect::new(0.0, BAR + SORT + 8.0, SIDEBAR, bottom),
        timeline: Rect::new(PAD, bottom, width - PAD, height),
    };
    sidebar(app, &mut pen, layout.list);
    if let Some(project) = &app.project {
        let frame = app.player.frame();
        picture(project, &pen, layout.stage, frame)?;
        if !layout.transcript.is_empty() {
            project.transcript.draw(&mut pen, layout.transcript, frame);
        }
        transport(app, project, &mut pen, Rect::new(SIDEBAR, bottom - BAR, width, bottom), frame);
        pen.fill(Rect::new(0.0, bottom, width, height), 0.0, colors::PANEL);
        project.timeline.draw(&mut pen, layout.timeline, frame, project.range);
    }
    if let Some(error) = &app.error {
        failure(error, &mut pen, layout.stage);
    }
    Ok((layout, pen.into_zones()))
}

fn sidebar(app: &App, pen: &mut Pen<Action>, list: Rect) {
    pen.fill(Rect::new(0.0, 0.0, list.right, list.bottom), 0.0, colors::PANEL);
    let field = Rect::new(PAD, PAD, list.right - PAD, BAR - PAD);
    pen.fill(field, 6.0, if app.searching { colors::HOVER } else { colors::RAISED });
    let typed = format!("{}{}", app.search, app.composing);
    let (text, color) = match (typed.is_empty(), app.searching) {
        (true, false) => ("Search  ⌘F".to_owned(), colors::DIM),
        (_, true) => (format!("{typed}|"), colors::TEXT),
        _ => (typed, colors::TEXT),
    };
    let inside = Rect::new(field.left + 10.0, field.top, field.right - 8.0, field.bottom);
    pen.label(&text, inside, &Label { color, ..Label::default() });

    pen.canvas.save();
    pen.canvas.clip_rect(list, None, true);
    for (i, video) in app.found().into_iter().enumerate() {
        let top = list.top + i as f32 * ITEM - app.list_offset;
        if top > list.bottom || top + ITEM < list.top {
            continue;
        }
        let item = Rect::from_xywh(6.0, top + 1.0, list.width() - 12.0, ITEM - 2.0);
        let open = app.wanted.as_ref().or(app.project.as_ref().map(|p| &p.id)) == Some(&video.id);
        if open || pen.hovers(item) {
            pen.fill(item, 6.0, if open { colors::HOVER } else { colors::RAISED });
        }
        let line = |top: f32, bottom: f32| {
            Rect::new(item.left + 8.0, item.top + top, item.right - 8.0, item.top + bottom)
        };
        let small = Label { size: 11.0, color: colors::DIM, ..Label::default() };
        pen.label(app.order.date(&video), line(21.0, 37.0), &small);
        let mut text = line(3.0, 22.0);
        if let Some(seconds) = video.seconds {
            let length = format!("{}:{:02}", seconds as i32 / 60, seconds as i32 % 60);
            let label = Label { color: colors::DIM, align: TextAlign::Right, ..Label::default() };
            pen.label(&length, text, &label);
            text.right -= if seconds < 600.0 { 34.0 } else { 42.0 };
        }
        pen.label(&video.id, text, &Label { size: 13.0, bold: open, ..Label::default() });
        pen.zone(item, Action::Open(video.id));
    }
    pen.canvas.restore();
    // Items scrolled behind the controls must not take its clicks.
    pen.zone(Rect::new(0.0, 0.0, list.right, list.top), Action::Nothing);
    pen.zone(field, Action::Search);
    let arrow = if app.order.descending { "↓" } else { "↑" };
    let keys = Key::ALL.map(|key| {
        let active = key == app.order.key;
        let text = if active { format!("{} {arrow}", key.label()) } else { key.label().to_owned() };
        (text, active, Action::Sort(key))
    });
    pen.choice(Rect::from_xywh(PAD, BAR, list.right - 2.0 * PAD, SORT), keys);
}

/// The size of the picture on the stage, relative to the video's.
pub fn fit(project: &Project, stage: Rect) -> f32 {
    let (w, h) = (project.renderer.width as f32, project.renderer.height as f32);
    (stage.width() / w).min(stage.height() / h).max(0.01)
}

fn picture(project: &Project, pen: &Pen<Action>, stage: Rect, frame: i32) -> Result<()> {
    let (w, h) = (project.renderer.width as f32, project.renderer.height as f32);
    let scale = fit(project, stage);
    let center = stage.center();
    let corner = Point::new(center.x - w * scale / 2.0, center.y - h * scale / 2.0);
    let saved = pen.canvas.save();
    pen.canvas.translate(corner);
    pen.canvas.scale((scale, scale));
    pen.canvas.clip_rect(Rect::from_wh(w, h), None, true);
    let result = project.renderer.draw(pen.canvas, frame);
    pen.canvas.restore_to_count(saved);
    result
}

fn transport(app: &App, project: &Project, pen: &mut Pen<Action>, bar: Rect, frame: i32) {
    let (top, height) = (bar.top + 10.0, 28.0);
    let mut left = bar.left + PAD;
    let mut place = |width: f32| {
        let rect = Rect::from_xywh(left, top, width, height);
        left += width + 6.0;
        rect
    };
    let fps = project.renderer.fps as f64;
    let clock = |frame: i32| {
        let seconds = frame as f64 / fps;
        format!("{}:{:05.2}", seconds as i32 / 60, seconds % 60.0)
    };

    pen.button("◀", place(30.0), false, Action::Step(-1));
    let play = if app.player.is_playing() { "Pause" } else { "Play" };
    pen.button(play, place(60.0), false, Action::PlayPause);
    pen.button("▶", place(30.0), false, Action::Step(1));
    let time = format!("{} / {}  ·  {frame}", clock(frame), clock(project.renderer.frames));
    pen.label(&time, place(170.0), &Label { align: TextAlign::Center, ..Label::default() });
    let speed = app.player.speed();
    if bar.width() >= WIDE_BAR {
        let group = place(SPEEDS.len() as f32 * 40.0);
        pen.choice(group, SPEEDS.map(|s| (format!("{s}×"), s == speed, Action::Speed(s))));
    } else {
        let next = SPEEDS.iter().position(|s| *s == speed).map_or(0, |i| (i + 1) % SPEEDS.len());
        pen.button(&format!("{speed}×"), place(48.0), speed != 1.0, Action::Speed(SPEEDS[next]));
    }
    pen.button("Loop from", place(74.0), project.range.is_some(), Action::RangeStart);
    pen.button("Loop to", place(62.0), project.range.is_some(), Action::RangeEnd);
    if project.range.is_some() {
        pen.button("Clear", place(50.0), false, Action::RangeClear);
    }
    if bar.width() + SIDEBAR >= WIDE_WINDOW {
        pen.button("Transcript", place(78.0), app.shows_transcript, Action::Transcript);
    }

    let mut export = Rect::from_xywh(bar.right - PAD - 84.0, top, 84.0, height);
    match app.exports.get(&project.id) {
        Some(ExportState::Running(done, all)) => {
            let part = *done as f32 / (*all).max(1) as f32;
            pen.fill(export, 6.0, colors::RAISED);
            let done = Rect::from_xywh(export.left, export.top, export.width() * part, height);
            pen.fill(done, 6.0, colors::ACCENT);
            let label = Label { align: TextAlign::Center, ..Label::default() };
            pen.label(&format!("{:.0} %", part * 100.0), export, &label);
        }
        state => {
            pen.button("Export", export, false, Action::Export);
            export.offset((-90.0, 0.0));
            match state {
                Some(ExportState::Done(file)) => {
                    pen.button("Show file", export, false, Action::Reveal(file.clone()));
                }
                Some(ExportState::Failed(_)) => {
                    let label = Label { color: colors::ERROR, align: TextAlign::Center, ..Label::default() };
                    pen.label("Export failed", export, &label);
                }
                _ => {}
            }
        }
    }
}

fn failure(message: &str, pen: &mut Pen<Action>, stage: Rect) {
    let text = Rect::new(stage.left + 14.0, stage.top + 12.0, stage.right - 14.0, stage.top + 12.0);
    let label = Label { size: 13.0, lines: Some(14), ..Label::default() };
    // Measured once off screen to size the box.
    pen.canvas.save();
    pen.canvas.clip_rect(Rect::default(), None, false);
    let height = pen.label(message, text, &label);
    pen.canvas.restore();
    pen.fill(Rect::new(stage.left, stage.top, stage.right, stage.top + height + 24.0), 8.0, colors::ERROR);
    pen.label(message, text, &label);
}
