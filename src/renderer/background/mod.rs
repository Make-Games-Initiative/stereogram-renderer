pub mod style;
pub mod rainbow_noise;
pub mod calm_depth;
pub mod static_image;
pub mod viewport_3d;

pub use style::{BackgroundStyle, BackgroundPass, BackgroundPass3D};
pub use rainbow_noise::RainbowNoisePass;
pub use calm_depth::CalmDepthPass;
pub use static_image::StaticImagePass;
pub use viewport_3d::Viewport3DPass;

use glam::{Mat4, Vec3};

/// Unified background renderer that can switch between different visual styles
pub struct BackgroundRenderer {
    pub rainbow_noise: RainbowNoisePass,
    pub calm_depth: CalmDepthPass,
    pub static_image: StaticImagePass,
    pub viewport_3d: Viewport3DPass,

    pub current_style: BackgroundStyle,

    width: u32,
    height: u32,
}

impl BackgroundRenderer {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            rainbow_noise: RainbowNoisePass::new(device, format, width, height),
            calm_depth: CalmDepthPass::new(device, format, width, height),
            static_image: StaticImagePass::new(device, format, width, height),
            viewport_3d: Viewport3DPass::new(device, format, width, height),
            current_style: BackgroundStyle::CalmDepth, // Default to calm
            width,
            height,
        }
    }

    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        self.rainbow_noise.resize(device, width, height);
        self.calm_depth.resize(device, width, height);
        self.static_image.resize(device, width, height);
        self.viewport_3d.resize(device, width, height);
    }

    pub fn update_params(&self, queue: &wgpu::Queue) {
        self.rainbow_noise.update_params(queue);
        self.calm_depth.update_params(queue);
        self.static_image.update_params(queue);
        self.viewport_3d.update_params(queue);
    }

    /// Render the current background style
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        depth_view: &wgpu::TextureView,
        target: &wgpu::TextureView,
        time: f32,
        view_proj: Mat4,
        camera_pos: Vec3,
    ) {
        match self.current_style {
            BackgroundStyle::RainbowNoise => {
                self.rainbow_noise.render(device, encoder, depth_view, target, time);
            }
            BackgroundStyle::CalmDepth => {
                self.calm_depth.render(device, encoder, depth_view, target, time);
            }
            BackgroundStyle::StaticImage => {
                self.static_image.render(device, encoder, depth_view, target, time);
            }
            BackgroundStyle::Viewport3D => {
                self.viewport_3d.render(device, encoder, depth_view, target, time, view_proj, camera_pos);
            }
        }
    }

    pub fn cycle_style(&mut self) {
        self.current_style = self.current_style.next();
        log::info!("Background style: {:?}", self.current_style);
    }

    pub fn set_style(&mut self, style: BackgroundStyle) {
        self.current_style = style;
        log::info!("Background style: {:?}", self.current_style);
    }

    /// Load a static image for the StaticImage style
    pub fn load_static_image(&mut self, queue: &wgpu::Queue, data: &[u8], width: u32, height: u32) {
        self.static_image.upload_image(queue, data, width, height);
    }

    /// Get pattern width for stereogram (from current style)
    pub fn pattern_width(&self) -> f32 {
        match self.current_style {
            BackgroundStyle::RainbowNoise => self.rainbow_noise.params.pattern_width,
            BackgroundStyle::CalmDepth => self.calm_depth.params.pattern_width,
            BackgroundStyle::StaticImage => self.static_image.params.pattern_width,
            BackgroundStyle::Viewport3D => self.viewport_3d.params.pattern_width,
        }
    }

    /// Set pattern width for stereogram
    pub fn set_pattern_width(&mut self, width: f32) {
        self.rainbow_noise.params.pattern_width = width;
        self.calm_depth.params.pattern_width = width;
        self.static_image.params.pattern_width = width;
        self.viewport_3d.params.pattern_width = width;
    }
}
