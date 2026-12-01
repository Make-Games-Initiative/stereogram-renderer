use std::path::Path;
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct HorrorParams {
    pub screen_width: f32,
    pub screen_height: f32,
    pub pattern_width: f32,
    pub depth_scale: f32,
    pub emergence: f32,
    pub face_x: f32,
    pub face_y: f32,
    pub face_scale: f32,
    pub time: f32,
    pub light_x: f32,
    pub light_y: f32,
    pub shade_strength: f32,
}

pub struct FaceFrames {
    pub depth: Vec<image::RgbaImage>,
    pub silhouette: Vec<image::RgbaImage>,
    pub frame_count: usize,
}

impl FaceFrames {
    pub fn load_from_directory(base_path: &Path) -> Result<Self, String> {
        let silhouette_dir = base_path.join("face_silhouette");
        let depth_dir = base_path.join("depth");

        // Count frames from silhouette dir
        let mut frame_count = 0;
        loop {
            let mask_path = silhouette_dir.join(format!("mask_{:05}.png", frame_count));
            if !mask_path.exists() {
                break;
            }
            frame_count += 1;
        }

        if frame_count == 0 {
            return Err("No silhouette frames found".to_string());
        }

        log::info!("Found {} frames", frame_count);

        let mut silhouette = Vec::new();
        let mut depth = Vec::new();

        // Load silhouette masks
        for i in 0..frame_count {
            let mask_path = silhouette_dir.join(format!("mask_{:05}.png", i));
            let img = image::open(&mask_path)
                .map_err(|e| format!("Failed to load {:?}: {}", mask_path, e))?
                .to_rgba8();
            silhouette.push(img);
        }

        // Load depth frames
        for i in 0..frame_count {
            let depth_path = depth_dir.join(format!("depth_{:05}.png", i));
            let img = if depth_path.exists() {
                image::open(&depth_path)
                    .map_err(|e| format!("Failed to load {:?}: {}", depth_path, e))?
                    .to_rgba8()
            } else {
                // Generate depth from silhouette as fallback
                generate_depth_from_silhouette(&silhouette[i])
            };
            depth.push(img);
        }

        log::info!("Face assets loaded: {} frames", frame_count);

        Ok(Self {
            depth,
            silhouette,
            frame_count,
        })
    }
}

fn generate_depth_from_silhouette(silhouette: &image::RgbaImage) -> image::RgbaImage {
    let (w, h) = (silhouette.width(), silhouette.height());
    let mut depth = image::RgbaImage::new(w, h);

    let mut cx = 0.0f32;
    let mut cy = 0.0f32;
    let mut total = 0.0f32;

    for y in 0..h {
        for x in 0..w {
            let mask_val = silhouette.get_pixel(x, y)[0] as f32 / 255.0;
            if mask_val > 0.1 {
                cx += x as f32 * mask_val;
                cy += y as f32 * mask_val;
                total += mask_val;
            }
        }
    }

    if total > 0.0 {
        cx /= total;
        cy /= total;
    } else {
        cx = w as f32 / 2.0;
        cy = h as f32 / 2.0;
    }

    let max_dist = ((w * w + h * h) as f32).sqrt() / 2.0;

    for y in 0..h {
        for x in 0..w {
            let mask_val = silhouette.get_pixel(x, y)[0] as f32 / 255.0;
            if mask_val > 0.1 {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                let depth_val = ((1.0 - dist / max_dist) * mask_val * 255.0) as u8;
                depth.put_pixel(x, y, image::Rgba([depth_val, depth_val, depth_val, 255]));
            }
        }
    }

    depth
}

pub struct HorrorFacePass {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    params_buffer: wgpu::Buffer,
    sampler: wgpu::Sampler,

    // Face textures
    face_depth_texture: wgpu::Texture,
    face_silhouette_texture: wgpu::Texture,
    face_depth_view: wgpu::TextureView,
    face_silhouette_view: wgpu::TextureView,

    // Animation state
    pub frames: Option<FaceFrames>,
    pub current_frame: usize,
    pub params: HorrorParams,
    face_texture_size: (u32, u32),
}

impl HorrorFacePass {
    pub fn new(
        device: &wgpu::Device,
        output_format: wgpu::TextureFormat,
        screen_width: u32,
        screen_height: u32,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Horror Face Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/horror_face.wgsl").into()),
        });

        let face_texture_size = (256, 256);

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Horror Face Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let params = HorrorParams {
            screen_width: screen_width as f32,
            screen_height: screen_height as f32,
            pattern_width: 120.0,
            depth_scale: 1.0,
            emergence: 0.0,
            face_x: 0.5,
            face_y: 0.5,
            face_scale: 0.8,
            time: 0.0,
            light_x: -0.7,
            light_y: -0.7,
            shade_strength: 1.0,
        };

        let params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Horror Params Buffer"),
            size: std::mem::size_of::<HorrorParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // New bind group layout matching shader:
        // 0: stereogram_texture, 1: face_depth, 2: face_silhouette, 3: sampler, 4: params
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Horror Face Bind Group Layout"),
            entries: &[
                // 0: stereogram texture (pre-rendered)
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // 1: face depth
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // 2: face silhouette
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // 3: sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // 4: params uniform
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Horror Face Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Horror Face Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: output_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let (face_depth_texture, face_depth_view) = create_placeholder_texture(device, face_texture_size, "Face Depth");
        let (face_silhouette_texture, face_silhouette_view) = create_placeholder_texture(device, face_texture_size, "Face Silhouette");

        Self {
            pipeline,
            bind_group_layout,
            params_buffer,
            sampler,
            face_depth_texture,
            face_silhouette_texture,
            face_depth_view,
            face_silhouette_view,
            frames: None,
            current_frame: 0,
            params,
            face_texture_size,
        }
    }

    pub fn load_frames(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, base_path: &Path) -> Result<(), String> {
        let frames = FaceFrames::load_from_directory(base_path)?;

        let (w, h) = (frames.silhouette[0].width(), frames.silhouette[0].height());
        self.face_texture_size = (w, h);

        let (face_depth_texture, face_depth_view) = create_placeholder_texture(device, (w, h), "Face Depth");
        let (face_silhouette_texture, face_silhouette_view) = create_placeholder_texture(device, (w, h), "Face Silhouette");

        self.face_depth_texture = face_depth_texture;
        self.face_silhouette_texture = face_silhouette_texture;
        self.face_depth_view = face_depth_view;
        self.face_silhouette_view = face_silhouette_view;

        self.frames = Some(frames);
        self.current_frame = 0;

        self.upload_frame(queue, 0);

        log::info!("Face frames loaded: {}x{}", w, h);
        Ok(())
    }

    pub fn upload_frame(&self, queue: &wgpu::Queue, frame_idx: usize) {
        let Some(frames) = &self.frames else { return };
        let idx = frame_idx % frames.frame_count;
        let (w, h) = self.face_texture_size;

        upload_rgba_to_texture(queue, &self.face_depth_texture, &frames.depth[idx], w, h);
        upload_rgba_to_texture(queue, &self.face_silhouette_texture, &frames.silhouette[idx], w, h);
    }

    pub fn advance_frame(&mut self, queue: &wgpu::Queue) {
        if let Some(frames) = &self.frames {
            self.current_frame = (self.current_frame + 1) % frames.frame_count;
            self.upload_frame(queue, self.current_frame);
        }
    }

    pub fn update_params(&self, queue: &wgpu::Queue) {
        queue.write_buffer(&self.params_buffer, 0, bytemuck::bytes_of(&self.params));
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.params.screen_width = width as f32;
        self.params.screen_height = height as f32;
    }

    pub fn render(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        stereogram_view: &wgpu::TextureView,  // Pre-rendered stereogram
        output_view: &wgpu::TextureView,
    ) {
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Horror Face Bind Group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(stereogram_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.face_depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&self.face_silhouette_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.params_buffer.as_entire_binding(),
                },
            ],
        });

        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Horror Face Render Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &bind_group, &[]);
        render_pass.draw(0..3, 0..1);
    }
}

fn create_placeholder_texture(
    device: &wgpu::Device,
    size: (u32, u32),
    label: &str,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn upload_rgba_to_texture(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    image: &image::RgbaImage,
    width: u32,
    height: u32,
) {
    queue.write_texture(
        wgpu::ImageCopyTexture {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        image.as_raw(),
        wgpu::ImageDataLayout {
            offset: 0,
            bytes_per_row: Some(4 * width),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}
