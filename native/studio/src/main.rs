//! jilang-studio <public dir> <cache dir>
//!
//! The preview window. `npm run dev` starts it and sends it videos.

mod app;
mod link;
mod pacer;
mod pen;
mod player;
mod screen;
mod stretch;
mod timeline;
mod transcript;
mod videos;
mod view;

use std::{path::PathBuf, thread};

use anyhow::{Context, Result};
use jilang_core::{assets::Files, proxy::Proxies};
use winit::event_loop::EventLoop;

use crate::{app::App, link::Event};

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1).map(PathBuf::from);
    let public_dir = args.next().context("usage: jilang-studio <public dir> <cache dir>")?;
    let cache = args.next().unwrap_or_else(|| PathBuf::from(".cache"));
    let events = EventLoop::with_user_event().build()?;
    let proxy = events.create_proxy();
    let refresh = proxy.clone();
    let proxies = Proxies::new(cache.join("clips"), move || {
        // Fails only when the window is already gone.
        let _ = refresh.send_event(Event::Refresh);
    });
    let mut app = App::new(Files::for_preview(public_dir.clone(), proxies));
    thread::spawn(move || {
        link::listen(public_dir, cache.join("fonts"), |event| {
            let _ = proxy.send_event(event);
        });
    });
    Ok(events.run_app(&mut app)?)
}
