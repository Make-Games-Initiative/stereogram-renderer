pub mod depth_pass;
pub mod stereogram_pass;
pub mod datamosh_pass;
pub mod debug_pass;
pub mod horror_face_pass;
pub mod background;

use glam::{Mat4, Vec3};

pub use depth_pass::DepthPass;
pub use stereogram_pass::StereogramPass;
pub use datamosh_pass::DatamoshPass;
pub use debug_pass::DebugPass;
pub use horror_face_pass::HorrorFacePass;
pub use background::{BackgroundRenderer, BackgroundStyle};

/// Main renderer that orchestrates all passes
pub struct Renderer {
    pub depth_pass: DepthPass,
    pub stereogram_pass: StereogramPass,
    pub background: BackgroundRenderer,
    pub datamosh_pass: DatamoshPass,
    pub debug_pass: DebugPass,
    pub horror_face_pass: HorrorFacePass,

    // Intermediate textures
    pub depth_texture: wgpu::Texture,
    pub depth_texture_view: wgpu::TextureView,
    pub stereogram_texture: wgpu::Texture,
    pub stereogram_texture_view: wgpu::TextureView,

    // Horror face output (replaces stereogram when active)
    pub horror_face_texture: wgpu::Texture,
    pub horror_face_view: wgpu::TextureView,

    // Frame history for datamosh
    pub previous_frame_texture: wgpu::Texture,
    pub previous_frame_view: wgpu::TextureView,

    width: u32,
    height: u32,
    output_format: wgpu::TextureFormat,
}

impl Renderer {
    pub fn new(device: &wgpu::Device, config: &wgpu::SurfaceConfiguration) -> Self {
        let width = config.width;
        let height = config.height;

        // Create depth texture for scene rendering
        let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Depth Texture"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm, // Using RGBA to store linear depth
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let depth_texture_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create stereogram output texture
        let stereogram_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Stereogram Texture"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let stereogram_texture_view = stereogram_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create previous frame texture for datamosh
        let previous_frame_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Previous Frame Texture"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let previous_frame_view = previous_frame_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create horror face output texture
        let horror_face_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Horror Face Texture"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let horror_face_view = horror_face_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create passes
        let depth_pass = DepthPass::new(device);
        let stereogram_pass = StereogramPass::new(device, config.format, width, height);
        let background = BackgroundRenderer::new(device, config.format, width, height);
        let datamosh_pass = DatamoshPass::new(device, config.format, width, height);
        let debug_pass = DebugPass::new(device, config.format);
        let horror_face_pass = HorrorFacePass::new(device, config.format, width, height);

        Self {
            depth_pass,
            stereogram_pass,
            background,
            datamosh_pass,
            debug_pass,
            horror_face_pass,
            depth_texture,
            depth_texture_view,
            stereogram_texture,
            stereogram_texture_view,
            horror_face_texture,
            horror_face_view,
            previous_frame_texture,
            previous_frame_view,
            width,
            height,
            output_format: config.format,
        }
    }

    pub fn resize(&mut self, device: &wgpu::Device, config: &wgpu::SurfaceConfiguration) {
        self.width = config.width;
        self.height = config.height;

        // Recreate textures
        self.depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Depth Texture"),
            size: wgpu::Extent3d {
                width: config.width,
                height: config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        self.depth_texture_view = self.depth_texture.create_view(&wgpu::TextureViewDescriptor::default());

        self.stereogram_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Stereogram Texture"),
            size: wgpu::Extent3d {
                width: config.width,
                height: config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        self.stereogram_texture_view = self.stereogram_texture.create_view(&wgpu::TextureViewDescriptor::default());

        self.previous_frame_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Previous Frame Texture"),
            size: wgpu::Extent3d {
                width: config.width,
                height: config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.previous_frame_view = self.previous_frame_texture.create_view(&wgpu::TextureViewDescriptor::default());

        self.horror_face_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Horror Face Texture"),
            size: wgpu::Extent3d {
                width: config.width,
                height: config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        self.horror_face_view = self.horror_face_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Update passes
        self.stereogram_pass.resize(device, config.width, config.height);
        self.background.resize(device, config.width, config.height);
        self.datamosh_pass.resize(device, config.width, config.height);
        self.horror_face_pass.resize(config.width, config.height);
    }

    pub fn update_params_after_resize(&self, queue: &wgpu::Queue) {
        self.stereogram_pass.update_params(queue);
        self.background.update_params(queue);
        self.datamosh_pass.update_params(queue);
        self.horror_face_pass.update_params(queue);
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_view: &wgpu::TextureView,
        level_vertices: &wgpu::Buffer,
        level_indices: &wgpu::Buffer,
        num_indices: u32,
        view_proj: Mat4,
        camera_pos: Vec3,
        time: f32,
        debug_depth_view: bool,
        face_emergence: f32,
    ) {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Render Encoder"),
        });

        // Pass 1: Render scene to depth texture
        self.depth_pass.render(
            device,
            &mut encoder,
            &self.depth_texture_view,
            level_vertices,
            level_indices,
            num_indices,
            view_proj,
            camera_pos,
            self.width,
            self.height,
        );

        if debug_depth_view {
            // Debug mode: render depth directly to screen as grayscale
            self.debug_pass.render(
                device,
                &mut encoder,
                &self.depth_texture_view,
                surface_view,
            );
            queue.submit(std::iter::once(encoder.finish()));
            return;
        }

        if face_emergence > 0.0 && self.horror_face_pass.frames.is_some() {
            // Pass 2: Render background to intermediate texture
            self.background.render(
                device,
                &mut encoder,
                &self.depth_texture_view,
                &self.stereogram_texture_view,
                time,
                view_proj,
                camera_pos,
            );

            // Pass 3: Horror face warps the stereogram, output directly to surface
            self.horror_face_pass.params.emergence = face_emergence;
            self.horror_face_pass.params.time = time;
            self.horror_face_pass.update_params(queue);

            self.horror_face_pass.render(
                device,
                &mut encoder,
                &self.stereogram_texture_view,
                surface_view,
            );
        } else {
            // Pass 2: Render background directly to surface
            self.background.render(
                device,
                &mut encoder,
                &self.depth_texture_view,
                surface_view,
                time,
                view_proj,
                camera_pos,
            );
        }

        queue.submit(std::iter::once(encoder.finish()));
    }

    pub fn load_face_assets(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, path: &std::path::Path) -> Result<(), String> {
        self.horror_face_pass.load_frames(device, queue, path)
    }

    pub fn advance_face_frame(&mut self, queue: &wgpu::Queue) {
        self.horror_face_pass.advance_frame(queue);
    }
}
