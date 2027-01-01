struct Uniforms {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> uniforms: Uniforms;

struct SolidVertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

struct SolidVertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

fn linear_to_srgb(linear: vec3<f32>) -> vec3<f32> {
    let clamped = clamp(linear, vec3<f32>(0.0), vec3<f32>(1.0));
    let low = clamped * 12.92;
    let high = 1.055 * pow(clamped, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, clamped <= vec3<f32>(0.0031308));
}

@vertex
fn vs_solid(input: SolidVertexIn) -> SolidVertexOut {
    var out: SolidVertexOut;
    out.clip_position = uniforms.view_proj * vec4<f32>(input.position, 1.0);
    out.world_pos = input.position;
    out.world_normal = input.normal;
    out.color = input.color;
    return out;
}

@fragment
fn fs_solid(input: SolidVertexOut) -> @location(0) vec4<f32> {
    let normal = normalize(input.world_normal);
    let key_dir = normalize(vec3<f32>(0.55, 0.85, 0.45));
    let fill_dir = normalize(vec3<f32>(-0.5, 0.35, -0.65));
    let view_dir = normalize(uniforms.camera_pos.xyz - input.world_pos);

    let key_diffuse = max(dot(normal, key_dir), 0.0);
    let fill_diffuse = max(dot(normal, fill_dir), 0.0) * 0.28;
    let hemi = 0.22 + 0.14 * (normal.y * 0.5 + 0.5);

    let half_vec = normalize(key_dir + view_dir);
    let specular = pow(max(dot(normal, half_vec), 0.0), 32.0) * 0.18;

    let lit = input.color * (hemi + key_diffuse * 0.92 + fill_diffuse) + vec3<f32>(specular);
    return vec4<f32>(linear_to_srgb(lit), 1.0);
}

struct LineVertexIn {
    @location(0) position: vec3<f32>,
    @location(1) color: vec3<f32>,
};

struct LineVertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) color: vec3<f32>,
};

@vertex
fn vs_line(input: LineVertexIn) -> LineVertexOut {
    var out: LineVertexOut;
    out.clip_position = uniforms.view_proj * vec4<f32>(input.position, 1.0);
    out.world_pos = input.position;
    out.color = input.color;
    return out;
}

@fragment
fn fs_line(input: LineVertexOut) -> @location(0) vec4<f32> {
    let dist = length(input.world_pos.xz);
    let fade = clamp(1.0 - (dist / 16.0), 0.0, 1.0);
    let bg = vec3<f32>(0.0035, 0.0044, 0.0063);
    let blended = mix(bg, input.color, fade);
    return vec4<f32>(linear_to_srgb(blended), 1.0);
}

struct ShadowVertexIn {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

struct ShadowVertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_shadow(input: ShadowVertexIn) -> ShadowVertexOut {
    var out: ShadowVertexOut;
    out.clip_position = uniforms.view_proj * vec4<f32>(input.position, 1.0);
    out.uv = input.uv;
    return out;
}

@fragment
fn fs_shadow(input: ShadowVertexOut) -> @location(0) vec4<f32> {
    // Analytical rounded-rectangle soft contact shadow over subtle slate studio floor.
    let d = abs(input.uv) - vec2<f32>(0.54, 0.66);
    let outside = length(max(d, vec2<f32>(0.0, 0.0)));
    let inside = min(max(d.x, d.y), 0.0);
    let sdf = outside + inside;
    let penumbra = 1.0 - smoothstep(-0.18, 0.36, sdf);
    let core = 1.0 - smoothstep(-0.34, 0.06, sdf);
    let shadow_alpha = clamp(penumbra * 0.52 + core * 0.30, 0.0, 0.78);
    return vec4<f32>(0.0, 0.0, 0.0, shadow_alpha);
}
