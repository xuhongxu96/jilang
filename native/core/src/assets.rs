//! Pictures, video clips and fonts, loaded once and shared by all elements.

use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::HashMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::{
        Arc,
        mpsc::{Receiver, sync_channel},
    },
    thread,
    time::{Duration, SystemTime},
};

use anyhow::{Context, Result, bail, ensure};
use resvg::{tiny_skia, usvg};
use skia_safe::{AlphaType, Canvas, ColorType, Data, Image, ImageInfo, Paint, Rect, images};

use crate::{fonts::FontBook, nodes::reveal::smooth, proxy::Proxies};

/// Decoded files, kept until they change on disk. Survives the renderer, so a
/// video that was edited shows up again at once.
pub struct Files {
    root: PathBuf,
    pictures: RefCell<HashMap<String, (SystemTime, Rc<Picture>)>>,
    clips: RefCell<HashMap<String, (SystemTime, ClipInfo)>>,
    decoders: RefCell<Decoders>,
    /// Only in a preview.
    proxies: Option<Proxies>,
    /// Loading the system fonts is slow and only SVGs with text need them.
    svg_fonts: OnceCell<Arc<usvg::fontdb::Database>>,
}

impl Files {
    pub fn new(root: PathBuf) -> Rc<Self> {
        Self::with(root, None)
    }

    /// Files that show small copies of video clips as soon as they exist.
    pub fn for_preview(root: PathBuf, proxies: Proxies) -> Rc<Self> {
        Self::with(root, Some(proxies))
    }

    fn with(root: PathBuf, proxies: Option<Proxies>) -> Rc<Self> {
        Rc::new(Self {
            root,
            pictures: RefCell::default(),
            clips: RefCell::default(),
            decoders: RefCell::default(),
            proxies,
            svg_fonts: OnceCell::new(),
        })
    }

    pub fn path(&self, src: &str) -> PathBuf {
        self.root.join(src)
    }

    /// Forgets pictures that no renderer uses.
    pub fn tidy(&self) {
        self.pictures.borrow_mut().retain(|_, (_, picture)| Rc::strong_count(picture) > 1);
    }

    fn changed(&self, src: &str) -> Result<SystemTime> {
        let modified = self.path(src).metadata().and_then(|m| m.modified());
        modified.with_context(|| format!("cannot read \"{src}\""))
    }

    pub fn picture(&self, src: &str) -> Result<Rc<Picture>> {
        let changed = self.changed(src)?;
        if let Some((loaded, picture)) = self.pictures.borrow().get(src)
            && *loaded == changed
        {
            return Ok(picture.clone());
        }
        let bytes = fs::read(self.path(src)).with_context(|| format!("cannot read image \"{src}\""))?;
        let picture = self.decode(src, &bytes).with_context(|| format!("cannot decode image \"{src}\""))?;
        let picture = Rc::new(picture);
        self.pictures.borrow_mut().insert(src.to_owned(), (changed, picture.clone()));
        Ok(picture)
    }

    fn decode(&self, src: &str, bytes: &[u8]) -> Result<Picture> {
        let extension = Path::new(src).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        match extension.as_str() {
            "svg" => {
                let mut options = usvg::Options::default();
                if bytes.windows(5).any(|w| w == b"<text") {
                    options.fontdb = self.svg_fonts.get_or_init(system_fonts).clone();
                }
                Ok(Picture::Vector {
                    tree: Box::new(usvg::Tree::from_data(bytes, &options)?),
                    raster: RefCell::new(None),
                })
            }
            "gif" => decode_gif(bytes),
            _ => {
                let image = Image::from_encoded(Data::new_copy(bytes)).context("unknown image format")?;
                // Decode now, not while a frame is being drawn.
                let image = image.make_raster_image(None, None).context("damaged image")?;
                Ok(Picture::Raster(image.with_default_mipmaps().unwrap_or(image)))
            }
        }
    }

    pub fn clip_info(&self, src: &str) -> Result<ClipInfo> {
        let changed = self.changed(src)?;
        let known =
            self.clips.borrow().get(src).filter(|(loaded, _)| *loaded == changed).map(|(_, info)| *info);
        let info = match known {
            Some(info) => info,
            None => probe(&self.path(src)).with_context(|| format!("cannot read video \"{src}\""))?,
        };
        self.clips.borrow_mut().insert(src.to_owned(), (changed, info));
        if let Some(proxies) = &self.proxies {
            proxies.order(&self.path(src), changed, info.alpha);
        }
        Ok(info)
    }
}

/// What the elements of one video draw with.
pub struct Assets {
    pub files: Rc<Files>,
    pub fonts: Rc<FontBook>,
    pub pace: Cell<Pace>,
}

/// What matters most when a frame is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pace {
    /// Every detail is right, however long it takes.
    #[default]
    Exact,
    /// Never waits for video clips; they show an older frame instead.
    Live,
    /// Only fills caches for a frame that comes soon.
    Ahead,
}

impl Assets {
    pub fn new(files: Rc<Files>, fonts: Rc<FontBook>) -> Self {
        Self { files, fonts, pace: Cell::default() }
    }

    /// Frame `index` of a clip, for the element `user`. Playing forwards is
    /// cheap; jumping is not.
    pub fn clip_frame(&self, user: &str, src: &str, info: &ClipInfo, index: usize) -> Option<Image> {
        let live = match self.pace.get() {
            Pace::Ahead => return None,
            pace => pace == Pace::Live,
        };
        let path = self.files.path(src);
        if let Some(proxy) = self.files.proxies.as_ref().and_then(|p| p.get(&path)) {
            return proxy.frame(index);
        }
        self.files.decoders.borrow_mut().get(user, &path, info, index)?.frame(index, live)
    }
}

/// The decoders that were used last. Two elements never share one, since they
/// may show different moments of the same clip.
#[derive(Default)]
struct Decoders(Vec<(String, Decoder)>);

impl Decoders {
    const MOST: usize = 8;

    fn get(&mut self, user: &str, path: &Path, info: &ClipInfo, index: usize) -> Option<&mut Decoder> {
        let known = self.0.iter().position(|(name, _)| name == user).map(|i| self.0.remove(i));
        let same = known.filter(|(_, decoder)| decoder.path == path && decoder.info == *info);
        let entry = match same {
            Some(entry) if entry.1.is_near(index) => entry,
            other => {
                let mut decoder = Decoder::start(path, info, index).ok()?;
                decoder.last = other.and_then(|(_, mut old)| old.last.take());
                (user.to_owned(), decoder)
            }
        };
        if self.0.len() >= Self::MOST {
            self.0.remove(0);
        }
        self.0.push(entry);
        self.0.last_mut().map(|(_, decoder)| decoder)
    }
}

fn system_fonts() -> Arc<usvg::fontdb::Database> {
    let mut fonts = usvg::fontdb::Database::new();
    fonts.load_system_fonts();
    Arc::new(fonts)
}

pub enum Picture {
    Raster(Image),
    Vector { tree: Box<usvg::Tree>, raster: RefCell<Option<(f32, Image)>> },
    Animated { frames: Vec<Image>, ends: Vec<f64> },
}

impl Picture {
    pub fn size(&self) -> (f32, f32) {
        match self {
            Self::Raster(image) => (image.width() as f32, image.height() as f32),
            Self::Vector { tree, .. } => (tree.size().width(), tree.size().height()),
            Self::Animated { frames, .. } => (frames[0].width() as f32, frames[0].height() as f32),
        }
    }

    pub fn frame_at(&self, seconds: f64, looped: bool) -> usize {
        let Self::Animated { ends, .. } = self else {
            return 0;
        };
        let total = ends[ends.len() - 1];
        let t = if looped { seconds % total } else { seconds.min(total) };
        ends.partition_point(|end| *end <= t).min(ends.len() - 1)
    }

    pub fn draw(&self, canvas: &Canvas, target: Rect, frame: usize) {
        let image = match self {
            Self::Raster(image) => image.clone(),
            Self::Animated { frames, .. } => frames[frame].clone(),
            Self::Vector { tree, raster } => {
                let m = canvas.local_to_device_as_3x3();
                let zoom = m.scale_x().hypot(m.skew_y()).max(m.skew_x().hypot(m.scale_y()));
                let wanted =
                    zoom * (target.width() / tree.size().width()).max(target.height() / tree.size().height());
                match rasterized(tree, raster, wanted) {
                    Some(image) => image,
                    None => return,
                }
            }
        };
        canvas.draw_image_rect_with_sampling_options(&image, None, target, smooth(), &Paint::default());
    }
}

/// The SVG as pixels, at least `wanted` times its own size. Grows in steps, so
/// a picture that zooms is not rendered again for every frame.
fn rasterized(tree: &usvg::Tree, cache: &RefCell<Option<(f32, Image)>>, wanted: f32) -> Option<Image> {
    const MAX_SIDE: f32 = 8192.0;
    if let Some((scale, image)) = &*cache.borrow()
        && *scale >= wanted * 0.999
        && *scale <= wanted * 4.0
    {
        return Some(image.clone());
    }
    let size = tree.size();
    let grown = if cache.borrow().is_some() { wanted * 1.25 } else { wanted };
    let scale = grown.min(MAX_SIDE / size.width().max(size.height())).max(1e-3);
    let (w, h) = ((size.width() * scale).ceil().max(1.0), (size.height() * scale).ceil().max(1.0));
    let mut pixels = tiny_skia::Pixmap::new(w as u32, h as u32)?;
    let transform = tiny_skia::Transform::from_scale(w / size.width(), h / size.height());
    resvg::render(tree, transform, &mut pixels.as_mut());
    let image = from_pixels(pixels.data(), w as i32, h as i32, ColorType::RGBA8888, AlphaType::Premul)?;
    let image = image.with_default_mipmaps().unwrap_or(image);
    *cache.borrow_mut() = Some((scale, image.clone()));
    Some(image)
}

fn from_pixels(pixels: &[u8], w: i32, h: i32, color: ColorType, alpha: AlphaType) -> Option<Image> {
    let info = ImageInfo::new((w, h), color, alpha, None);
    images::raster_from_data(&info, Data::new_copy(pixels), w as usize * 4)
}

fn decode_gif(bytes: &[u8]) -> Result<Picture> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(bytes)?;
    let (width, height) = (decoder.width() as usize, decoder.height() as usize);
    let mut screen = vec![0u8; width * height * 4];
    let (mut frames, mut ends, mut time) = (Vec::new(), Vec::new(), 0.0);
    while let Some(frame) = decoder.read_next_frame()? {
        let before = (frame.dispose == gif::DisposalMethod::Previous).then(|| screen.clone());
        let (left, top) = (frame.left as usize, frame.top as usize);
        let row = frame.width as usize * 4;
        for (y, line) in frame.buffer.chunks_exact(row).enumerate() {
            let start = ((top + y) * width + left) * 4;
            for (target, source) in
                screen[start..start + row].as_chunks_mut::<4>().0.iter_mut().zip(line.as_chunks::<4>().0)
            {
                if source[3] > 0 {
                    target.copy_from_slice(source);
                }
            }
        }
        let image =
            from_pixels(&screen, width as i32, height as i32, ColorType::RGBA8888, AlphaType::Unpremul)
                .context("damaged GIF")?;
        frames.push(image);
        // Browsers slow implausibly fast GIFs down to 10 fps.
        time += if frame.delay <= 1 { 0.1 } else { frame.delay as f64 / 100.0 };
        ends.push(time);
        match frame.dispose {
            gif::DisposalMethod::Background => {
                for y in top..top + frame.height as usize {
                    let start = (y * width + left) * 4;
                    screen[start..start + row].fill(0);
                }
            }
            gif::DisposalMethod::Previous => screen = before.expect("saved above"),
            _ => {}
        }
    }
    ensure!(!frames.is_empty(), "the GIF has no frames");
    Ok(Picture::Animated { frames, ends })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipInfo {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub frames: usize,
    pub alpha: bool,
}

fn probe(path: &Path) -> Result<ClipInfo> {
    let output = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-count_packets"])
        .args([
            "-show_entries",
            "stream=width,height,avg_frame_rate,nb_read_packets:stream_tags=alpha_mode",
            "-of",
            "json",
        ])
        .arg(path)
        .output()
        .context("ffprobe is not installed")?;
    let json: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let stream = &json["streams"][0];
    let number = |key: &str| stream[key].as_u64().with_context(|| format!("the video has no {key}"));
    let rate = stream["avg_frame_rate"].as_str().unwrap_or("0/1");
    let (n, d) = rate.split_once('/').unwrap_or((rate, "1"));
    let fps = n.parse::<f64>()? / d.parse::<f64>()?;
    if !fps.is_finite() || fps <= 0.0 {
        bail!("the video has no frame rate");
    }
    Ok(ClipInfo {
        width: number("width")? as u32,
        height: number("height")? as u32,
        fps,
        frames: stream["nb_read_packets"].as_str().unwrap_or("1").parse()?,
        alpha: ["alpha_mode", "ALPHA_MODE"].iter().any(|tag| stream["tags"][tag] == "1"),
    })
}

/// A running ffmpeg that hands out raw frames in order, some ahead of time.
struct Decoder {
    path: PathBuf,
    info: ClipInfo,
    process: Child,
    frames: Receiver<Vec<u8>>,
    next: usize,
    size: (i32, i32),
    last: Option<Image>,
}

impl Decoder {
    const AHEAD: usize = 6;

    fn start(path: &Path, info: &ClipInfo, index: usize) -> Result<Self> {
        // The VP9 decoder that ffmpeg picks by default drops the alpha channel.
        let decoder: &[&str] = if info.alpha { &["-c:v", "libvpx-vp9"] } else { &[] };
        let start = (index as f64 - 0.25).max(0.0) / info.fps;
        let mut process = Command::new("ffmpeg")
            .args(["-v", "error"])
            .args(decoder)
            .args(["-ss", &format!("{start:.6}"), "-i"])
            .arg(path)
            .args(["-map", "0:v:0", "-f", "rawvideo", "-pix_fmt", "bgra", "-fps_mode", "passthrough", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .context("ffmpeg is not installed")?;
        let mut output = process.stdout.take().context("ffmpeg has no output")?;
        let (send, frames) = sync_channel(Self::AHEAD);
        let bytes = (info.width * info.height * 4) as usize;
        // Ends with the clip, or when the decoder is dropped.
        thread::spawn(move || {
            loop {
                let mut pixels = vec![0; bytes];
                if output.read_exact(&mut pixels).is_err() || send.send(pixels).is_err() {
                    break;
                }
            }
        });
        let size = (info.width as i32, info.height as i32);
        Ok(Self { path: path.to_owned(), info: *info, process, frames, next: index, size, last: None })
    }

    /// Whether frame `index` comes soon enough to wait for it.
    fn is_near(&self, index: usize) -> bool {
        index + 1 >= self.next && index < self.next + 60
    }

    /// Holds the last frame at the end of the clip, and in a `live` preview
    /// whenever decoding falls behind.
    fn frame(&mut self, index: usize, live: bool) -> Option<Image> {
        let patience = Duration::from_millis(if live { 4 } else { 10_000 });
        let mut newest = None;
        while self.next <= index {
            let Ok(pixels) = self.frames.recv_timeout(patience) else { break };
            newest = Some(pixels);
            self.next += 1;
        }
        if let Some(pixels) = newest {
            let info = ImageInfo::new(self.size, ColorType::BGRA8888, AlphaType::Unpremul, None);
            self.last = images::raster_from_data(&info, Data::new_copy(&pixels), self.size.0 as usize * 4);
        }
        self.last.clone()
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
