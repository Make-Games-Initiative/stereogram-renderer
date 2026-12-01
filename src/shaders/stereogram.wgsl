// Stereogram (SIRDS) shader
// Generates autostereogram from depth texture using horizontal pixel displacement

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

struct StereogramParams {
    eye_separation: f32,
    pattern_width: f32,
    depth_scale: f32,
    screen_width: f32,
    screen_height: f32,
    time: f32,
    _padding: vec2<f32>,
};

@group(0) @binding(0) var depth_texture: texture_2d<f32>;
@group(0) @binding(1) var depth_sampler: sampler;
@group(0) @binding(2) var pattern_texture: texture_2d<f32>;
@group(0) @binding(3) var pattern_sampler: sampler;
@group(0) @binding(4) var<uniform> params: StereogramParams;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);
    return out;
}

// Hash without Sine (hash12), Copyright (c) 2014 David Hoskins, MIT License.
// https://www.shadertoy.com/view/4djSRW
fn hash(p: vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    let p3_shifted = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3_shifted.x + p3_shifted.y) * p3_shifted.z);
}

// Generate pattern color at given position
fn get_pattern(pixel_x: f32, pixel_y: f32) -> vec3<f32> {
    let noise_scale = 4.0;
    let px = floor(pixel_x / noise_scale);
    let py = floor(pixel_y / noise_scale);
    // Use time as seed for true random noise each frame (60fps)
    let t = floor(params.time * 60.0);

    let r = hash(vec2<f32>(px + py * 317.0, t));
    let g = hash(vec2<f32>(px + py * 317.0 + 100.0, t + 50.0));
    let b = hash(vec2<f32>(px + py * 317.0 + 200.0, t + 100.0));

    return vec3<f32>(r, g, b);
}

// Sample depth using textureSampleLevel (works in non-uniform control flow)
fn sample_depth(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(depth_texture, depth_sampler, uv, 0.0).r;
}

// SIRDS algorithm - trace back to find source pattern pixel
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let pixel_x = in.uv.x * params.screen_width;
    let pixel_y = in.uv.y * params.screen_height;

    // Depth parameters
    let max_separation = params.pattern_width;
    let min_separation = params.pattern_width * 0.65;

    // For pixels in the first pattern column, use base pattern
    if pixel_x < params.pattern_width {
        let color = get_pattern(pixel_x, pixel_y);
        return vec4<f32>(color, 1.0);
    }

    // Trace back to find source pattern pixel
    // We need enough iterations to cover the screen width
    var trace_x = pixel_x;
    let max_iter = i32(ceil(params.screen_width / min_separation)) + 2;

    for (var i = 0; i < 50; i = i + 1) {
        if trace_x < params.pattern_width || i >= max_iter {
            break;
        }

        // Sample depth at current trace position
        let trace_uv = vec2<f32>(trace_x / params.screen_width, in.uv.y);
        let trace_depth = sample_depth(trace_uv);

        // Calculate separation based on depth
        let separation = mix(max_separation, min_separation, trace_depth * params.depth_scale);

        // Step back by the separation amount
        trace_x = trace_x - separation;
    }

    // Wrap into valid pattern range using modulo
    var pattern_x = trace_x;
    if pattern_x < 0.0 {
        // Handle negative values with proper modulo
        pattern_x = params.pattern_width - ((-pattern_x) % params.pattern_width);
        if pattern_x >= params.pattern_width {
            pattern_x = 0.0;
        }
    } else if pattern_x >= params.pattern_width {
        pattern_x = pattern_x % params.pattern_width;
    }

    let color = get_pattern(pattern_x, pixel_y);
    return vec4<f32>(color, 1.0);
}
