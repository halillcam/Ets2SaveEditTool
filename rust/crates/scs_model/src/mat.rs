//! SCS `.mat` material definition parser (ETS2 1.50+ modern `effect` and legacy `material` formats).

use std::collections::HashMap;

use crate::ModelError;

/// Texture coordinate addressing mode parsed from `.mat` or `.tobj` definitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextureAddressMode {
    #[default]
    Repeat,
    Clamp,
    ClampToEdge,
    ClampToBorder,
    Mirror,
    MirrorClamp,
    MirrorClampToEdge,
}

impl TextureAddressMode {
    /// Parses a textual addressing mode keyword used in `.mat` and `.tobj` files.
    pub fn from_keyword(keyword: &str) -> Option<Self> {
        match keyword.trim().to_ascii_lowercase().as_str() {
            "repeat" => Some(Self::Repeat),
            "clamp" => Some(Self::Clamp),
            "clamp_to_edge" => Some(Self::ClampToEdge),
            "clamp_to_border" => Some(Self::ClampToBorder),
            "mirror" => Some(Self::Mirror),
            "mirror_clamp" => Some(Self::MirrorClamp),
            "mirror_clamp_to_edge" => Some(Self::MirrorClampToEdge),
            _ => None,
        }
    }
}

/// High-level shader effect family used by the renderer to pick a pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaterialEffectKind {
    TruckPaint,
    DifSpec,
    Glass,
    Lamp,
    ShadowOnly,
    Other,
}

/// A texture slot referenced by an SCS `.mat` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatTextureSlot {
    /// Slot index (`texture[N]` in legacy `.mat`, declaration order in modern `.mat`).
    pub index: u32,
    /// Semantic texture name (e.g. `"texture_base"`, `"texture_paintjob"`, `"texture_nmap"`).
    pub name: String,
    /// Path to the `.tobj` asset (absolute VFS path or relative to the `.mat` directory).
    pub source: String,
    /// Horizontal UV addressing mode.
    pub u_address: TextureAddressMode,
    /// Vertical UV addressing mode.
    pub v_address: TextureAddressMode,
}

impl MatTextureSlot {
    /// Resolves `self.source` against the parent `.mat` VFS path when `source` is relative.
    pub fn resolved_source(&self, mat_vfs_path: &str) -> String {
        resolve_vfs_path(mat_vfs_path, &self.source)
    }
}

/// Parsed SCS `.mat` material definition.
#[derive(Debug, Clone, PartialEq)]
pub struct ScsMaterial {
    /// Full shader effect identifier (e.g. `"eut2.truckpaint.airbrush.altuv.rfx"`).
    pub effect: String,
    /// Ordered texture slots referenced by the material.
    pub textures: Vec<MatTextureSlot>,
    /// Linear RGB diffuse color multiplier.
    pub diffuse: [f32; 3],
    /// Linear RGB specular color multiplier.
    pub specular: [f32; 3],
    /// Specular exponent / shininess.
    pub shininess: f32,
    /// Environment reflection RGB factor.
    pub env_factor: [f32; 3],
    /// Glass/surface tint RGB color.
    pub tint: [f32; 3],
    /// Tint opacity factor (`0.0..=1.0`).
    pub tint_opacity: f32,
    /// Fresnel `[bias, scale]` pair.
    pub fresnel: [f32; 2],
    /// Auxiliary shader vectors (`aux[N]`).
    pub aux: HashMap<u32, Vec<f32>>,
    /// Planar/environment reflection factor.
    pub reflection: f32,
    /// Additional ambient term (`add_ambient`).
    pub add_ambient: f32,
}

impl Default for ScsMaterial {
    fn default() -> Self {
        Self {
            effect: String::new(),
            textures: Vec::new(),
            diffuse: [1.0, 1.0, 1.0],
            specular: [0.0, 0.0, 0.0],
            shininess: 16.0,
            env_factor: [0.0, 0.0, 0.0],
            tint: [1.0, 1.0, 1.0],
            tint_opacity: 0.0,
            fresnel: [0.2, 0.9],
            aux: HashMap::new(),
            reflection: 0.0,
            add_ambient: 0.0,
        }
    }
}

impl ScsMaterial {
    /// Parses a UTF-8 `.mat` byte slice (stripping an optional UTF-8 BOM).
    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, ModelError> {
        let text = std::str::from_utf8(bytes).map_err(|err| ModelError::InvalidFormat {
            format: "MAT",
            reason: format!("invalid UTF-8: {err}"),
        })?;
        Self::parse(text)
    }

    /// Parses an SCS `.mat` text definition (both modern `effect : "..."` and legacy `material : "..."`).
    pub fn parse(input: &str) -> Result<Self, ModelError> {
        let cleaned = strip_comments(input.trim_start_matches('\u{feff}'));
        let tokens = tokenize(&cleaned)?;
        let mut cursor = 0usize;

        let header_kw = tokens.get(cursor).ok_or_else(|| ModelError::InvalidFormat {
            format: "MAT",
            reason: "empty material file".to_owned(),
        })?;

        match header_kw {
            Token::Ident(kw) if kw == "effect" || kw == "material" => {
                cursor += 1;
            }
            other => {
                return Err(ModelError::InvalidFormat {
                    format: "MAT",
                    reason: format!("expected 'effect' or 'material' header, found {other:?}"),
                });
            }
        }

        expect_token(&tokens, &mut cursor, &Token::Colon, "expected ':' after material header")?;
        let effect = expect_string(&tokens, &mut cursor, "expected quoted effect name")?;
        expect_token(&tokens, &mut cursor, &Token::LBrace, "expected '{' to start material body")?;

        let mut material = Self {
            effect,
            ..Self::default()
        };

        let mut legacy_paths: HashMap<u32, String> = HashMap::new();
        let mut legacy_names: HashMap<u32, String> = HashMap::new();
        let mut modern_index: u32 = 0;

        while cursor < tokens.len() {
            if matches!(tokens.get(cursor), Some(Token::RBrace)) {
                break;
            }

            let key = expect_ident(&tokens, &mut cursor, "expected attribute name in material body")?;

            // Optional array index: `texture[0]`, `texture_name[0]`, `aux[5]`
            let array_index = if matches!(tokens.get(cursor), Some(Token::LBracket)) {
                cursor += 1;
                let idx_val = expect_u32(&tokens, &mut cursor, "expected integer index inside '[...]'")?;
                expect_token(&tokens, &mut cursor, &Token::RBracket, "expected ']' after index")?;
                Some(idx_val)
            } else {
                None
            };

            expect_token(&tokens, &mut cursor, &Token::Colon, "expected ':' after attribute name")?;

            match (key.as_str(), array_index) {
                // Modern ETS2 1.50+ nested texture block: `texture : "texture_base" { source : "..." ... }`
                ("texture", None) => {
                    let tex_name = expect_string(&tokens, &mut cursor, "expected texture slot name")?;
                    expect_token(&tokens, &mut cursor, &Token::LBrace, "expected '{' for texture block")?;
                    let slot = parse_modern_texture_block(&tokens, &mut cursor, modern_index, tex_name)?;
                    modern_index += 1;
                    material.textures.push(slot);
                }
                // Legacy texture path: `texture[0] : "/path/to/file.tobj"`
                ("texture", Some(idx)) => {
                    let path = expect_string(&tokens, &mut cursor, "expected texture path string")?;
                    legacy_paths.insert(idx, path);
                }
                // Legacy texture name: `texture_name[0] : "texture_base"`
                ("texture_name", Some(idx)) => {
                    let name = expect_string(&tokens, &mut cursor, "expected texture_name string")?;
                    legacy_names.insert(idx, name);
                }
                ("diffuse", None) => {
                    material.diffuse = parse_vec3(&tokens, &mut cursor, "diffuse")?;
                }
                ("specular", None) => {
                    material.specular = parse_vec3(&tokens, &mut cursor, "specular")?;
                }
                ("env_factor", None) => {
                    material.env_factor = parse_vec3(&tokens, &mut cursor, "env_factor")?;
                }
                ("tint", None) => {
                    material.tint = parse_vec3(&tokens, &mut cursor, "tint")?;
                }
                ("fresnel", None) => {
                    material.fresnel = parse_vec2(&tokens, &mut cursor, "fresnel")?;
                }
                ("shininess", None) => {
                    material.shininess = expect_f32(&tokens, &mut cursor, "shininess")?;
                }
                ("tint_opacity", None) => {
                    material.tint_opacity = expect_f32(&tokens, &mut cursor, "tint_opacity")?;
                }
                ("reflection", None) => {
                    material.reflection = expect_f32(&tokens, &mut cursor, "reflection")?;
                }
                ("add_ambient" | "additional_ambient", None) => {
                    material.add_ambient = expect_f32(&tokens, &mut cursor, "add_ambient")?;
                }
                ("aux", Some(idx)) => {
                    let values = parse_float_list(&tokens, &mut cursor, "aux")?;
                    material.aux.insert(idx, values);
                }
                _ => {
                    skip_value(&tokens, &mut cursor)?;
                }
            }
        }

        // Merge legacy `texture[N]` and `texture_name[N]` entries in ascending slot index order.
        if !legacy_paths.is_empty() {
            let mut indices: Vec<u32> = legacy_paths.keys().copied().collect();
            indices.sort_unstable();
            for idx in indices {
                if let Some(source) = legacy_paths.remove(&idx) {
                    let name = legacy_names
                        .remove(&idx)
                        .unwrap_or_else(|| format!("texture_{idx}"));
                    material.textures.push(MatTextureSlot {
                        index: idx,
                        name,
                        source,
                        u_address: TextureAddressMode::Repeat,
                        v_address: TextureAddressMode::Repeat,
                    });
                }
            }
        }

        Ok(material)
    }

    /// Classifies the material's shader effect into a high-level rendering family.
    pub fn effect_kind(&self) -> MaterialEffectKind {
        if self.is_shadow_only() {
            MaterialEffectKind::ShadowOnly
        } else if self.is_truckpaint() {
            MaterialEffectKind::TruckPaint
        } else if self.is_glass() {
            MaterialEffectKind::Glass
        } else if self.is_lamp() {
            MaterialEffectKind::Lamp
        } else if self.is_dif_spec() {
            MaterialEffectKind::DifSpec
        } else {
            MaterialEffectKind::Other
        }
    }

    /// Returns `true` if this material uses an `eut2.truckpaint` shader variant.
    pub fn is_truckpaint(&self) -> bool {
        has_effect_prefix(&self.effect, "eut2.truckpaint")
    }

    /// Returns `true` if this material uses an `eut2.dif.spec` shader variant.
    pub fn is_dif_spec(&self) -> bool {
        has_effect_prefix(&self.effect, "eut2.dif.spec")
    }

    /// Returns `true` if this material uses an `eut2.glass` shader variant.
    pub fn is_glass(&self) -> bool {
        has_effect_prefix(&self.effect, "eut2.glass")
    }

    /// Returns `true` if this material uses an `eut2.lamp` shader variant.
    pub fn is_lamp(&self) -> bool {
        has_effect_prefix(&self.effect, "eut2.lamp")
    }

    /// Returns `true` if this material uses `eut2.shadowonly` or `eut2.fakeshadow`.
    pub fn is_shadow_only(&self) -> bool {
        has_effect_prefix(&self.effect, "eut2.shadowonly")
            || has_effect_prefix(&self.effect, "eut2.fakeshadow")
    }

    /// Returns `true` if the effect uses alpha blending (`.over`, `.blend`, `.glass`, or standalone `.add`).
    /// Note: `.add.env` is additive environment reflection on OPAQUE materials, NOT alpha blending.
    pub fn is_alpha_blended(&self) -> bool {
        self.is_glass()
            || has_effect_flavor(&self.effect, "over")
            || has_effect_flavor(&self.effect, "blend")
            || has_standalone_add_flavor(&self.effect)
    }

    /// Returns `true` if the `truckpaint` effect enables airbrush paintjob overlay.
    pub fn is_airbrush(&self) -> bool {
        has_effect_flavor(&self.effect, "airbrush")
    }

    /// Returns `true` if the `truckpaint` effect enables metallic flip-flake shading.
    pub fn is_flipflake(&self) -> bool {
        has_effect_flavor(&self.effect, "flipflake")
    }

    /// Returns `true` if the effect expects the alternate UV set (`.altuv`).
    pub fn uses_alt_uv(&self) -> bool {
        has_effect_flavor(&self.effect, "altuv")
    }

    /// Finds a texture slot by its semantic name (case-insensitive).
    pub fn texture_by_name(&self, name: &str) -> Option<&MatTextureSlot> {
        self.textures
            .iter()
            .find(|slot| slot.name.eq_ignore_ascii_case(name))
    }

    /// Returns the primary albedo/base texture slot (`"texture_base"` or slot `0`).
    pub fn base_texture(&self) -> Option<&MatTextureSlot> {
        self.texture_by_name("texture_base")
            .or_else(|| self.textures.iter().find(|slot| slot.index == 0))
            .or_else(|| self.textures.first())
    }

    /// Returns the truckpaint overlay texture slot (`"texture_paintjob"`), if present.
    pub fn paintjob_texture(&self) -> Option<&MatTextureSlot> {
        self.texture_by_name("texture_paintjob")
    }

    /// Returns the normal map texture slot (`"texture_nmap"`), if present.
    pub fn normal_texture(&self) -> Option<&MatTextureSlot> {
        self.texture_by_name("texture_nmap")
    }

    /// Returns the mask texture slot (`"texture_mask"`), if present.
    pub fn mask_texture(&self) -> Option<&MatTextureSlot> {
        self.texture_by_name("texture_mask")
    }
}

fn has_effect_prefix(effect: &str, prefix: &str) -> bool {
    let lower = effect.to_ascii_lowercase();
    lower == prefix || lower.starts_with(&format!("{prefix}."))
}

fn has_effect_flavor(effect: &str, flavor: &str) -> bool {
    effect
        .split('.')
        .any(|part| part.eq_ignore_ascii_case(flavor))
}

fn has_standalone_add_flavor(effect: &str) -> bool {
    let parts: Vec<&str> = effect.split('.').collect();
    for (idx, part) in parts.iter().enumerate() {
        if part.eq_ignore_ascii_case("add") {
            let is_add_env = parts
                .get(idx + 1)
                .is_some_and(|next| next.eq_ignore_ascii_case("env"));
            if !is_add_env {
                return true;
            }
        }
    }
    false
}

/// Resolves a potentially relative VFS asset path against a base file's VFS path.
pub fn resolve_vfs_path(base_file_path: &str, target_path: &str) -> String {
    let normalized_target = target_path.trim().replace('\\', "/");
    if normalized_target.starts_with('/') {
        return normalized_target;
    }

    let normalized_base = base_file_path.trim().replace('\\', "/");
    let parent = match normalized_base.rfind('/') {
        Some(idx) => &normalized_base[..idx],
        None => "",
    };

    let combined = if parent.is_empty() {
        normalized_target
    } else {
        format!("{parent}/{normalized_target}")
    };

    let mut stack: Vec<&str> = Vec::new();
    for segment in combined.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            seg => stack.push(seg),
        }
    }

    format!("/{}", stack.join("/"))
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Ident(String),
    Str(String),
    Colon,
    Comma,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    LParen,
    RParen,
}

fn strip_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut in_string = false;

    while i < bytes.len() {
        let ch = bytes[i];
        if in_string {
            out.push(ch as char);
            if ch == b'\\' && i + 1 < bytes.len() {
                i += 1;
                out.push(bytes[i] as char);
            } else if ch == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }

        if ch == b'"' {
            in_string = true;
            out.push('"');
            i += 1;
        } else if ch == b'#' || (ch == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/') {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if ch == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else {
            // Preserve UTF-8 characters accurately.
            if let Some(c) = input[i..].chars().next() {
                out.push(c);
                i += c.len_utf8();
            } else {
                break;
            }
        }
    }

    out
}

fn tokenize(input: &str) -> Result<Vec<Token>, ModelError> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }

        match c {
            ':' => {
                tokens.push(Token::Colon);
                i += 1;
            }
            ',' => {
                tokens.push(Token::Comma);
                i += 1;
            }
            '{' => {
                tokens.push(Token::LBrace);
                i += 1;
            }
            '}' => {
                tokens.push(Token::RBrace);
                i += 1;
            }
            '[' => {
                tokens.push(Token::LBracket);
                i += 1;
            }
            ']' => {
                tokens.push(Token::RBracket);
                i += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            '"' => {
                i += 1;
                let mut s = String::new();
                let mut closed = false;
                while i < chars.len() {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                        s.push(chars[i]);
                        i += 1;
                    } else if chars[i] == '"' {
                        closed = true;
                        i += 1;
                        break;
                    } else {
                        s.push(chars[i]);
                        i += 1;
                    }
                }
                if !closed {
                    return Err(ModelError::InvalidFormat {
                        format: "MAT",
                        reason: "unterminated string literal".to_owned(),
                    });
                }
                tokens.push(Token::Str(s));
            }
            _ => {
                let start = i;
                while i < chars.len()
                    && !chars[i].is_whitespace()
                    && !matches!(
                        chars[i],
                        ':' | ',' | '{' | '}' | '[' | ']' | '(' | ')' | '"'
                    )
                {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                tokens.push(Token::Ident(word));
            }
        }
    }

    Ok(tokens)
}

fn expect_token(
    tokens: &[Token],
    cursor: &mut usize,
    expected: &Token,
    msg: &str,
) -> Result<(), ModelError> {
    match tokens.get(*cursor) {
        Some(tok) if tok == expected => {
            *cursor += 1;
            Ok(())
        }
        other => Err(ModelError::InvalidFormat {
            format: "MAT",
            reason: format!("{msg}, found {other:?}"),
        }),
    }
}

fn expect_ident(tokens: &[Token], cursor: &mut usize, msg: &str) -> Result<String, ModelError> {
    match tokens.get(*cursor) {
        Some(Token::Ident(s)) => {
            *cursor += 1;
            Ok(s.clone())
        }
        other => Err(ModelError::InvalidFormat {
            format: "MAT",
            reason: format!("{msg}, found {other:?}"),
        }),
    }
}

fn expect_string(tokens: &[Token], cursor: &mut usize, msg: &str) -> Result<String, ModelError> {
    match tokens.get(*cursor) {
        Some(Token::Str(s)) => {
            *cursor += 1;
            Ok(s.clone())
        }
        other => Err(ModelError::InvalidFormat {
            format: "MAT",
            reason: format!("{msg}, found {other:?}"),
        }),
    }
}

fn expect_u32(tokens: &[Token], cursor: &mut usize, msg: &str) -> Result<u32, ModelError> {
    let raw = expect_ident(tokens, cursor, msg)?;
    raw.parse::<u32>().map_err(|_| ModelError::InvalidFormat {
        format: "MAT",
        reason: format!("{msg}: '{raw}' is not a valid u32"),
    })
}

fn parse_scs_f32(raw: &str) -> Option<f32> {
    if let Some(hex) = raw.strip_prefix('&') {
        u32::from_str_radix(hex, 16).ok().map(f32::from_bits)
    } else {
        raw.parse::<f32>().ok()
    }
}

fn expect_f32(tokens: &[Token], cursor: &mut usize, field: &str) -> Result<f32, ModelError> {
    let raw = expect_ident(tokens, cursor, &format!("expected float for '{field}'"))?;
    parse_scs_f32(&raw).ok_or_else(|| ModelError::InvalidFormat {
        format: "MAT",
        reason: format!("invalid float '{raw}' for '{field}'"),
    })
}

fn parse_float_list(
    tokens: &[Token],
    cursor: &mut usize,
    field: &str,
) -> Result<Vec<f32>, ModelError> {
    let close = match tokens.get(*cursor) {
        Some(Token::LBrace) => {
            *cursor += 1;
            Token::RBrace
        }
        Some(Token::LParen) => {
            *cursor += 1;
            Token::RParen
        }
        Some(Token::Ident(_)) => {
            let v = expect_f32(tokens, cursor, field)?;
            return Ok(vec![v]);
        }
        other => {
            return Err(ModelError::InvalidFormat {
                format: "MAT",
                reason: format!("expected vector or float for '{field}', found {other:?}"),
            });
        }
    };

    let mut values = Vec::new();
    while *cursor < tokens.len() {
        if tokens.get(*cursor) == Some(&close) {
            *cursor += 1;
            return Ok(values);
        }
        if matches!(tokens.get(*cursor), Some(Token::Comma)) {
            *cursor += 1;
            continue;
        }
        values.push(expect_f32(tokens, cursor, field)?);
    }

    Err(ModelError::InvalidFormat {
        format: "MAT",
        reason: format!("unterminated vector for '{field}'"),
    })
}

fn parse_vec2(tokens: &[Token], cursor: &mut usize, field: &str) -> Result<[f32; 2], ModelError> {
    let vals = parse_float_list(tokens, cursor, field)?;
    if vals.len() < 2 {
        return Err(ModelError::InvalidFormat {
            format: "MAT",
            reason: format!("expected at least 2 floats for '{field}', got {}", vals.len()),
        });
    }
    Ok([vals[0], vals[1]])
}

fn parse_vec3(tokens: &[Token], cursor: &mut usize, field: &str) -> Result<[f32; 3], ModelError> {
    let vals = parse_float_list(tokens, cursor, field)?;
    match vals.len() {
        1 => Ok([vals[0], vals[0], vals[0]]),
        2 => Ok([vals[0], vals[1], 0.0]),
        n if n >= 3 => Ok([vals[0], vals[1], vals[2]]),
        _ => Err(ModelError::InvalidFormat {
            format: "MAT",
            reason: format!("empty vector for '{field}'"),
        }),
    }
}

fn parse_modern_texture_block(
    tokens: &[Token],
    cursor: &mut usize,
    index: u32,
    name: String,
) -> Result<MatTextureSlot, ModelError> {
    let mut source = String::new();
    let mut u_address = TextureAddressMode::Repeat;
    let mut v_address = TextureAddressMode::Repeat;

    while *cursor < tokens.len() {
        if matches!(tokens.get(*cursor), Some(Token::RBrace)) {
            *cursor += 1;
            return Ok(MatTextureSlot {
                index,
                name,
                source,
                u_address,
                v_address,
            });
        }

        let key = expect_ident(tokens, cursor, "expected key inside texture block")?;
        expect_token(tokens, cursor, &Token::Colon, "expected ':' inside texture block")?;

        match key.as_str() {
            "source" => {
                source = expect_string(tokens, cursor, "expected texture source string")?;
            }
            "u_address" => {
                let raw = expect_ident_or_str(tokens, cursor, "expected u_address value")?;
                if let Some(mode) = TextureAddressMode::from_keyword(&raw) {
                    u_address = mode;
                }
            }
            "v_address" => {
                let raw = expect_ident_or_str(tokens, cursor, "expected v_address value")?;
                if let Some(mode) = TextureAddressMode::from_keyword(&raw) {
                    v_address = mode;
                }
            }
            _ => {
                skip_value(tokens, cursor)?;
            }
        }
    }

    Err(ModelError::InvalidFormat {
        format: "MAT",
        reason: "unterminated texture block".to_owned(),
    })
}

fn expect_ident_or_str(
    tokens: &[Token],
    cursor: &mut usize,
    msg: &str,
) -> Result<String, ModelError> {
    match tokens.get(*cursor) {
        Some(Token::Ident(s)) | Some(Token::Str(s)) => {
            *cursor += 1;
            Ok(s.clone())
        }
        other => Err(ModelError::InvalidFormat {
            format: "MAT",
            reason: format!("{msg}, found {other:?}"),
        }),
    }
}

fn skip_value(tokens: &[Token], cursor: &mut usize) -> Result<(), ModelError> {
    match tokens.get(*cursor) {
        Some(Token::LBrace) => skip_balanced(tokens, cursor, Token::LBrace, Token::RBrace),
        Some(Token::LParen) => skip_balanced(tokens, cursor, Token::LParen, Token::RParen),
        Some(Token::Str(_)) | Some(Token::Ident(_)) => {
            *cursor += 1;
            // Some unknown attributes may be followed by a nested block (e.g. `foo : "bar" { ... }`).
            if matches!(tokens.get(*cursor), Some(Token::LBrace)) {
                skip_balanced(tokens, cursor, Token::LBrace, Token::RBrace)?;
            }
            Ok(())
        }
        other => Err(ModelError::InvalidFormat {
            format: "MAT",
            reason: format!("unexpected token while skipping attribute value: {other:?}"),
        }),
    }
}

fn skip_balanced(
    tokens: &[Token],
    cursor: &mut usize,
    open: Token,
    close: Token,
) -> Result<(), ModelError> {
    let mut depth = 0usize;
    while *cursor < tokens.len() {
        let tok = &tokens[*cursor];
        *cursor += 1;
        if *tok == open {
            depth += 1;
        } else if *tok == close {
            depth -= 1;
            if depth == 0 {
                return Ok(());
            }
        }
    }
    Err(ModelError::InvalidFormat {
        format: "MAT",
        reason: "unterminated delimited block".to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modern_ets2_150_material() {
        let src = r#"
effect : "eut2.dif.spec.rfx" {
	diffuse : { 0.8 , 0.9 , 1.0 }
	specular : { 0.5 , 0.5 , 0.5 }
	shininess : 50
	add_ambient : 0.1
	reflection : 0.25
	env_factor : { 0.073239 , 0.073239 , 0.073239 }
	fresnel : { 0.2 , 0.9 }
	tint : { 0.95 , 0.98 , 1.0 }
	tint_opacity : 0.35
	aux[5] : { 1.0 , 0.5 , 0.25 }
	aux[6] : { 0.1 , 0.2 , 0.3 , 0.4 }
	texture : "texture_base" {
		source : "/vehicle/truck/volvo_fh16_2012/color.tobj"
		u_address : repeat
		v_address : clamp
		mip_filter : linear
	}
	texture : "texture_reflection" {
		source : "/material/environment/vehicle_reflection.tobj"
		u_address : clamp_to_edge
		v_address : mirror
	}
}
"#;
        let mat = ScsMaterial::parse(src).expect("valid modern mat");
        assert_eq!(mat.effect, "eut2.dif.spec.rfx");
        assert_eq!(mat.effect_kind(), MaterialEffectKind::DifSpec);
        assert!(mat.is_dif_spec());
        assert!(!mat.is_truckpaint());
        assert_eq!(mat.diffuse, [0.8, 0.9, 1.0]);
        assert_eq!(mat.specular, [0.5, 0.5, 0.5]);
        assert!((mat.shininess - 50.0).abs() < 1e-6);
        assert!((mat.reflection - 0.25).abs() < 1e-6);
        assert!((mat.add_ambient - 0.1).abs() < 1e-6);
        assert_eq!(mat.fresnel, [0.2, 0.9]);
        assert_eq!(mat.tint, [0.95, 0.98, 1.0]);
        assert!((mat.tint_opacity - 0.35).abs() < 1e-6);
        assert_eq!(mat.aux.get(&5), Some(&vec![1.0, 0.5, 0.25]));
        assert_eq!(mat.aux.get(&6), Some(&vec![0.1, 0.2, 0.3, 0.4]));
        assert_eq!(mat.textures.len(), 2);
        assert_eq!(mat.textures[0].index, 0);
        assert_eq!(mat.textures[0].name, "texture_base");
        assert_eq!(
            mat.textures[0].source,
            "/vehicle/truck/volvo_fh16_2012/color.tobj"
        );
        assert_eq!(mat.textures[0].u_address, TextureAddressMode::Repeat);
        assert_eq!(mat.textures[0].v_address, TextureAddressMode::Clamp);
        assert_eq!(mat.textures[1].u_address, TextureAddressMode::ClampToEdge);
        assert_eq!(mat.textures[1].v_address, TextureAddressMode::Mirror);
    }

    #[test]
    fn parses_legacy_truckpaint_material() {
        let src = r#"
// Legacy truckpaint material
material : "eut2.truckpaint.airbrush.flipflake.altuv.rfx" {
	texture[0] : "/vehicle/truck/volvo_fh16_2012/color.tobj"
	texture_name[0] : "texture_base"
	texture[2] : "/vehicle/truck/upgrade/paintjob/empty.tobj"
	texture_name[2] : "texture_paintjob"
	texture[1] : "/material/environment/vehicle_reflection.tobj"
	texture_name[1] : "texture_reflection"
	diffuse : { &3f800000 , 1.0 , 1.0 }
	specular : { 1.5 , 1.5 , 1.5 }
	shininess : 250
	aux[5] : { 1.0 , 0.0 , 0.0 }
}
"#;
        let mat = ScsMaterial::parse(src).expect("valid legacy mat");
        assert_eq!(mat.effect_kind(), MaterialEffectKind::TruckPaint);
        assert!(mat.is_truckpaint());
        assert!(mat.is_airbrush());
        assert!(mat.is_flipflake());
        assert!(mat.uses_alt_uv());
        assert_eq!(mat.diffuse, [1.0, 1.0, 1.0]);
        assert_eq!(mat.textures.len(), 3);
        assert_eq!(mat.textures[0].index, 0);
        assert_eq!(mat.textures[1].index, 1);
        assert_eq!(mat.textures[2].index, 2);
        assert_eq!(
            mat.paintjob_texture().map(|t| t.source.as_str()),
            Some("/vehicle/truck/upgrade/paintjob/empty.tobj")
        );
    }

    #[test]
    fn classifies_glass_lamp_and_shadowonly_effects() {
        let glass = ScsMaterial::parse(r#"effect : "eut2.glass.rfx" { tint_opacity : 0.2 }"#)
            .expect("glass");
        assert_eq!(glass.effect_kind(), MaterialEffectKind::Glass);
        assert!(glass.is_glass());
        assert!(glass.is_alpha_blended());

        let lamp = ScsMaterial::parse(r#"effect : "eut2.lamp.add.env" {}"#).expect("lamp");
        assert_eq!(lamp.effect_kind(), MaterialEffectKind::Lamp);
        assert!(lamp.is_lamp());
        assert!(!lamp.is_alpha_blended());

        let opaque_env = ScsMaterial::parse(r#"effect : "eut2.dif.spec.weight.add.env" {}"#)
            .expect("opaque_env");
        assert!(!opaque_env.is_alpha_blended());

        let decal_over =
            ScsMaterial::parse(r#"effect : "eut2.dif.spec.decal.over" {}"#).expect("decal_over");
        assert!(decal_over.is_alpha_blended());

        let standalone_add =
            ScsMaterial::parse(r#"effect : "eut2.dif.spec.add" {}"#).expect("standalone_add");
        assert!(standalone_add.is_alpha_blended());

        let shadow = ScsMaterial::parse(r#"effect : "eut2.shadowonly" {}"#).expect("shadow");
        assert_eq!(shadow.effect_kind(), MaterialEffectKind::ShadowOnly);
        assert!(shadow.is_shadow_only());
    }

    #[test]
    fn resolves_relative_tobj_paths() {
        assert_eq!(
            resolve_vfs_path("/automat/ab/ab1234.mat", "../textures/metal.tobj"),
            "/automat/textures/metal.tobj"
        );
        assert_eq!(
            resolve_vfs_path("/automat/ab/ab1234.mat", "/vehicle/shared/color.tobj"),
            "/vehicle/shared/color.tobj"
        );
    }

    #[test]
    fn rejects_invalid_header() {
        let err = ScsMaterial::parse("shader : \"foo\" {}").unwrap_err();
        assert!(matches!(err, ModelError::InvalidFormat { format: "MAT", .. }));
    }

    #[test]
    #[ignore = "requires local ETS2 installation"]
    fn live_ets2_parses_real_mat_files() {
        let install = scs_archive::detect_ets2_installation().expect("detect ETS2");
        let base_vehicle = install.install_dir.join("base_vehicle.scs");
        let mut archive = scs_archive::ScsArchive::open(&base_vehicle).expect("open base_vehicle.scs");

        // Walk `/automat` in base_vehicle.scs and parse up to 50 real `.mat` files.
        let automat = archive
            .list_dir("automat")
            .expect("list automat dir")
            .expect("automat dir present");
        let mut parsed_count = 0usize;
        let mut truckpaint_count = 0usize;

        for subdir in automat.subdirs.iter().take(10) {
            let sub_path = format!("automat/{subdir}");
            let Ok(Some(listing)) = archive.list_dir(&sub_path) else {
                continue;
            };
            for file in listing.files.iter().filter(|f| f.ends_with(".mat")).take(5) {
                let full_path = format!("{sub_path}/{file}");
                let bytes = archive
                    .read_file(&full_path)
                    .expect("read .mat")
                    .expect(".mat exists");
                let mat = ScsMaterial::parse_bytes(&bytes)
                    .unwrap_or_else(|e| panic!("failed to parse {full_path}: {e}"));
                assert!(!mat.effect.is_empty(), "{full_path} had empty effect");
                if mat.is_truckpaint() {
                    truckpaint_count += 1;
                }
                parsed_count += 1;
            }
        }
        println!(
            "Live ETS2 .mat verification: parsed {parsed_count} materials ({truckpaint_count} truckpaint)"
        );
        assert!(parsed_count >= 10, "expected at least 10 live .mat files");
    }
}
