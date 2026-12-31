//! The panel that lists the scenes, or their chapters, and what is said in
//! them; a click goes there.

use jilang_core::spec::{self, Node, Video};
use serde::Deserialize;
use skia_safe::Rect;

use crate::{
    app::Action,
    pen::{Label, Pen, colors},
};

pub const WIDTH: f32 = 290.0;
const HEADING: f32 = 30.0;
/// Room for two lines of text.
const LINE: f32 = 40.0;
const FOLD: f32 = 20.0;
const TIME: f32 = 46.0;

#[derive(Debug, Clone, Deserialize)]
pub struct Line {
    frame: i32,
    text: String,
}

/// A scene, or a chapter of one.
struct Section {
    frame: i32,
    name: String,
    lines: Vec<Line>,
    folded: bool,
}

/// A visible row: a heading, or a line of a section.
#[derive(Clone, Copy)]
struct Row {
    top: f32,
    height: f32,
    section: usize,
    line: Option<usize>,
    frame: i32,
}

pub struct Transcript {
    sections: Vec<Section>,
    fps: i32,
    offset: f32,
    /// The frame of the row that was last scrolled into view.
    followed: Option<i32>,
}

impl Transcript {
    pub fn new(lines: Vec<Line>, video: &Video) -> Self {
        Self {
            sections: sections(headings(&video.scenes), lines),
            fps: video.fps,
            offset: 0.0,
            followed: None,
        }
    }

    /// Keeps what was folded, and the visible part, when the video changed.
    pub fn keep_view(&mut self, old: &Self) {
        (self.offset, self.followed) = (old.offset, old.followed);
        for section in &mut self.sections {
            section.folded = old.sections.iter().any(|s| s.folded && s.name == section.name);
        }
    }

    pub fn fold(&mut self, section: usize, area: Rect) {
        self.sections[section].folded = !self.sections[section].folded;
        self.scroll(0.0, area);
    }

    fn rows(&self) -> impl Iterator<Item = Row> {
        let mut bottom = 0.0;
        self.sections
            .iter()
            .enumerate()
            .flat_map(|(i, section)| {
                let lines = if section.folded { &[][..] } else { &section.lines[..] };
                let lines = lines.iter().enumerate().map(move |(j, line)| (i, Some(j), line.frame));
                std::iter::once((i, None, section.frame)).chain(lines)
            })
            .map(move |(section, line, frame)| {
                let height = if line.is_some() { LINE } else { HEADING };
                bottom += height;
                Row { top: bottom - height, height, section, line, frame }
            })
    }

    /// The last row that has begun at `frame`.
    fn at(&self, frame: i32) -> Option<Row> {
        self.rows().take_while(|row| row.frame <= frame).last()
    }

    pub fn scroll(&mut self, pixels: f32, area: Rect) {
        let height = self.rows().last().map_or(0.0, |row| row.top + row.height);
        self.offset = (self.offset - pixels).clamp(0.0, (height - area.height()).max(0.0));
    }

    /// Scrolls to the row at `frame` when it is a new one.
    pub fn follow(&mut self, frame: i32, area: Rect) {
        let row = self.at(frame);
        let begun = row.map(|row| row.frame);
        if begun == self.followed || area.is_empty() {
            return;
        }
        self.followed = begun;
        let (top, height) = row.map_or((0.0, 0.0), |row| (row.top, row.height));
        if top < self.offset || top + height > self.offset + area.height() {
            self.offset = top - area.height() / 3.0;
        }
        self.scroll(0.0, area);
    }

    pub fn draw(&self, pen: &mut Pen<Action>, area: Rect, frame: i32) {
        let now = self.at(frame).map(|row| (row.section, row.line));
        pen.fill(area, 8.0, colors::PANEL);
        pen.canvas.save();
        pen.canvas.clip_rect(area, None, true);
        for row in self.rows() {
            let top = area.top + row.top - self.offset;
            let rect = Rect::from_xywh(area.left + 4.0, top + 1.0, area.width() - 8.0, row.height - 2.0);
            // Only the part inside the panel takes clicks.
            let Some(shown) = intersection(rect, area) else { continue };
            let section = &self.sections[row.section];
            let current = now == Some((row.section, row.line));
            if current || pen.hovers(shown) {
                pen.fill(rect, 6.0, if current { colors::ACCENT } else { colors::HOVER });
            } else if row.line.is_none() {
                pen.fill(rect, 6.0, colors::RAISED);
            }
            pen.zone(shown, Action::Seek(row.frame));

            let part = |from: f32, to: f32| Rect::new(rect.left + from, rect.top, to, rect.bottom);
            let color = if current { colors::TEXT } else { colors::DIM };
            let seconds = row.frame / self.fps;
            let time = format!("{}:{:02}", seconds / 60, seconds % 60);
            pen.label(&time, part(FOLD, rect.left + FOLD + TIME), &Label { color, ..Label::default() });
            let place = part(FOLD + TIME, rect.right - 8.0);
            if let Some(line) = row.line {
                pen.label(&section.lines[line].text, place, &Label { lines: Some(2), ..Label::default() });
                continue;
            }
            pen.label(&section.name, place, &Label { bold: true, ..Label::default() });
            if !section.lines.is_empty() {
                let mark = if section.folded { "▸" } else { "▾" };
                pen.label(mark, part(6.0, rect.left + FOLD), &Label { color, ..Label::default() });
                if let Some(mark) = intersection(part(0.0, rect.left + FOLD), area) {
                    pen.zone(mark, Action::Fold(row.section));
                }
            }
        }
        pen.canvas.restore();
    }
}

/// Where the scenes begin and what they are called. Chapters stand in for
/// their scene, except for what comes before the first one.
fn headings(scenes: &[spec::Scene]) -> Vec<(i32, String)> {
    let mut headings = Vec::new();
    for scene in scenes {
        let mut chapters = Vec::new();
        collect_chapters(&scene.children, scene.from, &mut chapters);
        chapters.sort_by_key(|(frame, _)| *frame);
        if chapters.first().is_none_or(|(frame, _)| *frame > scene.from) {
            headings.push((scene.from, scene.id.clone()));
        }
        headings.extend(chapters);
    }
    // A chapter that begins in a transition comes after the next scene's start.
    headings.sort_by_key(|(frame, _)| *frame);
    headings
}

fn collect_chapters(nodes: &[Node], parent: i32, chapters: &mut Vec<(i32, String)>) {
    for node in nodes {
        let from = parent + node.from;
        if let Some(name) = &node.chapter {
            chapters.push((from, name.clone()));
        }
        collect_chapters(&node.children, from, chapters);
    }
}

/// Puts every line into the section that has last begun.
fn sections(headings: Vec<(i32, String)>, lines: Vec<Line>) -> Vec<Section> {
    let mut sections: Vec<Section> = headings
        .into_iter()
        .map(|(frame, name)| Section { frame, name, lines: Vec::new(), folded: false })
        .collect();
    for line in lines {
        let section = sections.partition_point(|s| s.frame <= line.frame).saturating_sub(1);
        if let Some(section) = sections.get_mut(section) {
            section.lines.push(line);
        }
    }
    sections
}

fn intersection(a: Rect, b: Rect) -> Option<Rect> {
    let mut both = a;
    both.intersect(b).then_some(both)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect { left: 0.0, top: 0.0, right: WIDTH, bottom: 400.0 };

    fn transcript() -> Transcript {
        let line = |frame| Line { frame, text: String::new() };
        let scenes = [0, 100, 200].map(|frame| (frame, frame.to_string())).to_vec();
        let scenes = sections(scenes, (0..30).map(|i| line(i * 10 + 5)).collect());
        Transcript { sections: scenes, fps: 30, offset: 0.0, followed: None }
    }

    #[test]
    fn lines_belong_to_the_scene_they_begin_in() {
        let transcript = transcript();
        assert!(transcript.sections.iter().all(|s| s.lines.len() == 10));
        let at = |frame| transcript.at(frame).map(|row| (row.section, row.line));
        assert_eq!(at(99), Some((0, Some(9))));
        assert_eq!(at(104), Some((1, None)));
        assert_eq!(at(105), Some((1, Some(0))));
    }

    #[test]
    fn chapters_stand_in_for_their_scene() {
        let node = |from: i32, chapter: Option<&str>, children: serde_json::Value| {
            serde_json::json!({ "type": "stack", "key": "", "from": from, "durationInFrames": 50, "css": {},
                "props": {}, "animations": [], "children": children, "chapter": chapter })
        };
        let scene = |id: &str, from: i32, children: serde_json::Value| serde_json::json!({ "id": id, "from": from, "durationInFrames": 100, "css": {}, "children": children });
        let nested = serde_json::json!([node(5, Some("c"), serde_json::json!([]))]);
        let empty = serde_json::json!([]);
        let scenes: Vec<spec::Scene> = serde_json::from_value(serde_json::json!([
            scene(
                "one",
                0,
                serde_json::json!([node(40, Some("b"), empty.clone()), node(0, Some("a"), empty.clone())])
            ),
            scene("two", 100, serde_json::json!([node(20, None, nested)])),
            scene("three", 200, empty),
        ]))
        .unwrap();
        let expected = [(0, "a"), (40, "b"), (100, "two"), (125, "c"), (200, "three")];
        assert_eq!(headings(&scenes), expected.map(|(frame, name)| (frame, name.to_owned())));
    }

    #[test]
    fn folded_scenes_only_show_their_heading() {
        let mut transcript = transcript();
        transcript.fold(1, AREA);
        assert_eq!(transcript.rows().count(), 23);
        assert_eq!(transcript.at(150).map(|row| (row.section, row.line)), Some((1, None)));
    }

    #[test]
    fn follows_only_new_rows() {
        let mut transcript = transcript();
        transcript.follow(290, AREA);
        assert!(transcript.offset > 0.0);
        transcript.scroll(1e6, AREA);
        transcript.follow(291, AREA);
        assert_eq!(transcript.offset, 0.0);
    }
}
