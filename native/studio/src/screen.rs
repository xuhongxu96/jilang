//! The window and its Metal layer.

use anyhow::{Context, Result};
use jilang_gpu::Gpu;
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::NSView;
use objc2_core_foundation::CGSize;
use objc2_metal::{MTLDrawable, MTLPixelFormat};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};
use skia_safe::Canvas;
use winit::{
    dpi::LogicalSize,
    event_loop::ActiveEventLoop,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

pub struct Screen {
    pub window: Window,
    pub gpu: Gpu,
    layer: Retained<CAMetalLayer>,
    quality: f32,
}

impl Screen {
    pub fn new(events: &ActiveEventLoop) -> Result<Self> {
        let attributes = Window::default_attributes()
            .with_title("jilang")
            .with_inner_size(LogicalSize::new(1280, 860))
            .with_min_inner_size(LogicalSize::new(760, 480));
        let window = events.create_window(attributes)?;
        let gpu = Gpu::new()?;
        let layer = CAMetalLayer::new();
        layer.setDevice(Some(&gpu.device));
        layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
        // Skia reads the target back for blend modes.
        layer.setFramebufferOnly(false);
        let RawWindowHandle::AppKit(handle) = window.window_handle()?.as_raw() else {
            anyhow::bail!("unsupported window system");
        };
        let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        view.setWantsLayer(true);
        view.setLayer(Some(&layer.clone().into_super()));
        let screen = Self { window, gpu, layer, quality: 1.0 };
        screen.resize();
        Ok(screen)
    }

    /// Follows the size of the window.
    pub fn resize(&self) {
        let size = self.window.inner_size();
        let side = |n: u32| (n as f64 * self.quality as f64).round().max(1.0);
        self.layer.setDrawableSize(CGSize::new(side(size.width), side(size.height)));
    }

    /// Sets the part of the display's resolution that is drawn. The display
    /// enlarges the picture, which costs nothing.
    pub fn set_quality(&mut self, quality: f32) {
        if self.quality != quality {
            self.quality = quality;
            self.resize();
        }
    }

    /// Pixels drawn per point.
    pub fn scale(&self) -> f32 {
        self.window.scale_factor() as f32 * self.quality
    }

    /// Runs `draw` on the next picture of the window; waits for the display
    /// when it is ahead.
    pub fn draw(&mut self, draw: impl FnOnce(&Canvas) -> Result<()>) -> Result<()> {
        let drawable = self.layer.nextDrawable().context("the window has nothing to draw on")?;
        let size = self.layer.drawableSize();
        self.gpu.draw(&drawable.texture(), (size.width as i32, size.height as i32), draw)?;
        let drawable: &ProtocolObject<dyn MTLDrawable> = drawable.as_ref();
        self.gpu.present(drawable)
    }
}
