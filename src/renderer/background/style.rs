use glam::{Mat4, Vec3};

/// Different visual styles for the stereogram background pattern
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundStyle {
    /// Original animated rainbow noise pattern
    RainbowNoise,
    /// Calm, relaxing depth-based visual (underwater caustics, soft fog)
    CalmDepth,
    /// Static image loaded from file
    StaticImage,
    /// Functional 3D viewport rendered underneath the stereogram
    Viewport3D,
}

impl BackgroundStyle {
    /// Get the next style in the cycle
    pub fn next(&self) -> Self {
        match self {
            Self::RainbowNoise => Self::CalmDepth,
            Self::CalmDepth => Self::StaticImage,
            Self::StaticImage => Self::Viewport3D,
            Self::Viewport3D => Self::RainbowNoise,
        }
    }

    /// Get the previous style in the cycle
    pub fn prev(&self) -> Self {
        match self {
            Self::RainbowNoise => Self::Viewport3D,
            Self::CalmDepth => Self::RainbowNoise,
            Self::StaticImage => Self::CalmDepth,
            Self::Viewport3D => Self::StaticImage,
        }
    }

    /// Get a display name for the style
    pub fn name(&self) -> &'static str {
        match self {
            Self::RainbowNoise => "Rainbow Noise",
            Self::CalmDepth => "Calm Depth",
            Self::StaticImage => "Static Image",
            Self::Viewport3D => "3D Viewport",
        }
    }

    /// Get all available styles
    pub fn all() -> &'static [BackgroundStyle] {
        &[
            Self::RainbowNoise,
            Self::CalmDepth,
            Self::StaticImage,
            Self::Viewport3D,
        ]
    }
}

impl Default for BackgroundStyle {
    fn default() -> Self {
        Self::CalmDepth
    }
}

/// Common trait for background rendering passes
pub trait BackgroundPass {
    /// Resize internal buffers
    fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32);

    /// Update uniform parameters
    fn update_params(&self, queue: &wgpu::Queue);

    /// Render the background
    fn render(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        depth_view: &wgpu::TextureView,
        target: &wgpu::TextureView,
        time: f32,
    );
}

/// Extended trait for passes that need camera information
pub trait BackgroundPass3D: BackgroundPass {
    fn render_3d(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        depth_view: &wgpu::TextureView,
        target: &wgpu::TextureView,
        time: f32,
        view_proj: Mat4,
        camera_pos: Vec3,
    );
}
