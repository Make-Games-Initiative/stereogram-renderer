use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use super::BackgroundPass;

pub const PATTERN_NAMES: &[&str] = &[
    "White Noise",
    "Bayer Dithering",
    "Halftone Dots",
    "Crosshatch Lines",
    "Checker Grid",
    "Voronoi Cells",
    "Blue Noise",
    "Stippling",
    "Moiré Interference",
    "Sine Gratings",
];

pub const NUM_PATTERNS: u32 = 10;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct CalmDepthParams {
    pub eye_separation: f32,
    pub pattern_width: f32,
    pub depth_scale: f32,
    pub screen_width: f32,
    pub screen_height: f32,
    pub time: f32,
    pub pattern_type: f32,
    pub noise_strength: f32,
}

impl Default for CalmDepthParams {
    fn default() -> Self {
        Self {
            eye_separation: 240.0,
            pattern_width: 120.0,
            depth_scale: 0.8,
            screen_width: 1920.0,
            screen_height: 1080.0,
            time: 0.0,
            pattern_type: 0.0,
            noise_strength: 0.35,
        }
    }
}

pub struct CalmDepthPass {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    params_buffer: wgpu::Buffer,
    sampler: wgpu::Sampler,
    pub params: CalmDepthParams,
}

impl CalmDepthPass {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, width: u32, height: u32) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Calm Depth Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../shaders/calm_depth.wgsl").into()),
        });

        let mut params = CalmDepthParams::default();
        params.screen_width = width as f32;
        params.screen_height = height as f32;

        let params_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Calm Depth Params Buffer"),
            contents: bytemuck::cast_slice(&[params]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Calm Depth Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Calm Depth Bind Group Layout"),
            entries: &[
                // Depth texture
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
                // Depth sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // Params uniform
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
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
            label: Some("Calm Depth Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Calm Depth Pipeline"),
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
                    format,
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

        Self {
            pipeline,
            bind_group_layout,
            params_buffer,
            sampler,
            params,
        }
    }

    pub fn next_pattern(&mut self) {
        let current = self.params.pattern_type as u32;
        self.params.pattern_type = ((current + 1) % NUM_PATTERNS) as f32;
        log::info!("Pattern: {} ({})", PATTERN_NAMES[self.params.pattern_type as usize], self.params.pattern_type as u32);
    }

    pub fn prev_pattern(&mut self) {
        let current = self.params.pattern_type as u32;
        self.params.pattern_type = ((current + NUM_PATTERNS - 1) % NUM_PATTERNS) as f32;
        log::info!("Pattern: {} ({})", PATTERN_NAMES[self.params.pattern_type as usize], self.params.pattern_type as u32);
    }

    pub fn pattern_name(&self) -> &'static str {
        PATTERN_NAMES[self.params.pattern_type as usize]
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        depth_view: &wgpu::TextureView,
        target: &wgpu::TextureView,
        time: f32,
    ) {
        self.params.time = time;

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Calm Depth Bind Group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.params_buffer.as_entire_binding(),
                },
            ],
        });

        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Calm Depth Render Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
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

impl BackgroundPass for CalmDepthPass {
    fn resize(&mut self, _device: &wgpu::Device, width: u32, height: u32) {
        self.params.screen_width = width as f32;
        self.params.screen_height = height as f32;
    }

    fn update_params(&self, queue: &wgpu::Queue) {
        queue.write_buffer(&self.params_buffer, 0, bytemuck::cast_slice(&[self.params]));
    }

    fn render(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        depth_view: &wgpu::TextureView,
        target: &wgpu::TextureView,
        time: f32,
    ) {
        self.render(device, encoder, depth_view, target, time);
    }
}
