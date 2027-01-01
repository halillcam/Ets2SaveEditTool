// ETS2 Service-Quality Studio PBR + Procedural Garage IBL + eut2.truckpaint + Glass + Lamp WGSL shader.

struct CameraUniforms {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
};

struct DrawUniforms {
    model: mat4x4<f32>,
    accessory_tint: vec4<f32>, // xyz = paint_color tint, w = has_tint (1.0 or 0.0)
};

struct MaterialUniforms {
    diffuse_shininess: vec4<f32>,     // xyz = diffuse, w = shininess
    specular_reflection: vec4<f32>,   // xyz = specular, w = reflection / env strength
    env_factor_opacity: vec4<f32>,    // xyz = env_factor, w = opacity (glass/alpha)
    tint_fresnel: vec4<f32>,          // xyz = glass tint, w = fresnel power
    base_color: vec4<f32>,            // xyz = base_color, w = flags_f32 (bitmask)
    flip_color: vec4<f32>,            // xyz = flip_color, w = flip_strength
    flake_color: vec4<f32>,           // xyz = flake_color, w = flake_density
    mask_r_color: vec4<f32>,          // xyz = mask_r_color, w = flake_scale
    mask_g_color: vec4<f32>,          // xyz = mask_g_color, w = clearcoat_rolloff
    mask_b_color: vec4<f32>,          // xyz = mask_b_color, w = shader_kind (0=dif, 1=truckpaint, 2=glass, 3=lamp, 4=chrome)
    pbr_params: vec4<f32>,            // x = roughness, y = metallic, z = ao_strength, w = clearcoat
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

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    let t = clamp(1.0 - cos_theta, 0.0, 1.0);
    let t2 = t * t;
    return f0 + (vec3<f32>(1.0) - f0) * (t2 * t2 * t);
}

// Balanced procedural studio/service-bay IBL environment dome (zero cubemap VRAM).
fn sample_studio_ibl(refl_dir: vec3<f32>, roughness: f32) -> vec3<f32> {
    let r = normalize(refl_dir);
    let rough = clamp(roughness, 0.04, 1.0);
    let sharpness = mix(34.0, 2.2, rough * rough);

    let up = clamp(r.y * 0.5 + 0.5, 0.0, 1.0);
    let garage_floor = vec3<f32>(0.11, 0.125, 0.148);
    let lower_wall = vec3<f32>(0.20, 0.225, 0.265);
    let horizon_band = vec3<f32>(0.38, 0.42, 0.48);
    let upper_bay = vec3<f32>(0.46, 0.52, 0.60);
    let skylight = vec3<f32>(0.68, 0.74, 0.84);

    var env = mix(garage_floor, lower_wall, smoothstep(0.05, 0.40, up));
    env = mix(env, horizon_band, smoothstep(0.38, 0.52, up));
    env = mix(env, upper_bay, smoothstep(0.52, 0.78, up));
    env = mix(env, skylight, smoothstep(0.76, 0.98, up));

    // Crisp studio LED horizon strip wrapping around the service bay walls (lights wheel rims & doors).
    let horizon_strip = exp(-abs(r.y - 0.02) * mix(10.0, 2.0, rough)) * mix(0.65, 0.18, rough);
    env += vec3<f32>(0.94, 0.96, 1.00) * horizon_strip;

    // Overhead warm-white main softbox panel.
    let softbox_key = normalize(vec3<f32>(0.36, 0.88, 0.30));
    let key_lobe = pow(max(dot(r, softbox_key), 0.0), sharpness) * mix(0.85, 0.16, rough);
    env += vec3<f32>(1.00, 0.97, 0.92) * key_lobe;

    // Opposite cool studio fill strip.
    let softbox_fill = normalize(vec3<f32>(-0.70, 0.54, -0.45));
    let fill_lobe = pow(max(dot(r, softbox_fill), 0.0), sharpness * 0.65) * mix(0.52, 0.12, rough);
    env += vec3<f32>(0.78, 0.89, 1.00) * fill_lobe;

    // Lower side bounce strip so wheel arches, tires, and lug nuts pick up clean separation.
    let low_bounce = exp(-abs(r.y + 0.18) * 6.0) * 0.18;
    env += vec3<f32>(0.42, 0.46, 0.52) * low_bounce;

    // Rear warm accent strip.
    let rim_strip = normalize(vec3<f32>(0.18, 0.34, -0.92));
    let rim_lobe = pow(max(dot(r, rim_strip), 0.0), sharpness * 0.5) * mix(0.32, 0.08, rough);
    env += vec3<f32>(1.00, 0.86, 0.68) * rim_lobe;

    return env;
}

fn ggx_specular_lobe(normal: vec3<f32>, view_dir: vec3<f32>, light_dir: vec3<f32>, roughness: f32) -> f32 {
    let half_vec = normalize(light_dir + view_dir);
    let n_dot_h = max(dot(normal, half_vec), 0.0);
    let a = max(roughness * roughness, 0.01);
    let a2 = a * a;
    let denom = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return clamp(a2 / max(3.14159 * denom * denom, 0.0005), 0.0, 5.0);
}

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn aces_tonemap(c: vec3<f32>) -> vec3<f32> {
    let exposed = max(c, vec3<f32>(0.0)) * 0.96;
    let a = 2.51;
    let b = 0.03;
    let cc = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((exposed * (a * exposed + b)) / (exposed * (cc * exposed + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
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
    let n_dot_v = max(dot(normal, view_dir), 0.001);
    let is_interior = camera.camera_pos.w > 0.5;

    // 3-point ETS2 service-garage rig (warm overhead key, cool side fill, soft rear rim).
    let key_dir = select(
        normalize(vec3<f32>(0.52, 0.78, 0.50)),
        normalize(vec3<f32>(0.25, 0.68, 0.69)),
        is_interior,
    );
    let fill_dir = select(
        normalize(vec3<f32>(-0.74, 0.34, -0.58)),
        normalize(vec3<f32>(-0.55, 0.45, -0.70)),
        is_interior,
    );
    let rim_dir = normalize(vec3<f32>(0.08, 0.46, -0.88));
    let ground_bounce_dir = normalize(vec3<f32>(0.0, -1.0, 0.2));

    let key_diff = max(dot(normal, key_dir), 0.0);
    let fill_diff = max(dot(normal, fill_dir), 0.0) * select(0.36, 0.52, is_interior);
    let rim_diff = max(dot(normal, rim_dir), 0.0) * select(0.24, 0.36, is_interior);
    let bounce_diff = max(dot(normal, ground_bounce_dir), 0.0) * 0.18;
    let hemi = select(
        0.28 + 0.16 * (normal.y * 0.5 + 0.5),
        0.44 + 0.22 * (normal.y * 0.5 + 0.5),
        is_interior,
    );

    // SCS Prism3D encodes baked vertex color AO with 0.5 (byte 128) as neutral 1.0.
    // Multiply by 2.0 and keep a gentle crevice floor so black tires/fenders/tables never crush.
    let vcol_raw = clamp(input.vertex_color.rgb * 2.0, vec3<f32>(0.0), vec3<f32>(1.0));
    let vcol_ao = mix(vec3<f32>(0.42), vcol_raw, 0.62);
    let vcol_paint_ao = mix(vec3<f32>(0.58), vcol_raw, 0.46);

    let flags = u32(material.base_color.w + 0.5);
    let has_base_tex = (flags & 1u) != 0u;
    let has_mask_tex = (flags & 2u) != 0u;
    let is_airbrush = (flags & 4u) != 0u;
    let is_flipflake = (flags & 8u) != 0u;
    let use_alt_uv = (flags & 16u) != 0u;

    let shader_kind = u32(material.mask_b_color.w + 0.5);
    let roughness = clamp(material.pbr_params.x, 0.04, 1.0);
    let metallic = clamp(material.pbr_params.y, 0.0, 1.0);
    let clearcoat_amt = clamp(material.pbr_params.w, 0.0, 1.0);
    let clamped_env_factor = min(material.env_factor_opacity.rgb, vec3<f32>(1.0));

    var tex_sample = vec4<f32>(1.0, 1.0, 1.0, 1.0);
    if has_base_tex {
        tex_sample = textureSample(base_tex, base_sampler, input.uv0);
    }

    var albedo = tex_sample.rgb * material.diffuse_shininess.rgb * vcol_ao;
    var alpha = tex_sample.a * material.env_factor_opacity.w;

    if draw_data.accessory_tint.w > 0.5 {
        albedo = albedo * draw_data.accessory_tint.rgb;
    }

    let refl_dir = reflect(-view_dir, normal);
    let env_color = sample_studio_ibl(refl_dir, roughness);
    let clearcoat_env = sample_studio_ibl(refl_dir, 0.06);
    let f0_dielectric = vec3<f32>(0.04);
    let f0_mixed = mix(f0_dielectric, albedo, metallic);
    let fresnel_rgb = fresnel_schlick(n_dot_v, f0_mixed);
    let fresnel_cc = fresnel_schlick(n_dot_v, f0_dielectric).x;

    // 1 = eut2.truckpaint (accurate linear RGB channels + clearcoat + flipflake + RGB mask / airbrush)
    if shader_kind == 1u {
        var paint_col = material.base_color.rgb;
        if is_flipflake {
            let flip_strength = clamp(material.flip_color.w, 0.2, 2.5);
            let flip_factor = clamp(pow(1.0 - n_dot_v, 1.85) * flip_strength, 0.0, 1.0);
            paint_col = mix(paint_col, material.flip_color.rgb, flip_factor);

            let flake_scale = max(material.mask_r_color.w, 32.0);
            let flake_density = clamp(material.flake_color.w, 0.0, 1.0);
            let flake_cell = floor(input.uv0 * flake_scale * 4.5);
            let spark = hash21(flake_cell);
            let flake_lobe = ggx_specular_lobe(normal, view_dir, key_dir, 0.16);
            let sparkle = step(1.0 - flake_density * 0.48, spark) * (0.25 + flake_lobe * 0.42);
            paint_col += material.flake_color.rgb * sparkle * 0.38;
        }

        if has_mask_tex {
            let mask_uv = select(input.uv0, input.uv1, use_alt_uv);
            let mask_sample = textureSample(paint_mask_tex, paint_mask_sampler, mask_uv);
            if is_airbrush {
                paint_col = mix(paint_col, mask_sample.rgb, mask_sample.a);
            } else {
                let mask_sum = clamp(mask_sample.r + mask_sample.g + mask_sample.b, 0.0, 1.0);
                let masked = mask_sample.r * material.mask_r_color.rgb
                    + mask_sample.g * material.mask_g_color.rgb
                    + mask_sample.b * material.mask_b_color.rgb;
                paint_col = paint_col * (1.0 - mask_sum) + masked;
            }
        }

        albedo = paint_col * tex_sample.rgb * vcol_paint_ao;
        if draw_data.accessory_tint.w > 0.5 {
            albedo = albedo * draw_data.accessory_tint.rgb;
        }

        let spec_key = ggx_specular_lobe(normal, view_dir, key_dir, roughness) * 0.18;
        let spec_fill = ggx_specular_lobe(normal, view_dir, fill_dir, max(roughness, 0.14)) * 0.09;
        let cc_spec = ggx_specular_lobe(normal, view_dir, key_dir, 0.065) * 0.22 * clearcoat_amt;
        let cc_rolloff = clamp(material.mask_g_color.w, 0.35, 1.4);
        let clearcoat_refl = clearcoat_env * fresnel_cc * clearcoat_amt * cc_rolloff * 0.26;
        let lit = albedo * (hemi + key_diff * 0.72 + fill_diff + rim_diff + bounce_diff * 0.50)
            + material.specular_reflection.rgb * (spec_key + spec_fill)
            + vec3<f32>(cc_spec)
            + clearcoat_refl * max(clamped_env_factor, vec3<f32>(0.36));
        return vec4<f32>(linear_to_srgb(aces_tonemap(lit)), 1.0);
    }

    // 2 = eut2.glass (clear dark-tinted interior visibility + grazing studio IBL reflection)
    if shader_kind == 2u {
        let glass_fresnel = fresnel_schlick(n_dot_v, vec3<f32>(0.04)).x;
        let glass_tint = mix(vec3<f32>(0.04, 0.06, 0.09), material.tint_fresnel.rgb * 0.20, 0.5);
        let base_opacity = select(
            clamp(material.env_factor_opacity.w * 0.34, 0.12, 0.28),
            clamp(material.env_factor_opacity.w * 0.18, 0.06, 0.14),
            is_interior,
        );
        let glass_alpha = clamp(base_opacity + glass_fresnel * 0.42, 0.06, 0.62);
        let lens_spec = ggx_specular_lobe(normal, view_dir, key_dir, 0.05) * 0.32;
        let lit = glass_tint * (hemi + key_diff * 0.22)
            + clearcoat_env * (0.07 + glass_fresnel * 0.36)
            + vec3<f32>(lens_spec);
        return vec4<f32>(linear_to_srgb(aces_tonemap(lit)), glass_alpha);
    }

    // 3 = eut2.lamp (refractive headlight lens sparkle + balanced emissive glow)
    if shader_kind == 3u {
        let lamp_fresnel = fresnel_schlick(n_dot_v, vec3<f32>(0.05)).x;
        let lens_glint = ggx_specular_lobe(normal, view_dir, key_dir, 0.06) * 0.38;
        let base_glow = albedo * (0.85 + key_diff * 0.28) + albedo * 0.24;
        let lit = base_glow + clearcoat_env * (0.12 + lamp_fresnel * 0.35) + vec3<f32>(lens_glint);
        return vec4<f32>(linear_to_srgb(aces_tonemap(lit)), 1.0);
    }

    // 4 = genuine chrome / polished metal (crisp hub/rim/bar reflections without washing out dark tones)
    if shader_kind == 4u {
        let metal_env = sample_studio_ibl(refl_dir, min(roughness, 0.14));
        let spec_key = ggx_specular_lobe(normal, view_dir, key_dir, min(roughness, 0.10)) * 0.44;
        let spec_fill = ggx_specular_lobe(normal, view_dir, fill_dir, min(roughness + 0.04, 0.18)) * 0.22;
        let refl_weight = mix(0.62, 0.94, fresnel_rgb.r);
        let lit = albedo * (hemi * 0.48 + key_diff * 0.35) * (1.0 - refl_weight * 0.48)
            + metal_env * mix(vec3<f32>(0.85), albedo, 0.55) * refl_weight * 1.05
            + material.specular_reflection.rgb * (spec_key + spec_fill);
        return vec4<f32>(linear_to_srgb(aces_tonemap(lit)), 1.0);
    }

    // 0 = standard eut2.dif.spec with clear matte rubber vs glossy metal rim separation
    // Note: in ETS2, diffuse texture alpha stores specular/smoothness (not transparency) on opaque shaders.
    let diff_weight = 1.0 - metallic * 0.44;
    let diffuse_lit = albedo * diff_weight * (hemi + key_diff * 0.90 + fill_diff + rim_diff + bounce_diff);
    let spec_strength = mix(0.22, 0.62, metallic) * (1.0 - roughness * 0.68);
    let spec_key = ggx_specular_lobe(normal, view_dir, key_dir, roughness) * spec_strength;
    let spec_fill = ggx_specular_lobe(normal, view_dir, fill_dir, max(roughness, 0.18)) * spec_strength * 0.50;
    let env_scale = material.specular_reflection.w * (1.0 - roughness * 0.72);
    let env_contrib = env_color * mix(clamped_env_factor, f0_mixed, metallic * 0.75)
        * max(env_scale, metallic * 0.70) * (0.18 + 0.82 * fresnel_rgb);
    let lit = diffuse_lit
        + mix(material.specular_reflection.rgb, f0_mixed, metallic) * (spec_key + spec_fill)
        + env_contrib;
    let is_alpha_decal = (flags & 32u) != 0u;
    let out_alpha = select(1.0, clamp(alpha, 0.0, 1.0), is_alpha_decal);
    return vec4<f32>(linear_to_srgb(aces_tonemap(lit)), out_alpha);
}
