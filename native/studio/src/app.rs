//! The studio's state, and what keys, clicks and messages change in it.

use std::{collections::HashMap, rc::Rc, time::Instant};

use anyhow::Result;
use jilang_core::{
    Renderer,
    assets::Files,
    fonts::{FontBook, FontFile},
};
use skia_safe::{Point, Rect, textlayout::FontCollection};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, Ime, KeyEvent, Modifiers, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    keyboard::{Key, NamedKey},
    window::WindowId,
};

use crate::{
    link::{self, Event, ExportState, Loaded},
    pacer::Pacer,
    pen,
    player::{Player, SPEEDS},
    screen::Screen,
    timeline::Timeline,
    transcript::Transcript,
    videos::{Entry, Key as SortKey, Order},
    view::{self, Layout},
};

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Open(String),
    Search,
    /// Sorts the videos by this, or the other way around if they already are.
    Sort(SortKey),
    PlayPause,
    Step(i32),
    Seek(i32),
    Scrub,
    /// Plays at this speed, or normally again if it is already set.
    Speed(f64),
    Faster(i32),
    RangeStart,
    RangeEnd,
    RangeClear,
    Transcript,
    /// Opens or closes a scene in the transcript.
    Fold(usize),
    Export,
    Reveal(String),
    Nothing,
}

pub struct Project {
    pub id: String,
    pub renderer: Renderer,
    pub timeline: Timeline,
    pub transcript: Transcript,
    /// Frames that playback repeats.
    pub range: Option<(i32, i32)>,
}

pub struct App {
    /// In the order of their names.
    pub videos: Vec<Entry>,
    pub order: Order,
    pub search: String,
    /// Text that an input method is still composing.
    pub composing: String,
    pub searching: bool,
    pub list_offset: f32,
    /// Whether the transcript is open.
    pub shows_transcript: bool,
    /// The video asked for; its project follows a moment later.
    pub wanted: Option<String>,
    pub project: Option<Project>,
    pub error: Option<String>,
    pub exports: HashMap<String, ExportState>,
    pub player: Player,
    pub fonts: FontCollection,
    pub mouse: Point,
    files: Rc<Files>,
    book: Option<(Vec<FontFile>, Rc<FontBook>)>,
    zones: Vec<(Rect, Action)>,
    layout: Layout,
    scrubbing: bool,
    modifiers: Modifiers,
    screen: Option<Screen>,
    pace: Pacer,
}

impl App {
    pub fn new(files: Rc<Files>) -> Self {
        Self {
            videos: Vec::new(),
            order: Order::default(),
            search: String::new(),
            composing: String::new(),
            searching: false,
            list_offset: 0.0,
            shows_transcript: true,
            wanted: None,
            project: None,
            error: None,
            exports: HashMap::new(),
            player: Player::new(),
            fonts: pen::fonts(),
            mouse: Point::default(),
            files,
            book: None,
            zones: Vec::new(),
            layout: Layout::default(),
            scrubbing: false,
            modifiers: Modifiers::default(),
            screen: None,
            pace: Pacer::default(),
        }
    }

    /// Videos whose id or path contains every word of the search, in the
    /// chosen order.
    pub fn found(&self) -> Vec<Entry> {
        let words: Vec<String> = self.search.to_lowercase().split_whitespace().map(String::from).collect();
        let matches = |v: &&Entry| {
            let text = format!("{} {}", v.id, v.file).to_lowercase();
            words.iter().all(|w| text.contains(w))
        };
        let mut found: Vec<Entry> = self.videos.iter().filter(matches).cloned().collect();
        self.order.sort(&mut found);
        found
    }

    fn redraw(&self) {
        if let Some(screen) = &self.screen {
            screen.window.request_redraw();
        }
    }

    fn show(&mut self, loaded: Loaded) -> Result<()> {
        let Loaded { id, video, fonts, transcript } = loaded;
        if self.wanted.as_ref().is_some_and(|wanted| *wanted != id) {
            return Ok(());
        }
        let renderer = Renderer::new(&video, self.files.clone(), self.font_book(fonts)?)?;
        let mut timeline = Timeline::new(&video);
        let mut transcript = Transcript::new(transcript, &video);
        let last = renderer.frames - 1;
        let old = self.project.take().filter(|p| p.id == id);
        let range = old.as_ref().and_then(|p| p.range).filter(|(_, to)| *to <= renderer.frames);
        let frame = self.player.frame();
        self.player.set_fps(renderer.fps);
        match old {
            Some(old) => {
                timeline.keep_view(&old.timeline);
                transcript.keep_view(&old.transcript);
                if frame > last {
                    self.player.seek(last);
                }
            }
            None => {
                self.player.pause();
                self.player.set_mix(Default::default());
                self.player.seek(0);
                self.files.tidy();
                if let Some(screen) = &self.screen {
                    screen.gpu.forget_pictures();
                    screen.window.set_title(&id);
                }
            }
        }
        self.pace = Pacer::default();
        self.project = Some(Project { id, renderer, timeline, transcript, range });
        self.apply_range();
        self.error = None;
        Ok(())
    }

    /// Building fonts and drawing their glyphs again takes most of the time
    /// of an update, and most updates do not change them.
    fn font_book(&mut self, files: Vec<FontFile>) -> Result<Rc<FontBook>> {
        if let Some((known, book)) = &self.book
            && *known == files
        {
            return Ok(book.clone());
        }
        let book = Rc::new(FontBook::new(files.clone())?);
        self.book = Some((files, book.clone()));
        Ok(book)
    }

    fn apply_range(&self) {
        if let Some(project) = &self.project {
            let range = project.range.unwrap_or((0, project.renderer.frames));
            self.player.set_range(range.0..range.1, project.range.is_some());
        }
    }

    fn receive(&mut self, event: Event, events: &ActiveEventLoop) {
        match event {
            Event::Refresh => {}
            Event::Closed => events.exit(),
            Event::Videos(videos) => self.videos = videos,
            Event::Video(loaded) => {
                if let Err(error) = self.show(*loaded) {
                    self.error = Some(format!("{error:#}"));
                }
            }
            Event::Sound { id, mix } => {
                if self.project.as_ref().is_some_and(|p| p.id == id) {
                    self.player.set_mix(mix);
                }
            }
            Event::Error { id, message } => {
                if self.wanted.as_ref().is_none_or(|wanted| *wanted == id) {
                    self.error = Some(message);
                }
            }
            Event::Export { id, state } => {
                if let ExportState::Failed(message) = &state {
                    self.error = Some(message.clone());
                }
                self.exports.insert(id, state);
            }
        }
    }

    fn act(&mut self, action: Action) {
        let frame = self.player.frame();
        let frames = self.project.as_ref().map_or(1, |p| p.renderer.frames);
        match action {
            Action::Nothing => {}
            Action::Open(id) => {
                link::open(&id);
                self.error = None;
                self.wanted = Some(id);
            }
            Action::Search => self.set_searching(true),
            Action::Sort(key) => {
                self.order = self.order.choose(key);
                self.list_offset = 0.0;
            }
            Action::PlayPause if self.player.is_playing() => self.player.pause(),
            Action::PlayPause => self.player.play(),
            Action::Step(by) => {
                self.player.pause();
                self.player.seek((frame + by).clamp(0, frames - 1));
            }
            Action::Seek(to) => self.player.seek(to.clamp(0, frames - 1)),
            Action::Scrub => {
                self.scrubbing = true;
                self.scrub();
            }
            Action::Speed(speed) => {
                self.player.set_speed(if speed == self.player.speed() { 1.0 } else { speed });
            }
            Action::Faster(by) => {
                let now = SPEEDS.iter().position(|s| *s == self.player.speed()).unwrap_or(2) as i32;
                self.player.set_speed(SPEEDS[(now + by).clamp(0, SPEEDS.len() as i32 - 1) as usize]);
            }
            Action::RangeStart | Action::RangeEnd | Action::RangeClear => {
                if let Some(project) = &mut self.project {
                    let (from, to) = project.range.unwrap_or((0, frames));
                    project.range = match action {
                        Action::RangeStart => Some((frame, if to > frame { to } else { frames })),
                        Action::RangeEnd => Some((if from <= frame { from } else { 0 }, frame + 1)),
                        _ => None,
                    };
                }
                self.apply_range();
            }
            Action::Transcript => self.shows_transcript = !self.shows_transcript,
            Action::Fold(scene) => {
                if let Some(project) = &mut self.project {
                    project.transcript.fold(scene, self.layout.transcript);
                }
            }
            Action::Export => {
                if let Some(project) = &self.project
                    && !matches!(self.exports.get(&project.id), Some(ExportState::Running(..)))
                {
                    link::export(&project.id);
                    self.exports.insert(project.id.clone(), ExportState::Running(0, frames));
                }
            }
            Action::Reveal(file) => link::reveal(&file),
        }
    }

    fn scrub(&mut self) {
        if let Some(project) = &self.project {
            self.player.seek(project.timeline.frame_at(self.mouse.x, self.layout.timeline));
        }
    }

    fn set_searching(&mut self, on: bool) {
        self.searching = on;
        self.composing.clear();
        if let Some(screen) = &self.screen {
            screen.window.set_ime_allowed(on);
        }
    }

    fn click(&mut self) {
        let action =
            self.zones.iter().rev().find(|(zone, _)| pen::inside(zone, self.mouse)).map(|(_, a)| a.clone());
        if self.searching && action != Some(Action::Search) {
            self.set_searching(false);
        }
        if let Some(action) = action {
            self.act(action);
        }
    }

    fn scroll(&mut self, dx: f32, dy: f32) {
        let modifiers = self.modifiers.state();
        if pen::inside(&self.layout.list, self.mouse) {
            let height = self.found().len() as f32 * view::ITEM;
            let most = (height - self.layout.list.height()).max(0.0);
            self.list_offset = (self.list_offset - dy).clamp(0.0, most);
        } else if pen::inside(&self.layout.transcript, self.mouse)
            && let Some(project) = &mut self.project
        {
            project.transcript.scroll(dy, self.layout.transcript);
        } else if pen::inside(&self.layout.timeline, self.mouse)
            && let Some(project) = &mut self.project
        {
            if modifiers.super_key() || modifiers.control_key() {
                project.timeline.zoom((dy as f64 * 0.01).exp(), self.mouse.x, self.layout.timeline);
            } else {
                let by = if dx.abs() > dy.abs() { dx } else { dy };
                project.timeline.scroll(by, self.layout.timeline);
            }
        }
    }

    fn type_text(&mut self, event: &KeyEvent) {
        match &event.logical_key {
            Key::Named(NamedKey::Escape) => {
                self.search.clear();
                self.set_searching(false);
            }
            Key::Named(NamedKey::Enter) => {
                if let Some(first) = self.found().into_iter().next() {
                    self.act(Action::Open(first.id));
                }
                self.set_searching(false);
            }
            Key::Named(NamedKey::Backspace) => drop(self.search.pop()),
            _ => {
                let text = event.text.as_deref().unwrap_or("");
                self.search.extend(text.chars().filter(|c| !c.is_control()));
            }
        }
        self.list_offset = 0.0;
    }

    fn press(&mut self, event: &KeyEvent) {
        let modifiers = self.modifiers.state();
        if modifiers.super_key() {
            match event.logical_key.to_text() {
                Some("f") => self.act(Action::Search),
                Some("e") => self.act(Action::Export),
                _ => {}
            }
            return;
        }
        if self.searching {
            return self.type_text(event);
        }
        let fps = self.project.as_ref().map_or(30, |p| p.renderer.fps);
        let step = if modifiers.shift_key() { fps } else { 1 };
        let action = match &event.logical_key {
            Key::Named(NamedKey::Space) if !event.repeat => Action::PlayPause,
            Key::Named(NamedKey::ArrowLeft) => Action::Step(-step),
            Key::Named(NamedKey::ArrowRight) => Action::Step(step),
            Key::Named(NamedKey::Home) => Action::Seek(0),
            Key::Named(NamedKey::End) => Action::Seek(i32::MAX),
            Key::Named(NamedKey::Escape) => Action::RangeClear,
            Key::Character(c) => match c.as_str() {
                "i" => Action::RangeStart,
                "o" => Action::RangeEnd,
                "x" => Action::RangeClear,
                "[" => Action::Faster(-1),
                "]" => Action::Faster(1),
                "t" => Action::Transcript,
                "/" => Action::Search,
                _ => return,
            },
            _ => return,
        };
        self.act(action);
    }

    fn draw(&mut self) {
        let Some(mut screen) = self.screen.take() else { return };
        let size = screen.window.inner_size().to_logical::<f32>(screen.window.scale_factor());
        if let Some(project) = &self.project {
            screen.set_quality(self.pace.start(&self.player, project, self.scrubbing));
        }
        let scale = screen.scale();
        if let Some(project) = &mut self.project {
            let frame = self.player.frame();
            if self.player.is_playing() && !self.scrubbing {
                project.timeline.follow(frame, self.layout.timeline);
            }
            // Someone who is reading it wants it to stay where it is.
            if !pen::inside(&self.layout.transcript, self.mouse) {
                project.transcript.follow(frame, self.layout.transcript);
            }
        }
        let mut drawn = None;
        let result = screen.draw(|canvas| {
            canvas.scale((scale, scale));
            drawn = Some(view::draw(self, canvas, (size.width, size.height))?);
            Ok(())
        });
        if let Some((layout, zones)) = drawn {
            (self.layout, self.zones) = (layout, zones);
        }
        if let Err(error) = result {
            eprintln!("[studio] {error:#}");
        }
        self.screen = Some(screen);
    }
}

impl ApplicationHandler<Event> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.screen.is_some() {
            return;
        }
        events.set_control_flow(ControlFlow::Wait);
        match Screen::new(events) {
            Ok(screen) => self.screen = Some(screen),
            Err(error) => {
                eprintln!("[studio] {error:#}");
                events.exit();
            }
        }
    }

    fn user_event(&mut self, events: &ActiveEventLoop, event: Event) {
        self.receive(event, events);
        self.redraw();
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => return events.exit(),
            WindowEvent::RedrawRequested => return self.draw(),
            WindowEvent::Resized(_) => {
                if let Some(screen) = &self.screen {
                    screen.resize();
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers,
            WindowEvent::CursorMoved { position, .. } => {
                let scale = self.screen.as_ref().map_or(1.0, |s| s.window.scale_factor());
                self.mouse = Point::new((position.x / scale) as f32, (position.y / scale) as f32);
                if self.scrubbing {
                    self.scrub();
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => match state {
                ElementState::Pressed => self.click(),
                ElementState::Released => self.scrubbing = false,
            },
            WindowEvent::MouseWheel { delta, .. } => {
                let scale = self.screen.as_ref().map_or(1.0, |s| s.window.scale_factor());
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x * 20.0, y * 20.0),
                    MouseScrollDelta::PixelDelta(p) => ((p.x / scale) as f32, (p.y / scale) as f32),
                };
                self.scroll(dx, dy);
            }
            WindowEvent::PinchGesture { delta, .. } => {
                if let Some(project) = &mut self.project {
                    project.timeline.zoom((delta * 2.0).exp(), self.mouse.x, self.layout.timeline);
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.press(&event);
            }
            WindowEvent::Ime(Ime::Preedit(text, _)) => self.composing = text,
            WindowEvent::Ime(Ime::Commit(text)) => {
                self.composing.clear();
                self.search.push_str(&text);
                self.list_offset = 0.0;
            }
            _ => return,
        }
        self.redraw();
    }

    /// Runs when there is nothing left to do: draws the next frame when its
    /// time has come, and prepares later ones until then.
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let (Some(project), Some(screen)) = (&self.project, &mut self.screen) else { return };
        if self.pace.is_due(&self.player) {
            screen.window.request_redraw();
            events.set_control_flow(ControlFlow::Wait);
        } else if !self.player.is_playing() {
            events.set_control_flow(ControlFlow::Wait);
        } else if let Err(error) = self.pace.prepare(project, screen, view::fit(project, self.layout.stage)) {
            eprintln!("[studio] {error:#}");
        } else {
            let next = Instant::now() + self.player.until_next_frame();
            events.set_control_flow(ControlFlow::WaitUntil(next));
        }
    }
}
