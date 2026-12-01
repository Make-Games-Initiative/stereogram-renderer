// Datamosh post-process shader
// Simulates I-frame loss and P-frame dragging for horror effect

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

struct DatamoshParams {
    // Corruption intensity (0.0 = clean, 1.0 = full corruption)
    corruption_intensity: f32,
    // Time for animation
    time: f32,
    // Screen dimensions
    screen_width: f32,
    screen_height: f32,
    // Block size for corruption
    block_size: f32,
    // Motion vector scale
    motion_scale: f32,
    // Padding
    _padding: vec2<f32>,
};

@group(0) @binding(0) var current_frame: texture_2d<f32>;
@group(0) @binding(1) var previous_frame: texture_2d<f32>;
@group(0) @binding(2) var frame_sampler: sampler;
@group(0) @binding(3) var<uniform> params: DatamoshParams;

// Fullscreen triangle vertex shader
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
fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn hash22(p: vec2<f32>) -> vec2<f32> {
    let n = vec2<f32>(
        dot(p, vec2<f32>(127.1, 311.7)),
        dot(p, vec2<f32>(269.5, 183.3))
    );
    return fract(sin(n) * 43758.5453);
}

// Sample functions using textureSampleLevel for non-uniform control flow compatibility
fn sample_current(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(current_frame, frame_sampler, uv, 0.0);
}

fn sample_previous(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(previous_frame, frame_sampler, uv, 0.0);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let current_color = sample_current(in.uv);

    // If no corruption, return clean frame
    if params.corruption_intensity < 0.01 {
        return current_color;
    }

    let pixel = vec2<f32>(in.uv.x * params.screen_width, in.uv.y * params.screen_height);

    // Divide screen into blocks
    let block = floor(pixel / params.block_size);
    let block_hash = hash21(block + floor(params.time * 2.0));

    // Determine if this block is corrupted
    let corruption_threshold = 1.0 - params.corruption_intensity;
    let is_corrupted = block_hash > corruption_threshold;

    if !is_corrupted {
        return current_color;
    }

    // Generate fake motion vector for this block
    let motion_seed = hash22(block + vec2<f32>(params.time * 0.5, 0.0));
    let motion_vector = (motion_seed - 0.5) * params.motion_scale * params.corruption_intensity;

    // Sample from previous frame with incorrect motion compensation
    let displaced_uv = in.uv + motion_vector / vec2<f32>(params.screen_width, params.screen_height) * params.block_size;
    let prev_color = sample_previous(clamp(displaced_uv, vec2<f32>(0.0), vec2<f32>(1.0)));

    // Color channel separation (chromatic aberration during corruption)
    let channel_offset = params.corruption_intensity * 0.01;
    let r_offset = vec2<f32>(channel_offset, 0.0);
    let b_offset = vec2<f32>(-channel_offset, 0.0);

    var corrupted_color: vec3<f32>;
    corrupted_color.r = sample_previous(clamp(displaced_uv + r_offset, vec2<f32>(0.0), vec2<f32>(1.0))).r;
    corrupted_color.g = prev_color.g;
    corrupted_color.b = sample_previous(clamp(displaced_uv + b_offset, vec2<f32>(0.0), vec2<f32>(1.0))).b;

    // Blend based on corruption intensity within the block
    let blend_factor = smoothstep(corruption_threshold, 1.0, block_hash);
    let final_color = mix(current_color.rgb, corrupted_color, blend_factor);

    // Add occasional full-block color smearing
    let smear_chance = hash21(block + vec2<f32>(params.time * 3.0, 100.0));
    if smear_chance > 0.95 && params.corruption_intensity > 0.5 {
        // Sample a random block's previous color
        let random_block = floor(hash22(block) * vec2<f32>(params.screen_width, params.screen_height) / params.block_size);
        let random_uv = random_block * params.block_size / vec2<f32>(params.screen_width, params.screen_height);
        let smear_color = sample_previous(random_uv).rgb;
        return vec4<f32>(smear_color, 1.0);
    }

    return vec4<f32>(final_color, 1.0);
}
