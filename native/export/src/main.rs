//! jilang-export <video.json> <public dir> <output> [--frames a-b] [--stills 1,2,3]
//! [--scale n] [--quality draft|standard|high] [--cache dir] [--check]
//! [--progress]

use std::{collections::HashMap, fs, path::PathBuf, rc::Rc, str::FromStr, time::Instant};

use anyhow::{Context, Result, anyhow};
use jilang_core::{
    Renderer, Video,
    assets::Files,
    fonts::FontBook,
    provision,
    sound::{Library, Mix},
};
use jilang_export::{movie::Export, stills::stills};
use jilang_gpu::Gpu;

struct Options {
    video: PathBuf,
    public_dir: PathBuf,
    output: PathBuf,
    flags: HashMap<String, String>,
}

impl Options {
    fn read() -> Result<Self> {
        let mut flags = HashMap::new();
        let mut paths = Vec::new();
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.strip_prefix("--") {
                Some(name @ ("check" | "progress")) => drop(flags.insert(name.to_owned(), String::new())),
                Some(name @ ("frames" | "stills" | "scale" | "quality" | "cache")) => {
                    let value = args.next().with_context(|| format!("--{name} needs a value"))?;
                    flags.insert(name.to_owned(), value);
                }
                Some(name) => return Err(anyhow!("unknown option --{name}")),
                None => paths.push(PathBuf::from(arg)),
            }
        }
        let [video, public_dir, output] = <[PathBuf; 3]>::try_from(paths)
            .map_err(|_| anyhow!("usage: jilang-export <video.json> <public dir> <output> [options]"))?;
        Ok(Self { video, public_dir, output, flags })
    }

    fn flag<T: FromStr>(&self, name: &str) -> Result<Option<T>>
    where
        T::Err: std::fmt::Display,
    {
        let value = self.flags.get(name).map(|v| v.parse().map_err(|e| anyhow!("--{name} {v}: {e}")));
        value.transpose()
    }
}

fn main() -> Result<()> {
    let started = Instant::now();
    let o = Options::read()?;
    let json: serde_json::Value = serde_json::from_slice(&fs::read(&o.video)?)?;
    let used = provision::characters(&json);
    let video: Video = serde_json::from_value(json)?;
    let cache = o.flag("cache")?.unwrap_or_else(|| PathBuf::from(".cache/fonts"));
    let fonts = provision::fonts(&video.fonts, &used, &o.public_dir, &cache)?;
    let renderer = Renderer::new(&video, Files::new(o.public_dir.clone()), Rc::new(FontBook::new(fonts)?))?;
    if o.flags.contains_key("check") {
        return Ok(());
    }

    let mut gpu = Gpu::new()?;
    let scale = o.flag("scale")?.unwrap_or(1.0);
    if let Some(list) = o.flags.get("stills") {
        let frames = list.split(',').map(str::parse).collect::<Result<Vec<i32>, _>>()?;
        return stills(&renderer, &mut gpu, &frames, scale, &o.output);
    }

    let mix = Mix::of(&video, &mut Library::new(o.public_dir.clone()))?;
    let prepared = started.elapsed().as_secs_f64();
    let frames = match o.flags.get("frames") {
        Some(range) => {
            let (first, last) = range.split_once('-').context("--frames needs the form a-b")?;
            first.parse()?..(last.parse::<i32>()? + 1).min(renderer.frames)
        }
        None => 0..renderer.frames,
    };
    let quality = o.flag("quality")?.unwrap_or_default();
    let export = Export { renderer: &renderer, mix: &mix, frames, scale, quality };
    let report = export.run(&mut gpu, &o.output, |done| {
        if o.flags.contains_key("progress") && done % 10 == 0 {
            println!("{done}");
        }
        true
    })?;
    let seconds = started.elapsed().as_secs_f64();
    eprintln!(
        "{} frames ({} drawn) in {seconds:.1} s = {:.0} fps ({prepared:.2} s to prepare)",
        report.frames,
        report.drawn,
        report.frames as f64 / seconds,
    );
    Ok(())
}
