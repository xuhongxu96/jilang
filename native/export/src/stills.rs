//! Single frames as PNG files.

use std::{fs, path::Path};

use anyhow::{Context, Result};
use jilang_core::Renderer;
use skia_safe::{AlphaType, ColorType, Data, EncodedImageFormat, ImageInfo, images};

use jilang_gpu::{self as gpu, Gpu};

/// Writes `<dir>/<frame>.png` for every frame.
pub fn stills(renderer: &Renderer, gpu: &mut Gpu, frames: &[i32], scale: f32, dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let size = |n: i32| (n as f32 * scale).round() as i32;
    let (w, h) = (size(renderer.width), size(renderer.height));
    let texture = gpu.texture(w, h)?;
    for frame in frames {
        gpu.draw(&texture, (w, h), |canvas| {
            canvas.scale((scale, scale));
            renderer.draw(canvas, *frame)
        })?;
        gpu::wait(&gpu.fence()?)?;
        let info = ImageInfo::new((w, h), ColorType::BGRA8888, AlphaType::Opaque, None);
        let image = images::raster_from_data(&info, Data::new_copy(&gpu::read(&texture)), w as usize * 4)
            .context("no image")?;
        let png = image.encode(None, EncodedImageFormat::PNG, None).context("cannot encode the still")?;
        fs::write(dir.join(format!("{frame}.png")), png.as_bytes())?;
    }
    Ok(())
}
