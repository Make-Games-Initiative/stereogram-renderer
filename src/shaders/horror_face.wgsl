// Horror face shader - SEPARATE PASS
//
// Takes the rendered stereogram and warps it like a face
// is pressing through plastic from behind.
//
// Input: already-rendered stereogram texture
// Output: warped/displaced stereogram with face pushing through

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

struct HorrorParams {
    screen_width: f32,
    screen_height: f32,
    pattern_width: f32,
    depth_scale: f32,
    emergence: f32,
    face_x: f32,
    face_y: f32,
    face_scale: f32,
    time: f32,
    light_x: f32,
    light_y: f32,
    shade_strength: f32,
};

@group(0) @binding(0) var stereogram_texture: texture_2d<f32>;  // Pre-rendered stereogram
@group(0) @binding(1) var face_depth: texture_2d<f32>;
@group(0) @binding(2) var face_silhouette: texture_2d<f32>;
@group(0) @binding(3) var tex_sampler: sampler;
@group(0) @binding(4) var<uniform> params: HorrorParams;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);
    return out;
}

fn screen_to_face_uv(screen_uv: vec2<f32>) -> vec2<f32> {
    let centered = (screen_uv - vec2<f32>(params.face_x, params.face_y)) / params.face_scale;
    return centered + 0.5;
}

fn is_valid_face_uv(face_uv: vec2<f32>) -> bool {
    return face_uv.x >= 0.0 && face_uv.x <= 1.0 && face_uv.y >= 0.0 && face_uv.y <= 1.0;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let face_uv = screen_to_face_uv(in.uv);

    // Sample face data
    var silhouette = 0.0;
    var face_d = 0.0;

    if is_valid_face_uv(face_uv) {
        silhouette = textureSampleLevel(face_silhouette, tex_sampler, face_uv, 0.0).r;
        face_d = textureSampleLevel(face_depth, tex_sampler, face_uv, 0.0).r;
    }

    let face_active = silhouette > 0.02 && params.emergence > 0.0;

    // Start with original stereogram
    var sample_uv = in.uv;

    if face_active {
        // === PLASTIC MEMBRANE DISPLACEMENT ===

        // Calculate depth gradient
        let texel = vec2<f32>(0.01, 0.01);
        let d_left = textureSampleLevel(face_depth, tex_sampler, face_uv - vec2<f32>(texel.x, 0.0), 0.0).r;
        let d_right = textureSampleLevel(face_depth, tex_sampler, face_uv + vec2<f32>(texel.x, 0.0), 0.0).r;
        let d_up = textureSampleLevel(face_depth, tex_sampler, face_uv - vec2<f32>(0.0, texel.y), 0.0).r;
        let d_down = textureSampleLevel(face_depth, tex_sampler, face_uv + vec2<f32>(0.0, texel.y), 0.0).r;

        let grad = vec2<f32>(d_right - d_left, d_down - d_up);

        // Strong displacement - face pushes the texture outward
        // Like a face pressing into a membrane from behind
        let push_strength = face_d * params.emergence * 0.25;

        // Displacement follows the surface gradient (stretches over contours)
        let displacement = grad * push_strength * 15.0 * silhouette;

        // Also add radial push from face center for more "bulge"
        let from_center = in.uv - vec2<f32>(params.face_x, params.face_y);
        let radial_push = from_center * push_strength * 0.5 * silhouette;

        sample_uv = in.uv - displacement - radial_push;
    }

    // Sample the pre-rendered stereogram at displaced position
    var final_color = textureSampleLevel(stereogram_texture, tex_sampler, sample_uv, 0.0).rgb;

    // === PLASTIC MEMBRANE SHADING ===
    if face_active {
        let texel = vec2<f32>(0.015, 0.015);
        let d_left = textureSampleLevel(face_depth, tex_sampler, face_uv - vec2<f32>(texel.x, 0.0), 0.0).r;
        let d_right = textureSampleLevel(face_depth, tex_sampler, face_uv + vec2<f32>(texel.x, 0.0), 0.0).r;
        let d_up = textureSampleLevel(face_depth, tex_sampler, face_uv - vec2<f32>(0.0, texel.y), 0.0).r;
        let d_down = textureSampleLevel(face_depth, tex_sampler, face_uv + vec2<f32>(0.0, texel.y), 0.0).r;

        let grad_x = d_right - d_left;
        let grad_y = d_down - d_up;
        let grad_len = length(vec2<f32>(grad_x, grad_y));

        // Directional lighting
        let light_dir = normalize(vec2<f32>(params.light_x, params.light_y));
        var lighting = 0.5;
        if grad_len > 0.0005 {
            let normal_2d = vec2<f32>(grad_x, grad_y) / grad_len;
            lighting = dot(normal_2d, light_dir) * 0.5 + 0.5;
        }

        // Plastic stretching thin at peaks (nose, brow)
        let thin_stretch = pow(face_d, 1.2) * 0.5;

        // Rim lighting - edges catch light
        let rim = pow(grad_len * 8.0, 1.5) * 0.4;

        // Specular-like highlights on peaks
        let specular = pow(max(0.0, face_d - 0.5) * 2.0, 3.0) * 0.3;

        // Combined shading
        let shade = 0.6 + lighting * 0.5 + thin_stretch + rim + specular;

        let blend = silhouette * params.emergence * params.shade_strength;
        final_color = final_color * mix(1.0, shade, blend);

        // Slight desaturation at stretch points (plastic under stress)
        let gray = dot(final_color, vec3<f32>(0.299, 0.587, 0.114));
        let stress = pow(face_d, 2.0) * params.emergence * silhouette * 0.3;
        final_color = mix(final_color, vec3<f32>(gray), stress);
    }

    return vec4<f32>(final_color, 1.0);
}
