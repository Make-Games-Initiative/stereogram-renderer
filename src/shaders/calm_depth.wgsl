// Calm Depth Background Shader
// Raymarched 3D scene used as the stereogram pattern
// The 3D visuals ARE the pattern that creates the depth illusion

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
    pattern_type: f32,  // 0-9 for different patterns
    noise_strength: f32,
};

@group(0) @binding(0) var depth_texture: texture_2d<f32>;
@group(0) @binding(1) var depth_sampler: sampler;
@group(0) @binding(2) var<uniform> params: BackgroundParams;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);
    return out;
}

// ============ Raymarching primitives ============

fn sd_sphere(p: vec3<f32>, r: f32) -> f32 {
    return length(p) - r;
}

// sd_box, sd_torus and op_smooth_union (polynomial smooth-min) after Inigo Quilez,
// https://iquilezles.org/articles/distfunctions/ (MIT).
fn sd_box(p: vec3<f32>, b: vec3<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}

fn sd_torus(p: vec3<f32>, t: vec2<f32>) -> f32 {
    let q = vec2<f32>(length(p.xz) - t.x, p.y);
    return length(q) - t.y;
}

fn op_smooth_union(d1: f32, d2: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (d2 - d1) / k, 0.0, 1.0);
    return mix(d2, d1, h) - k * h * (1.0 - h);
}

fn op_repeat(p: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    return (p % c) - c * 0.5;
}

// ============ Scene definition ============

fn map_scene(p: vec3<f32>, time: f32) -> f32 {
    // Domain repetition - tile the scene across the whole screen
    let cell_size = 2.5;
    let cell_id = floor(p / cell_size);
    var q = (p % cell_size) - cell_size * 0.5;
    // Handle negative modulo
    if q.x < -cell_size * 0.5 { q.x += cell_size; }
    if q.y < -cell_size * 0.5 { q.y += cell_size; }
    if q.z < -cell_size * 0.5 { q.z += cell_size; }

    // Use cell_id to create variation per cell
    let cell_hash = fract(sin(dot(cell_id.xy, vec2<f32>(12.9898, 78.233))) * 43758.5453);
    let phase = cell_hash * 6.28;

    // Floating spheres with per-cell phase offset
    let bob1 = sin(time * 0.5 + phase) * 0.3;
    let bob2 = sin(time * 0.7 + phase + 1.0) * 0.25;
    let bob3 = sin(time * 0.4 + phase + 2.0) * 0.35;

    let sphere1 = sd_sphere(q - vec3<f32>(0.0, bob1, 0.0), 0.35 + cell_hash * 0.1);
    let sphere2 = sd_sphere(q - vec3<f32>(0.5, bob2 + 0.2, 0.3), 0.2 + cell_hash * 0.05);
    let sphere3 = sd_sphere(q - vec3<f32>(-0.4, bob3 - 0.1, -0.2), 0.25);

    // Smooth blend them together - they morph into each other
    var d = op_smooth_union(sphere1, sphere2, 0.4);
    d = op_smooth_union(d, sphere3, 0.4);

    // Add a gentle torus ring per cell
    let torus_bob = sin(time * 0.3 + phase) * 0.15;
    let torus_pos = q - vec3<f32>(0.0, torus_bob, 0.0);
    let rot_angle = time * 0.2 + phase;
    let rotated = vec3<f32>(
        torus_pos.x * cos(rot_angle) - torus_pos.z * sin(rot_angle),
        torus_pos.y,
        torus_pos.x * sin(rot_angle) + torus_pos.z * cos(rot_angle)
    );
    let torus = sd_torus(rotated, vec2<f32>(0.5, 0.06));
    d = op_smooth_union(d, torus, 0.3);

    return d;
}

fn calc_normal(p: vec3<f32>, time: f32) -> vec3<f32> {
    let e = vec2<f32>(0.001, 0.0);
    return normalize(vec3<f32>(
        map_scene(p + e.xyy, time) - map_scene(p - e.xyy, time),
        map_scene(p + e.yxy, time) - map_scene(p - e.yxy, time),
        map_scene(p + e.yyx, time) - map_scene(p - e.yyx, time)
    ));
}

// ============ Raymarching ============

fn raymarch(ro: vec3<f32>, rd: vec3<f32>, time: f32) -> vec4<f32> {
    var t = 0.0;
    let max_dist = 10.0;
    let max_steps = 64;

    for (var i = 0; i < max_steps; i = i + 1) {
        let p = ro + rd * t;
        let d = map_scene(p, time);

        if d < 0.001 {
            // Hit - calculate shading
            let n = calc_normal(p, time);

            // Soft lighting from multiple directions
            let light1 = normalize(vec3<f32>(0.5, 0.8, 0.3));
            let light2 = normalize(vec3<f32>(-0.3, 0.5, -0.5));

            let diff1 = max(dot(n, light1), 0.0);
            let diff2 = max(dot(n, light2), 0.0) * 0.5;

            // Fresnel rim
            let fresnel = pow(1.0 - max(dot(n, -rd), 0.0), 3.0);

            // Ambient occlusion approximation
            let ao = 1.0 - f32(i) / f32(max_steps) * 0.5;

            // Color based on position and normal
            let base_color = vec3<f32>(0.3, 0.5, 0.6);
            let highlight = vec3<f32>(0.6, 0.75, 0.8);

            var color = base_color * (0.3 + diff1 * 0.5 + diff2 * 0.3);
            color += highlight * fresnel * 0.4;
            color *= ao;

            // Depth fog
            let fog = exp(-t * 0.15);
            let fog_color = vec3<f32>(0.1, 0.15, 0.2);
            color = mix(fog_color, color, fog);

            return vec4<f32>(color, t);
        }

        t += d;
        if t > max_dist {
            break;
        }
    }

    // Background gradient
    let bg_top = vec3<f32>(0.15, 0.2, 0.3);
    let bg_bot = vec3<f32>(0.05, 0.08, 0.12);
    let bg = mix(bg_bot, bg_top, rd.y * 0.5 + 0.5);
    return vec4<f32>(bg, max_dist);
}

// ============ Pattern utilities ============

// Hash without Sine (hash12), Copyright (c) 2014 David Hoskins, MIT License.
// https://www.shadertoy.com/view/4djSRW
fn hash(p: vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    let p3_shifted = p3 + dot(p3, p3.yzx + 33.33);
    return fract((p3_shifted.x + p3_shifted.y) * p3_shifted.z);
}

// 2D hash after Inigo Quilez (iquilezles.org), MIT.
fn hash2(p: vec2<f32>) -> vec2<f32> {
    let k = vec2<f32>(0.3183099, 0.3678794);
    var q = p * k + k.yx;
    q = fract(q * vec2<f32>(37.0, 17.0));
    return fract(q * dot(q, q.yx + 19.19));
}

// ============ Pattern types ============

// 0: White noise (original)
fn pattern_white_noise(px: f32, py: f32, t: f32) -> vec3<f32> {
    let scale = 4.0;
    let x = floor(px / scale);
    let y = floor(py / scale);
    let n1 = hash(vec2<f32>(x + y * 317.0, t));
    let n2 = hash(vec2<f32>(x + y * 317.0 + 100.0, t + 50.0));
    let n3 = hash(vec2<f32>(x + y * 317.0 + 200.0, t + 100.0));
    return vec3<f32>(n1, n2, n3);
}

// 1: Bayer dithering (ordered 4x4)
fn pattern_bayer(px: f32, py: f32, t: f32) -> vec3<f32> {
    let bayer4x4 = array<f32, 16>(
        0.0/16.0,  8.0/16.0,  2.0/16.0, 10.0/16.0,
        12.0/16.0, 4.0/16.0, 14.0/16.0,  6.0/16.0,
        3.0/16.0, 11.0/16.0,  1.0/16.0,  9.0/16.0,
        15.0/16.0, 7.0/16.0, 13.0/16.0,  5.0/16.0
    );
    let scale = 2.0;
    let ix = i32(floor(px / scale)) % 4;
    let iy = i32(floor(py / scale)) % 4;
    let idx = iy * 4 + ix;
    let v = bayer4x4[idx];
    // Add time-based color variation
    let phase = floor(t) * 0.1;
    return vec3<f32>(
        fract(v + phase),
        fract(v + phase + 0.33),
        fract(v + phase + 0.66)
    );
}

// 2: Halftone dots
fn pattern_halftone(px: f32, py: f32, t: f32) -> vec3<f32> {
    let scale = 8.0;
    let cell = vec2<f32>(floor(px / scale), floor(py / scale));
    let local = (vec2<f32>(px, py) % scale) / scale - 0.5;
    let dist = length(local);
    let threshold = hash(cell + floor(t) * 0.1) * 0.4 + 0.1;
    let dot_val = select(0.2, 0.9, dist < threshold);
    // Color variation per cell
    let h = hash(cell + 100.0);
    return vec3<f32>(dot_val * (0.7 + h * 0.3), dot_val * (0.8 + h * 0.2), dot_val);
}

// 3: Crosshatch lines
fn pattern_crosshatch(px: f32, py: f32, t: f32) -> vec3<f32> {
    let scale = 6.0;
    let phase = floor(t) * 0.5;
    let diag1 = (px + py + phase) % scale;
    let diag2 = (px - py + phase) % scale;
    let line1 = select(0.3, 0.8, diag1 < 1.5);
    let line2 = select(0.3, 0.8, diag2 < 1.5);
    let v = max(line1, line2);
    let h = hash(vec2<f32>(floor(px / scale), floor(py / scale)));
    return vec3<f32>(v * 0.9, v * (0.8 + h * 0.2), v * 0.85);
}

// 4: Grid/checker
fn pattern_checker(px: f32, py: f32, t: f32) -> vec3<f32> {
    let scale = 6.0;
    let cx = floor(px / scale);
    let cy = floor(py / scale);
    let checker = (i32(cx) + i32(cy)) % 2;
    let base = select(0.25, 0.75, checker == 0);
    // Add per-cell color variation
    let h = hash(vec2<f32>(cx, cy) + floor(t) * 0.1);
    return vec3<f32>(
        base + h * 0.2,
        base + fract(h * 2.0) * 0.15,
        base + fract(h * 3.0) * 0.25
    );
}

// 5: Voronoi cells
fn pattern_voronoi(px: f32, py: f32, t: f32) -> vec3<f32> {
    let scale = 20.0;
    let p = vec2<f32>(px, py) / scale;
    let n = floor(p);
    let f = fract(p);

    var min_dist = 1.0;
    var cell_id = vec2<f32>(0.0);

    for (var j = -1; j <= 1; j = j + 1) {
        for (var i = -1; i <= 1; i = i + 1) {
            let neighbor = vec2<f32>(f32(i), f32(j));
            let cell = n + neighbor;
            let point = hash2(cell + floor(t) * 0.05);
            let diff = neighbor + point - f;
            let dist = length(diff);
            if dist < min_dist {
                min_dist = dist;
                cell_id = cell;
            }
        }
    }

    let h = hash(cell_id);
    let edge = smoothstep(0.0, 0.1, min_dist);
    return vec3<f32>(
        edge * (0.5 + h * 0.5),
        edge * (0.6 + fract(h * 2.0) * 0.4),
        edge * (0.7 + fract(h * 3.0) * 0.3)
    );
}

// 6: Blue noise approximation (better distributed random)
fn pattern_blue_noise(px: f32, py: f32, t: f32) -> vec3<f32> {
    let scale = 3.0;
    let p = vec2<f32>(px, py) / scale;
    // Interleaved gradient noise (Jorge Jimenez, "Next Generation Post Processing
    // in Call of Duty: Advanced Warfare", SIGGRAPH 2014) - approximates blue noise
    let x = floor(p.x);
    let y = floor(p.y);
    let frame = floor(t);
    let n = fract(52.9829189 * fract(0.06711056 * (x + frame) + 0.00583715 * y));
    let n2 = fract(52.9829189 * fract(0.06711056 * x + 0.00583715 * (y + frame)));
    let n3 = fract(52.9829189 * fract(0.06711056 * (x + frame * 0.5) + 0.00583715 * (y + frame * 0.3)));
    return vec3<f32>(n, n2, n3);
}

// 7: Stippling (artistic dots)
fn pattern_stipple(px: f32, py: f32, t: f32) -> vec3<f32> {
    let scale = 5.0;
    let cell = vec2<f32>(floor(px / scale), floor(py / scale));
    let local = (vec2<f32>(px, py) % scale) / scale;

    // Multiple random dots per cell
    var v = 0.15;
    for (var i = 0; i < 3; i = i + 1) {
        let dot_pos = hash2(cell + f32(i) * 100.0 + floor(t) * 0.1);
        let dist = length(local - dot_pos);
        if dist < 0.15 {
            v = 0.85;
        }
    }

    let h = hash(cell);
    return vec3<f32>(v * (0.9 + h * 0.1), v, v * (0.95 + h * 0.05));
}

// 8: Interference/moiré
fn pattern_moire(px: f32, py: f32, t: f32) -> vec3<f32> {
    let phase = t * 0.5;
    let wave1 = sin(px * 0.3 + phase) * 0.5 + 0.5;
    let wave2 = sin(py * 0.35 - phase * 0.7) * 0.5 + 0.5;
    let wave3 = sin((px + py) * 0.2 + phase * 0.3) * 0.5 + 0.5;
    let wave4 = sin((px - py) * 0.25 - phase * 0.5) * 0.5 + 0.5;
    let combined = (wave1 * wave2 + wave3 * wave4) * 0.5;
    return vec3<f32>(combined, combined * 0.9, combined * 1.1);
}

// 9: Sine gratings
fn pattern_grating(px: f32, py: f32, t: f32) -> vec3<f32> {
    let freq = 0.4;
    let phase = t * 0.3;
    // Multiple angled gratings
    let g1 = sin(px * freq + phase) * 0.5 + 0.5;
    let g2 = sin((px * 0.866 + py * 0.5) * freq - phase) * 0.5 + 0.5;
    let g3 = sin((px * 0.5 + py * 0.866) * freq + phase * 0.5) * 0.5 + 0.5;
    return vec3<f32>(g1, g2, g3);
}

// ============ Pattern selector ============

fn get_pattern(pattern_x: f32, pixel_y: f32, time: f32) -> vec3<f32> {
    let t = floor(time * 60.0);
    let ptype = i32(params.pattern_type);

    switch ptype {
        case 0: { return pattern_white_noise(pattern_x, pixel_y, t); }
        case 1: { return pattern_bayer(pattern_x, pixel_y, t); }
        case 2: { return pattern_halftone(pattern_x, pixel_y, t); }
        case 3: { return pattern_crosshatch(pattern_x, pixel_y, t); }
        case 4: { return pattern_checker(pattern_x, pixel_y, t); }
        case 5: { return pattern_voronoi(pattern_x, pixel_y, t); }
        case 6: { return pattern_blue_noise(pattern_x, pixel_y, t); }
        case 7: { return pattern_stipple(pattern_x, pixel_y, t); }
        case 8: { return pattern_moire(pattern_x, pixel_y, t); }
        case 9: { return pattern_grating(pattern_x, pixel_y, t); }
        default: { return pattern_white_noise(pattern_x, pixel_y, t); }
    }
}

// Get the 3D scene color at actual screen position
fn get_scene(screen_x: f32, screen_y: f32, time: f32) -> vec3<f32> {
    let screen_uv = vec2<f32>(screen_x / params.screen_width, screen_y / params.screen_height);
    let aspect = params.screen_width / params.screen_height;
    let uv = (screen_uv - 0.5) * 2.0;

    // Camera pulled back to see more of the infinite grid
    // Slowly drift through the space
    let drift_x = sin(time * 0.1) * 2.0;
    let drift_y = cos(time * 0.08) * 1.5;
    let ro = vec3<f32>(drift_x, drift_y, 8.0 + sin(time * 0.05) * 2.0);
    let rd = normalize(vec3<f32>(uv.x * aspect * 1.2, uv.y * 1.2, -1.0));

    let result = raymarch(ro, rd, time);
    return result.rgb;
}

// Combine scene (background) + pattern (stereogram overlay)
fn combine_pattern(scene_color: vec3<f32>, pattern: vec3<f32>) -> vec3<f32> {
    let strength = params.noise_strength;
    let tinted_pattern = pattern * (scene_color + 0.3);
    return scene_color * (1.0 - strength) + tinted_pattern * strength;
}

// ============ Stereogram depth sampling ============

fn sample_depth(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(depth_texture, depth_sampler, uv, 0.0).r;
}

// ============ Main SIRDS with 3D background ============

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let pixel_x = in.uv.x * params.screen_width;
    let pixel_y = in.uv.y * params.screen_height;

    let max_separation = params.pattern_width;
    let min_separation = params.pattern_width * 0.65;

    // Get 3D scene at ACTUAL screen position (visible background)
    let scene_color = get_scene(pixel_x, pixel_y, params.time);

    // First column: noise tiles directly at pixel_x
    if pixel_x < params.pattern_width {
        let noise = get_pattern(pixel_x, pixel_y, params.time);
        let color = combine_pattern(scene_color, noise);
        return vec4<f32>(color, 1.0);
    }

    // SIRDS trace-back algorithm to find tiled pattern_x
    var trace_x = pixel_x;
    let max_iter = i32(ceil(params.screen_width / min_separation)) + 2;

    for (var i = 0; i < 50; i = i + 1) {
        if trace_x < params.pattern_width || i >= max_iter {
            break;
        }

        let trace_uv = vec2<f32>(trace_x / params.screen_width, in.uv.y);
        let trace_depth = sample_depth(trace_uv);
        let separation = mix(max_separation, min_separation, trace_depth * params.depth_scale);
        trace_x = trace_x - separation;
    }

    // Wrap to pattern range
    var pattern_x = trace_x;
    if pattern_x < 0.0 {
        pattern_x = params.pattern_width - ((-pattern_x) % params.pattern_width);
        if pattern_x >= params.pattern_width {
            pattern_x = 0.0;
        }
    } else if pattern_x >= params.pattern_width {
        pattern_x = pattern_x % params.pattern_width;
    }

    // Noise at TILED position (for stereogram), scene at REAL position (visible)
    let noise = get_pattern(pattern_x, pixel_y, params.time);
    let color = combine_pattern(scene_color, noise);
    return vec4<f32>(color, 1.0);
}
