// Depth-only rendering shader
// Renders scene geometry to depth buffer for stereogram generation

struct CameraUniform {
    view_proj: mat4x4<f32>,
    position: vec3<f32>,
    _padding: f32,
};

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
};

@group(0) @binding(0) var<uniform> camera: CameraUniform;

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(in.position, 1.0);
    out.world_position = in.position;
    out.normal = in.normal;
    return out;
}

// Fragment shader outputs linear depth for stereogram
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Calculate distance from camera
    let distance = length(in.world_position - camera.position);

    // Normalize depth to 0-1 range
    // Near objects = 1.0, far objects = 0.0
    let near = 0.5;
    let far = 20.0;

    let linear_depth = clamp((far - distance) / (far - near), 0.0, 1.0);

    return vec4<f32>(linear_depth, linear_depth, linear_depth, 1.0);
}
