// Static Image Background Shader
// Uses a loaded image as the stereogram pattern source

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

struct BackgroundParams {
    eye_separation: f32,
    pattern_width: f32,
    depth_scale: f32,
    screen_width: f32,
    screen_height: f32,
    time: f32,
    image_width: f32,
    image_height: f32,
};

@group(0) @binding(0) var depth_texture: texture_2d<f32>;
@group(0) @binding(1) var depth_sampler: sampler;
@group(0) @binding(2) var image_texture: texture_2d<f32>;
@group(0) @binding(3) var image_sampler: sampler;
@group(0) @binding(4) var<uniform> params: BackgroundParams;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);
    return out;
}

// Sample depth with safety
fn sample_depth(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(depth_texture, depth_sampler, uv, 0.0).r;
}

// SIRDS algorithm - trace back to find source pattern pixel
fn trace_sirds(pixel_x: f32, pixel_y: f32, uv_y: f32) -> f32 {
    let max_separation = params.pattern_width;
    let min_separation = params.pattern_width * 0.65;

    if pixel_x < params.pattern_width {
        return pixel_x;
    }

    var trace_x = pixel_x;
    let max_iter = i32(ceil(params.screen_width / min_separation)) + 2;

    for (var i = 0; i < 50; i = i + 1) {
        if trace_x < params.pattern_width || i >= max_iter {
            break;
        }

        let trace_uv = vec2<f32>(trace_x / params.screen_width, uv_y);
        let trace_depth = sample_depth(trace_uv);
        let separation = mix(max_separation, min_separation, trace_depth * params.depth_scale);
        trace_x = trace_x - separation;
    }

    var pattern_x = trace_x;
    if pattern_x < 0.0 {
        pattern_x = params.pattern_width - ((-pattern_x) % params.pattern_width);
        if pattern_x >= params.pattern_width {
            pattern_x = 0.0;
        }
    } else if pattern_x >= params.pattern_width {
        pattern_x = pattern_x % params.pattern_width;
    }

    return pattern_x;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let pixel_x = in.uv.x * params.screen_width;
    let pixel_y = in.uv.y * params.screen_height;

    // Get the pattern position via SIRDS algorithm
    let pattern_x = trace_sirds(pixel_x, pixel_y, in.uv.y);

    // Sample from the loaded image
    // Map pattern coordinates to image UV
    let image_u = pattern_x / params.pattern_width;
    let image_v = in.uv.y;

    // Tile the image if needed
    let image_uv = vec2<f32>(fract(image_u), fract(image_v));

    let color = textureSampleLevel(image_texture, image_sampler, image_uv, 0.0);

    return color;
}
