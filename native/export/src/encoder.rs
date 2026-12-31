//! Feeds finished pictures to x264 through ffmpeg. On the machines measured,
//! x264 is faster than the hardware encoder, which has a fixed speed however
//! little a picture changes, and its files are a third of the size.

use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    ops::Range,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    str::FromStr,
    sync::{
        Arc, Mutex,
        mpsc::{SyncSender, sync_channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use jilang_core::sound::{Mix, RATE};
use objc2_metal::MTLBuffer;

use jilang_gpu::{Buffer, Gpu};

/// Pictures that may queue up between the GPU and ffmpeg.
const QUEUE: usize = 8;

struct Memory {
    buffer: Buffer,
    pool: Pool,
}

// Metal buffers may be used from any thread; the fence that the exporter waits
// for before handing a picture on orders the GPU's writes before these reads.
unsafe impl Send for Memory {}
unsafe impl Sync for Memory {}

impl Drop for Memory {
    fn drop(&mut self) {
        if let Ok(mut pool) = self.pool.lock() {
            pool.push(self.buffer.clone());
        }
    }
}

/// One NV12 picture. Clones share the memory, so a still scene costs nothing.
#[derive(Clone)]
pub struct Picture(Arc<Memory>);

impl Picture {
    pub fn buffer(&self) -> &Buffer {
        &self.0.buffer
    }

    fn bytes(&self) -> &[u8] {
        let buffer = self.buffer();
        unsafe { std::slice::from_raw_parts(buffer.contents().as_ptr().cast(), buffer.length()) }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Quality {
    /// For a quick look.
    Draft,
    /// For uploading: the platforms encode every video again, so a source that
    /// looks lossless is enough.
    #[default]
    Standard,
    /// For keeping; takes several times as long.
    High,
}

impl FromStr for Quality {
    type Err = anyhow::Error;

    fn from_str(name: &str) -> Result<Self> {
        Ok(match name {
            "draft" => Self::Draft,
            "standard" => Self::Standard,
            "high" => Self::High,
            _ => bail!("unknown quality \"{name}\" (use draft, standard or high)"),
        })
    }
}

impl Quality {
    fn arguments(self) -> [&'static str; 4] {
        match self {
            Self::Draft => ["-preset", "ultrafast", "-crf", "26"],
            Self::Standard => ["-preset", "veryfast", "-crf", "18"],
            Self::High => ["-preset", "slow", "-crf", "15"],
        }
    }
}

/// A mixed soundtrack in a temporary file.
pub struct Soundtrack(PathBuf);

impl Soundtrack {
    /// Mixes the sound of the given samples of a video.
    pub fn write(mix: &Mix, mut range: Range<usize>) -> Result<Self> {
        let track = Self(std::env::temp_dir().join(format!("jilang-{}.f32", std::process::id())));
        let mut file = BufWriter::new(File::create(&track.0)?);
        let mut block = vec![[0.0; 2]; RATE as usize];
        while !range.is_empty() {
            let count = block.len().min(range.len());
            mix.render(range.start, &mut block[..count]);
            let bytes: Vec<u8> = block[..count].iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
            file.write_all(&bytes)?;
            range.start += count;
        }
        file.flush()?;
        Ok(track)
    }
}

impl Drop for Soundtrack {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub struct Format {
    pub size: (i32, i32),
    pub fps: i32,
    pub quality: Quality,
}

type Pool = Arc<Mutex<Vec<Buffer>>>;

pub struct Encoder {
    process: Child,
    queue: Option<SyncSender<Picture>>,
    feeder: Option<JoinHandle<std::io::Result<()>>>,
    pool: Pool,
    bytes: usize,
    output: PathBuf,
    partial: PathBuf,
    _sound: Option<Soundtrack>,
    pub waited: Duration,
}

impl Encoder {
    /// Writes what YouTube, Instagram and TikTok recommend for uploads.
    pub fn start(output: &Path, format: &Format, sound: Option<Soundtrack>) -> Result<Self> {
        let (width, height) = format.size;
        let fps = format.fps;
        ensure!(width % 2 == 0 && height % 2 == 0, "the video's width and height must be even");
        // Written next to the output first, so a failure leaves no broken file.
        let extension = output.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
        ensure!(matches!(extension, "mp4" | "mov"), "the output must be an .mp4 or .mov file");
        let partial = output.with_extension(format!("part.{extension}"));
        if let Some(dir) = output.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut command = Command::new("ffmpeg");
        command.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "nv12"]).args([
            "-s",
            &format!("{width}x{height}"),
            "-r",
            &fps.to_string(),
            "-i",
            "-",
        ]);
        if let Some(Soundtrack(file)) = &sound {
            command.args(["-f", "f32le", "-ar", &RATE.to_string(), "-ac", "2", "-i"]).arg(file);
            command.args(["-c:a", "aac", "-b:a", "320k"]);
        }
        let mut process = command
            .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-profile:v", "high"])
            .args(format.quality.arguments())
            .args(["-bf", "2", "-g", &(fps * 2).to_string(), "-flags", "+cgop"])
            .args(["-x264-params", "colorprim=bt709:transfer=bt709:colormatrix=bt709:fullrange=off"])
            .args(["-map_metadata", "-1", "-fflags", "+bitexact", "-movflags", "+faststart"])
            .arg(&partial)
            .stdin(Stdio::piped())
            .spawn()
            .context("ffmpeg is not installed")?;
        let mut input = process.stdin.take().context("ffmpeg takes no input")?;
        let (queue, pictures) = sync_channel::<Picture>(QUEUE);
        let feeder = std::thread::spawn(move || pictures.iter().try_for_each(|p| input.write_all(p.bytes())));
        Ok(Self {
            process,
            queue: Some(queue),
            feeder: Some(feeder),
            pool: Arc::default(),
            bytes: (width * height * 3 / 2) as usize,
            output: output.to_owned(),
            partial,
            _sound: sound,
            waited: Duration::ZERO,
        })
    }

    /// Memory for a new picture; reuses what the encoder is done with.
    pub fn picture(&self, gpu: &Gpu) -> Result<Picture> {
        let free = self.pool.lock().map_err(|_| anyhow!("the encoder crashed"))?.pop();
        let buffer = match free {
            Some(buffer) => buffer,
            None => gpu.buffer(self.bytes)?,
        };
        Ok(Picture(Arc::new(Memory { buffer, pool: self.pool.clone() })))
    }

    pub fn push(&mut self, picture: Picture) -> Result<()> {
        let started = Instant::now();
        let queue = self.queue.as_ref().context("the encoder has finished")?;
        queue.send(picture).ok().context("ffmpeg stopped early")?;
        self.waited += started.elapsed();
        Ok(())
    }

    pub fn finish(mut self) -> Result<()> {
        drop(self.queue.take());
        if let Some(feeder) = self.feeder.take() {
            feeder.join().map_err(|_| anyhow!("the encoder crashed"))?.context("cannot write to ffmpeg")?;
        }
        ensure!(self.process.wait()?.success(), "ffmpeg failed");
        fs::rename(&self.partial, &self.output)?;
        Ok(())
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // Does nothing after `finish`; stops an export that failed or was cancelled.
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = fs::remove_file(&self.partial);
    }
}
