// ETS2 Studio PBR / Blinn-Phong + eut2.truckpaint + eut2.glass + eut2.lamp WGSL shader.

struct CameraUniforms {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
};

struct DrawUniforms {
    model: mat4x4<f32>,
    // xyz = normal matrix rows or world-space accessory tint
    accessory_tint: vec4<f32>, // xyz = paint_color tint, w = has_tint (1.0 or 0.0)
};

struct MaterialUniforms {
    diffuse_shininess: vec4<f32>,     // xyz = diffuse, w = shininess
    specular_reflection: vec4<f32>,   // xyz = specular, w = reflection / env strength
    env_factor_opacity: vec4<f32>,    // xyz = env_factor, w = opacity (glass/alpha)
    tint_fresnel: vec4<f32>,          // xyz = glass tint, w = fresnel power
    // Truckpaint parameters
    base_color: vec4<f32>,            // xyz = base_color, w = flags_f32 (bitmask)
    flip_color: vec4<f32>,            // xyz = flip_color, w = flip_strength
    flake_color: vec4<f32>,           // xyz = flake_color, w = flake_density
    mask_r_color: vec4<f32>,          // xyz = mask_r_color, w = flake_scale
    mask_g_color: vec4<f32>,          // xyz = mask_g_color, w = clearcoat_rolloff
    mask_b_color: vec4<f32>,          // xyz = mask_b_color, w = shader_kind (0=dif, 1=truckpaint, 2=glass, 3=lamp, 4=chrome)
};

// Material flags encoded in base_color.w (bitmask as u32):
// bit 0 (1): has_base_texture
// bit 1 (2): has_paint_mask_texture
// bit 2 (4): is_airbrush (company / full-color paint job texture)
// bit 3 (8): is_flipflake
// bit 4 (16): use_alternate_uvset (uv1 for paint mask)

@group(0) @binding(0)
var<uniform> camera: CameraUniforms;

@group(1) @binding(0)
var<uniform> draw_data: DrawUniforms;

@group(2) @binding(0)
var<uniform> material: MaterialUniforms;

@group(2) @binding(1)
var base_tex: texture_2d<f32>;

@group(2) @binding(2)
var base_sampler: sampler;

@group(2) @binding(3)
var paint_mask_tex: texture_2d<f32>;

@group(2) @binding(4)
var paint_mask_sampler: sampler;

struct MeshVertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv0: vec2<f32>,
    @location(3) uv1: vec2<f32>,
    @location(4) color: vec4<f32>,
};

struct MeshVertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv0: vec2<f32>,
    @location(3) uv1: vec2<f32>,
    @location(4) vertex_color: vec4<f32>,
};

fn linear_to_srgb(linear: vec3<f32>) -> vec3<f32> {
    let clamped = clamp(linear, vec3<f32>(0.0), vec3<f32>(1.0));
    let low = clamped * 12.92;
    let high = 1.055 * pow(clamped, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, clamped <= vec3<f32>(0.0031308));
}

fn studio_env_reflection(refl_dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(refl_dir.y * 0.5 + 0.5, 0.0, 1.0);
    let ground = vec3<f32>(0.06, 0.07, 0.09);
    let horizon = vec3<f32>(0.22, 0.26, 0.32);
    let sky = vec3<f32>(0.55, 0.64, 0.78);
    let base_env = mix(ground, mix(horizon, sky, smoothstep(0.45, 0.95, up)), smoothstep(0.0, 0.55, up));
    // Soft studio softbox highlight
    let softbox_dir = normalize(vec3<f32>(0.35, 0.90, 0.25));
    let softbox = pow(max(dot(refl_dir, softbox_dir), 0.0), 18.0) * 0.85;
    return base_env + vec3<f32>(softbox);
}

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

@vertex
fn vs_mesh(input: MeshVertexIn) -> MeshVertexOut {
    var out: MeshVertexOut;
    let world_pos = draw_data.model * vec4<f32>(input.position, 1.0);
    let normal_mat = mat3x3<f32>(
        draw_data.model[0].xyz,
        draw_data.model[1].xyz,
        draw_data.model[2].xyz,
    );
    out.clip_position = camera.view_proj * world_pos;
    out.world_pos = world_pos.xyz;
    out.world_normal = normalize(normal_mat * input.normal);
    out.uv0 = input.uv0;
    out.uv1 = input.uv1;
    out.vertex_color = input.color;
    return out;
}

@fragment
fn fs_mesh(input: MeshVertexOut, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let raw_normal = normalize(input.world_normal);
    let normal = select(-raw_normal, raw_normal, is_front);
    let view_dir = normalize(camera.camera_pos.xyz - input.world_pos);
    let n_dot_v = max(dot(normal, view_dir), 0.0);

    let key_dir = normalize(vec3<f32>(0.55, 0.82, 0.48));
    let fill_dir = normalize(vec3<f32>(-0.58, 0.35, -0.62));
    let rim_dir = normalize(vec3<f32>(0.0, 0.42, -0.90));

    let key_diff = max(dot(normal, key_dir), 0.0);
    let fill_diff = max(dot(normal, fill_dir), 0.0) * 0.32;
    let rim_diff = max(dot(normal, rim_dir), 0.0) * 0.22;
    let hemi = 0.20 + 0.16 * (normal.y * 0.5 + 0.5);

    let flags = u32(material.base_color.w + 0.5);
    let has_base_tex = (flags & 1u) != 0u;
    let has_mask_tex = (flags & 2u) != 0u;
    let is_airbrush = (flags & 4u) != 0u;
    let is_flipflake = (flags & 8u) != 0u;
    let use_alt_uv = (flags & 16u) != 0u;

    let shader_kind = u32(material.mask_b_color.w + 0.5);

    var tex_sample = vec4<f32>(1.0, 1.0, 1.0, 1.0);
    if has_base_tex {
        tex_sample = textureSample(base_tex, base_sampler, input.uv0);
    }

    var albedo = tex_sample.rgb * material.diffuse_shininess.rgb * input.vertex_color.rgb;
    var alpha = tex_sample.a * material.env_factor_opacity.w;

    // Apply accessory-level paint_color tint (e.g. &3c809d49) when present.
    if draw_data.accessory_tint.w > 0.5 {
        albedo = albedo * draw_data.accessory_tint.rgb;
    }

    let refl_dir = reflect(-view_dir, normal);
    let env_color = studio_env_reflection(refl_dir);
    let fresnel_pow = max(material.tint_fresnel.w, 1.5);
    let fresnel = pow(1.0 - n_dot_v, fresnel_pow);

    // 1 = eut2.truckpaint
    if shader_kind == 1u {
        var paint_col = material.base_color.rgb;
        if is_flipflake {
            let flip_strength = clamp(material.flip_color.w, 0.2, 2.5);
            let flip_factor = clamp(pow(1.0 - n_dot_v, 1.8) * flip_strength, 0.0, 1.0);
            paint_col = mix(paint_col, material.flip_color.rgb, flip_factor);

            let flake_scale = max(material.mask_r_color.w, 32.0);
            let flake_density = clamp(material.flake_color.w, 0.0, 1.0);
            let flake_cell = floor(input.uv0 * flake_scale * 4.0);
            let spark = hash21(flake_cell);
            let half_vec_flake = normalize(key_dir + view_dir);
            let flake_spec = pow(max(dot(normal, half_vec_flake), 0.0), 48.0);
            let sparkle = step(1.0 - flake_density * 0.45, spark) * (0.35 + flake_spec * 1.4);
            paint_col += material.flake_color.rgb * sparkle * 0.65;
        }

        if has_mask_tex {
            let mask_uv = select(input.uv0, input.uv1, use_alt_uv);
            let mask_sample = textureSample(paint_mask_tex, paint_mask_sampler, mask_uv);
            if is_airbrush {
                // Company paint jobs / full-color airbrush textures blend via alpha.
                paint_col = mix(paint_col, mask_sample.rgb, mask_sample.a);
            } else {
                // Standard 3-channel ETS2 RGB mask: R/G/B weights replace base paint.
                let mask_sum = clamp(mask_sample.r + mask_sample.g + mask_sample.b, 0.0, 1.0);
                let masked = mask_sample.r * material.mask_r_color.rgb
                    + mask_sample.g * material.mask_g_color.rgb
                    + mask_sample.b * material.mask_b_color.rgb;
                paint_col = paint_col * (1.0 - mask_sum) + masked;
            }
        }

        // Multiply base AO / detail texture with computed truckpaint color.
        albedo = paint_col * tex_sample.rgb * input.vertex_color.rgb;
        if draw_data.accessory_tint.w > 0.5 {
            albedo = albedo * draw_data.accessory_tint.rgb;
        }

        let shininess = max(material.diffuse_shininess.w, 48.0);
        let half_vec = normalize(key_dir + view_dir);
        let spec = pow(max(dot(normal, half_vec), 0.0), shininess) * 0.55;
        let clearcoat_rolloff = clamp(material.mask_g_color.w, 0.2, 2.5);
        let clearcoat = (0.08 + 0.65 * fresnel) * clearcoat_rolloff * 0.45;
        let lit = albedo * (hemi + key_diff * 0.90 + fill_diff + rim_diff)
            + material.specular_reflection.rgb * spec
            + env_color * material.env_factor_opacity.rgb * clearcoat;
        return vec4<f32>(linear_to_srgb(lit), 1.0);
    }

    // 2 = eut2.glass (alpha blended)
    if shader_kind == 2u {
        let glass_tint = material.tint_fresnel.rgb * albedo;
        let glass_alpha = clamp(material.env_factor_opacity.w + fresnel * 0.45, 0.12, 0.92);
        let half_vec = normalize(key_dir + view_dir);
        let spec = pow(max(dot(normal, half_vec), 0.0), 96.0) * 0.95;
        let lit = glass_tint * (hemi + key_diff * 0.5)
            + env_color * (0.28 + fresnel * 0.72)
            + vec3<f32>(spec);
        return vec4<f32>(linear_to_srgb(lit), glass_alpha);
    }

    // 3 = eut2.lamp (emissive boost)
    if shader_kind == 3u {
        let lit = albedo * (0.85 + key_diff * 0.35) + albedo * 0.65;
        return vec4<f32>(linear_to_srgb(lit), clamp(alpha, 0.0, 1.0));
    }

    // 4 = chrome / high-reflection metal
    if shader_kind == 4u {
        let half_vec = normalize(key_dir + view_dir);
        let spec = pow(max(dot(normal, half_vec), 0.0), 120.0) * 1.1;
        let metal_env = env_color * (0.62 + 0.38 * fresnel);
        let lit = mix(albedo * (hemi + key_diff * 0.6), metal_env * albedo, 0.72)
            + material.specular_reflection.rgb * spec;
        return vec4<f32>(linear_to_srgb(lit), 1.0);
    }

    // 0 = standard eut2.dif.spec / PBR-Blinn-Phong
    let shininess = max(material.diffuse_shininess.w, 16.0);
    let half_vec = normalize(key_dir + view_dir);
    let spec = pow(max(dot(normal, half_vec), 0.0), shininess) * 0.32;
    let env_contrib = env_color * material.env_factor_opacity.rgb
        * material.specular_reflection.w * (0.15 + 0.55 * fresnel);
    let lit = albedo * (hemi + key_diff * 0.92 + fill_diff + rim_diff)
        + material.specular_reflection.rgb * spec
        + env_contrib;
    return vec4<f32>(linear_to_srgb(lit), clamp(alpha, 0.0, 1.0));
}
