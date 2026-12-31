//! Small copies of video clips for the preview. Every frame is a picture of
//! its own, so any of them appears at once, in any order, without a decoder
//! that has to start somewhere and play on. Exports use the original clips.

use std::{
    collections::HashMap,
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    os::unix::fs::FileExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{Sender, channel},
    },
    thread,
    time::SystemTime,
};

use anyhow::{Context, Result, ensure};
use skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo, images};

use crate::cache;

/// The longest side of a proxy, enough for a picture on part of a screen.
const SIDE: u32 = 1280;

/// One proxy: JPEG pictures in a row, and a second file of them for the alpha
/// channel of clips that have one.
pub struct Proxy {
    colors: Pictures,
    alpha: Option<Pictures>,
}

impl Proxy {
    fn open(stem: &Path) -> Result<Self> {
        let alpha = stem.with_extension("alpha");
        Ok(Self {
            colors: Pictures::open(&stem.with_extension("color"))?,
            alpha: alpha.exists().then(|| Pictures::open(&alpha)).transpose()?,
        })
    }

    pub fn frame(&self, index: usize) -> Option<Image> {
        let colors = self.colors.get(index)?;
        let Some(alpha) = &self.alpha else {
            return colors.make_raster_image(None, None);
        };
        let size = (colors.width(), colors.height());
        let mut pixels = read(&colors, size)?;
        let alpha = read(&alpha.get(index)?, size)?;
        for (pixel, alpha) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(alpha.as_chunks::<4>().0) {
            pixel[3] = alpha[0];
        }
        let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Unpremul, None);
        images::raster_from_data(&info, Data::new_copy(&pixels), size.0 as usize * 4)
    }
}

fn read(image: &Image, size: (i32, i32)) -> Option<Vec<u8>> {
    let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Unpremul, None);
    let row = size.0 as usize * 4;
    let mut pixels = vec![0; row * size.1 as usize];
    let hint = skia_safe::image::CachingHint::Disallow;
    image.read_pixels(&info, &mut pixels, row, (0, 0), hint).then_some(pixels)
}

/// A file of JPEG pictures and where each of them starts.
struct Pictures {
    file: File,
    starts: Vec<u64>,
}

impl Pictures {
    fn open(path: &Path) -> Result<Self> {
        let bytes = fs::read(path)?;
        let mut starts = picture_starts(&bytes);
        ensure!(!starts.is_empty(), "{} has no pictures", path.display());
        starts.push(bytes.len() as u64);
        Ok(Self { file: File::open(path)?, starts })
    }

    /// Picture `index`, or the last one.
    fn get(&self, index: usize) -> Option<Image> {
        let index = index.min(self.starts.len() - 2);
        let (start, end) = (self.starts[index], self.starts[index + 1]);
        let mut bytes = vec![0; (end - start) as usize];
        self.file.read_exact_at(&mut bytes, start).ok()?;
        Image::from_encoded(Data::new_copy(&bytes))
    }
}

/// Inside a JPEG picture the end marker cannot occur, so an end followed by a
/// beginning is always the border between two pictures.
fn picture_starts(bytes: &[u8]) -> Vec<u64> {
    const BORDER: [u8; 4] = [0xff, 0xd9, 0xff, 0xd8];
    let first = bytes.starts_with(&BORDER[2..]).then_some(0);
    let borders = bytes.windows(4).enumerate().filter(|(_, w)| *w == BORDER);
    first.into_iter().chain(borders.map(|(i, _)| i as u64 + 2)).collect()
}

type Known = Arc<Mutex<HashMap<PathBuf, (SystemTime, Option<Arc<Proxy>>)>>>;

struct Order {
    path: PathBuf,
    changed: SystemTime,
    alpha: bool,
}

/// Makes proxies in the background, one after the other.
pub struct Proxies {
    known: Known,
    orders: Sender<Order>,
}

impl Proxies {
    /// `done` runs whenever a proxy becomes available.
    pub fn new(dir: PathBuf, done: impl Fn() + Send + 'static) -> Self {
        let known = Known::default();
        let (orders, waiting) = channel::<Order>();
        let results = known.clone();
        thread::spawn(move || {
            cache::tidy(&dir);
            for order in waiting {
                match provide(&dir, &order) {
                    Ok(proxy) => {
                        let entry = (order.changed, Some(Arc::new(proxy)));
                        results.lock().unwrap_or_else(PoisonError::into_inner).insert(order.path, entry);
                        done();
                    }
                    // The preview then plays the clip itself.
                    Err(error) => eprintln!("[proxy] {}: {error:#}", order.path.display()),
                }
            }
        });
        Self { known, orders }
    }

    /// Asks for the proxy of a clip, unless that happened before.
    pub fn order(&self, path: &Path, changed: SystemTime, alpha: bool) {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if known.get(path).is_none_or(|(time, _)| *time != changed) {
            known.insert(path.to_owned(), (changed, None));
            // Fails only when the thread is gone; the clip itself still plays.
            let _ = self.orders.send(Order { path: path.to_owned(), changed, alpha });
        }
    }

    pub fn get(&self, path: &Path) -> Option<Arc<Proxy>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner).get(path)?.1.clone()
    }
}

fn provide(dir: &Path, order: &Order) -> Result<Proxy> {
    let hash = |value: &dyn Fn(&mut DefaultHasher)| {
        let mut hasher = DefaultHasher::new();
        value(&mut hasher);
        format!("{:016x}", hasher.finish())
    };
    let clip = hash(&|h| order.path.hash(h));
    let version = hash(&|h| (order.changed, order.alpha, SIDE).hash(h));
    let stem = dir.join(format!("{clip}-{version}"));
    if let Ok(proxy) = Proxy::open(&stem) {
        cache::touch(&stem.with_extension("color"));
        cache::touch(&stem.with_extension("alpha"));
        return Ok(proxy);
    }
    fs::create_dir_all(dir)?;
    // Proxies of earlier versions of the clip are of no more use.
    for old in fs::read_dir(dir)?.flatten() {
        if old.file_name().to_string_lossy().starts_with(&clip) {
            let _ = fs::remove_file(old.path());
        }
    }
    make(order, &stem)?;
    Proxy::open(&stem)
}

fn make(order: &Order, stem: &Path) -> Result<()> {
    // JPEG has its own color matrix and range.
    let scale = format!(
        "scale='min({SIDE},iw)':'min({SIDE},ih)':force_original_aspect_ratio=decrease\
         :out_color_matrix=bt601:out_range=pc"
    );
    let partial = |kind: &str| stem.with_extension(format!("{kind}.part"));
    // Runs behind everything else, so that playback stays fluent.
    let mut ffmpeg = Command::new("nice");
    ffmpeg.args(["-n", "15", "ffmpeg", "-v", "error", "-y"]);
    let picture = ["-fps_mode", "passthrough", "-c:v", "mjpeg", "-q:v", "4", "-f", "image2pipe"];
    if order.alpha {
        // The decoder that ffmpeg picks by default drops the alpha channel.
        ffmpeg.args(["-c:v", "libvpx-vp9", "-i"]).arg(&order.path);
        let split = format!("[0:v:0]split[a][b];[a]{scale}[color];[b]alphaextract,{scale}[alpha]");
        ffmpeg.args(["-filter_complex", &split]);
        ffmpeg.args(["-map", "[color]", "-pix_fmt", "yuvj420p"]).args(picture).arg(partial("color"));
        ffmpeg.args(["-map", "[alpha]", "-pix_fmt", "yuvj420p"]).args(picture).arg(partial("alpha"));
    } else {
        ffmpeg.arg("-i").arg(&order.path);
        ffmpeg.args(["-map", "0:v:0", "-vf", &scale, "-pix_fmt", "yuvj420p"]);
        ffmpeg.args(picture).arg(partial("color"));
    }
    let status = ffmpeg.stdin(Stdio::null()).status().context("ffmpeg is not installed")?;
    ensure!(status.success(), "ffmpeg failed");
    if order.alpha {
        fs::rename(partial("alpha"), stem.with_extension("alpha"))?;
    }
    fs::rename(partial("color"), stem.with_extension("color"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::picture_starts;

    #[test]
    fn finds_every_picture() {
        let (a, b) = ([0xff, 0xd8, 1, 0xff, 0, 2, 0xff, 0xd9], [0xff, 0xd8, 3, 0xff, 0xd9]);
        assert_eq!(picture_starts(&[&a[..], &b, &a].concat()), [0, 8, 13]);
        assert!(picture_starts(b"").is_empty());
    }
}
