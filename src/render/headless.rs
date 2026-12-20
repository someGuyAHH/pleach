//! Rendering without a window, for tests and screenshots.

use glow::HasContext;
use glutin::{
    api::egl::{context::PossiblyCurrentContext, device::Device, display::Display},
    config::ConfigTemplateBuilder,
    context::{ContextApi, ContextAttributesBuilder, GlProfile, Version},
    prelude::*,
};

use crate::{render::GlRenderer, ui::Ui};

/// An OpenGL context without a window. Needs a driver that supports EGL devices.
pub struct Headless {
    renderer: GlRenderer,
    _context: PossiblyCurrentContext,
}

impl Headless {
    pub fn new() -> crate::Result<Self> {
        let mut last: crate::Error = "no EGL device found".into();
        for device in Device::query_devices()? {
            match Self::on(&device) {
                Ok(h) => return Ok(h),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    fn on(device: &Device) -> crate::Result<Self> {
        unsafe {
            let display = Display::with_device(device, None)?;
            let template =
                ConfigTemplateBuilder::new().with_surface_type(glutin::config::ConfigSurfaceTypes::empty()).build();
            let config = display.find_configs(template)?.next().ok_or("no usable EGL config")?;
            let attributes = ContextAttributesBuilder::new()
                .with_profile(GlProfile::Core)
                .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
                .build(None);
            let context = display.create_context(&config, &attributes)?.make_current_surfaceless()?;
            let renderer = GlRenderer::from_loader(move |s| display.get_proc_address(s).cast())?;
            Ok(Headless { renderer, _context: context })
        }
    }

    /// Name of the graphics driver in use.
    pub fn driver(&self) -> String {
        unsafe { self.renderer.gl().get_parameter_string(glow::RENDERER) }
    }

    /// Draws one frame and reads it back.
    pub fn capture(&mut self, ui: &mut Ui) -> crate::Result<image::RgbaImage> {
        let scale = ui.scale();
        let (w, h) = ((ui.size().x * scale).round() as u32, (ui.size().y * scale).round() as u32);
        let list = ui.paint();
        let gl = self.renderer.gl();
        unsafe {
            let (frame, target) = (gl.create_framebuffer()?, gl.create_renderbuffer()?);
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(target));
            gl.renderbuffer_storage(glow::RENDERBUFFER, glow::RGBA8, w as i32, h as i32);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
            gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::RENDERBUFFER, Some(target));
            if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                return Err("the offscreen framebuffer is incomplete".into());
            }
            self.renderer.render(&list, &mut ui.text, (w, h), scale);
            let mut data = vec![0; w as usize * h as usize * 4];
            let gl = self.renderer.gl();
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            gl.read_pixels(
                0,
                0,
                w as i32,
                h as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut data)),
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.delete_framebuffer(frame);
            gl.delete_renderbuffer(target);
            self.renderer.presented();
            ui.views_failed(self.renderer.take_failures());
            ui.shaders_failed(self.renderer.take_shader_failures());
            let mut img = image::RgbaImage::from_raw(w, h, data).ok_or("wrong image size")?;
            image::imageops::flip_vertical_in_place(&mut img);
            Ok(img)
        }
    }
}
