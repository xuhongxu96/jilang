//! Skia's Graphite backend on Metal, and the conversion of finished frames to
//! what video encoders read.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_foundation::NSString;
use objc2_metal::*;
use skia_safe::{Canvas, ColorType, Image, gpu::graphite, image::RequiredProperties};

pub type Texture = Retained<ProtocolObject<dyn MTLTexture>>;
pub type Buffer = Retained<ProtocolObject<dyn MTLBuffer>>;
pub type Fence = Retained<ProtocolObject<dyn MTLCommandBuffer>>;

pub struct Gpu {
    recorder: graphite::Recorder,
    context: graphite::Context,
    converter: Retained<ProtocolObject<dyn MTLComputePipelineState>>,
    pub device: Retained<ProtocolObject<dyn MTLDevice>>,
    queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    uploads: Uploads,
}

/// Uploads every picture once. Graphite skips images that are not textures.
#[derive(Default, Clone)]
struct Uploads(Arc<Mutex<Uploaded>>);

#[derive(Default)]
struct Uploaded {
    images: HashMap<(u32, bool), Image>,
    bytes: usize,
}

impl graphite::ImageProvider for Uploads {
    fn find_or_create(
        &self,
        recorder: &graphite::BorrowedRecorder,
        image: &Image,
        required: RequiredProperties,
    ) -> Option<Image> {
        const BUDGET: usize = 1 << 30;
        let key = (image.unique_id(), required.mipmapped);
        let mut uploaded = self.0.lock().ok()?;
        if let Some(known) = uploaded.images.get(&key) {
            return Some(known.clone());
        }
        let texture = recorder.texture_from_image(image, required)?;
        if uploaded.bytes > BUDGET {
            *uploaded = Uploaded::default();
        }
        uploaded.bytes += (image.width() * image.height() * 4) as usize;
        uploaded.images.insert(key, texture.clone());
        Some(texture)
    }
}

impl Gpu {
    pub fn new() -> Result<Self> {
        let device = MTLCreateSystemDefaultDevice().context("no Metal device")?;
        let queue = device.newCommandQueue().context("no Metal queue")?;
        let backend = unsafe {
            graphite::mtl::BackendContext::new(
                Retained::as_ptr(&device).cast_mut().cast(),
                Retained::as_ptr(&queue).cast_mut().cast(),
            )
        };
        let mut context =
            graphite::mtl::context_factory::make_metal(&backend, None).context("no Skia context")?;
        let uploads = Uploads::default();
        let mut options = graphite::RecorderOptions::new();
        options.set_image_provider(uploads.clone());
        let recorder = context.make_recorder(Some(&options)).context("no Skia recorder")?;
        let source = NSString::from_str(include_str!("yuv.metal"));
        let library = device.newLibraryWithSource_options_error(&source, None).map_err(|e| anyhow!("{e}"))?;
        let function =
            library.newFunctionWithName(&NSString::from_str("nv12")).context("no conversion shader")?;
        let converter =
            device.newComputePipelineStateWithFunction_error(&function).map_err(|e| anyhow!("{e}"))?;
        Ok(Self { recorder, context, converter, device, queue, uploads })
    }

    /// Runs `draw` on a texture and submits it without waiting.
    pub fn draw(
        &mut self,
        texture: &Texture,
        (w, h): (i32, i32),
        draw: impl FnOnce(&Canvas) -> Result<()>,
    ) -> Result<()> {
        let handle = Retained::as_ptr(texture).cast_mut().cast();
        let target = unsafe { graphite::mtl::backend_textures::make_metal((w, h), handle) };
        let mut surface = graphite::surfaces::wrap_backend_texture(
            &mut self.recorder,
            &target,
            ColorType::BGRA8888,
            None,
            None,
        )
        .context("cannot draw into the frame")?;
        let drawn = draw(surface.canvas());
        drop(surface);
        let mut recording = self.recorder.snap().context("cannot record the frame")?;
        drawn?;
        let status = self.context.insert_recording(&graphite::InsertRecordingInfo::new(&mut recording));
        ensure!(self.context.submit(None), "the GPU rejected the frame ({status:?})");
        self.context.check_async_work_completion();
        Ok(())
    }

    /// Converts a drawn texture to NV12 in `target`. Skia commits to the same
    /// queue, which runs in order, so this sees the finished picture.
    pub fn convert(&self, texture: &Texture, target: &Buffer) -> Result<Fence> {
        let commands = self.queue.commandBuffer().context("no command buffer")?;
        let encoder = commands.computeCommandEncoder().context("no compute encoder")?;
        encoder.setComputePipelineState(&self.converter);
        unsafe {
            encoder.setTexture_atIndex(Some(texture), 0);
            encoder.setBuffer_offset_atIndex(Some(target), 0, 0);
        }
        let blocks = MTLSize { width: texture.width() / 2, height: texture.height() / 2, depth: 1 };
        let side = self.converter.threadExecutionWidth();
        encoder.dispatchThreads_threadsPerThreadgroup(blocks, MTLSize { width: side, height: 8, depth: 1 });
        encoder.endEncoding();
        commands.commit();
        Ok(commands)
    }

    /// Shows a drawn window texture on the screen.
    pub fn present(&self, drawable: &ProtocolObject<dyn MTLDrawable>) -> Result<()> {
        let commands = self.queue.commandBuffer().context("no command buffer")?;
        commands.presentDrawable(drawable);
        commands.commit();
        Ok(())
    }

    /// Frees the memory of uploaded pictures; those still needed return.
    pub fn forget_pictures(&self) {
        if let Ok(mut uploaded) = self.uploads.0.lock() {
            *uploaded = Uploaded::default();
        }
    }

    /// Completes once everything submitted so far has been drawn.
    pub fn fence(&self) -> Result<Fence> {
        let commands = self.queue.commandBuffer().context("no command buffer")?;
        commands.commit();
        Ok(commands)
    }

    /// Memory that the GPU writes and the CPU reads without a copy.
    pub fn buffer(&self, bytes: usize) -> Result<Buffer> {
        self.device
            .newBufferWithLength_options(bytes, MTLResourceOptions::StorageModeShared)
            .context("no buffer")
    }

    /// A texture that the CPU can read back, for stills.
    pub fn texture(&self, w: i32, h: i32) -> Result<Texture> {
        let descriptor = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                MTLPixelFormat::BGRA8Unorm,
                w as usize,
                h as usize,
                false,
            )
        };
        descriptor.setUsage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);
        descriptor.setStorageMode(MTLStorageMode::Shared);
        self.device.newTextureWithDescriptor(&descriptor).context("no texture")
    }
}

pub fn wait(fence: &Fence) -> Result<()> {
    fence.waitUntilCompleted();
    if fence.status() == MTLCommandBufferStatus::Error {
        bail!("the GPU failed to draw a frame");
    }
    Ok(())
}

pub fn size(texture: &Texture) -> (i32, i32) {
    (texture.width() as i32, texture.height() as i32)
}

/// Tightly packed BGRA pixels of a texture from [`Gpu::texture`].
pub fn read(texture: &Texture) -> Vec<u8> {
    let (w, h) = (texture.width(), texture.height());
    let mut pixels = vec![0u8; w * h * 4];
    let region =
        MTLRegion { origin: MTLOrigin { x: 0, y: 0, z: 0 }, size: MTLSize { width: w, height: h, depth: 1 } };
    let target = std::ptr::NonNull::new(pixels.as_mut_ptr().cast()).expect("allocated");
    unsafe { texture.getBytes_bytesPerRow_fromRegion_mipmapLevel(target, w * 4, region, 0) };
    pixels
}
