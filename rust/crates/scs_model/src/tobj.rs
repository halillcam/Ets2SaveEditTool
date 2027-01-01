//! SCS `.tobj` texture object parser (both binary `0x70B10A01`/`0x010AB170` and text formats).

use crate::mat::{resolve_vfs_path, TextureAddressMode};
use crate::ModelError;

/// Little-endian binary `.tobj` magic (`01 0A B1 70` -> `0x70B10A01`).
pub const TOBJ_MAGIC_LE: u32 = 0x70B1_0A01;
/// Big-endian representation of the same 4-byte binary `.tobj` signature (`0x010AB170`).
pub const TOBJ_MAGIC_BE: u32 = 0x010A_B170;

/// Minimum binary `.tobj` header size in bytes (40 bytes before texture path entries).
const TOBJ_BINARY_HEADER_SIZE: usize = 40;

/// Parsed SCS `.tobj` texture descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TobjAsset {
    /// Referenced `.dds` texture path(s) (1 for 2D textures, 6 for cubemaps).
    pub texture_paths: Vec<String>,
    /// `true` if this `.tobj` describes a 6-face cubemap (`map cube` / binary type `5`).
    pub is_cube: bool,
    /// Horizontal (U) texture addressing mode.
    pub addr_u: TextureAddressMode,
    /// Vertical (V) texture addressing mode.
    pub addr_v: TextureAddressMode,
    /// `true` when mipmaps are disabled (`nomips`).
    pub no_mipmaps: bool,
    /// `true` when anisotropic filtering is disabled (`noanisotropic`).
    pub no_anisotropic: bool,
    /// `true` when texture data should be sampled in sRGB color space (`false` for linear/tsnormal).
    pub color_space_srgb: bool,
}

impl Default for TobjAsset {
    fn default() -> Self {
        Self {
            texture_paths: Vec::new(),
            is_cube: false,
            addr_u: TextureAddressMode::Repeat,
            addr_v: TextureAddressMode::Repeat,
            no_mipmaps: false,
            no_anisotropic: false,
            color_space_srgb: true,
        }
    }
}

impl TobjAsset {
    /// Parses either a binary or text `.tobj` payload.
    pub fn parse(bytes: &[u8]) -> Result<Self, ModelError> {
        if bytes.len() >= 4 {
            let magic_le = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            let magic_be = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            if magic_le == TOBJ_MAGIC_LE || magic_be == TOBJ_MAGIC_LE || magic_le == TOBJ_MAGIC_BE {
                return Self::parse_binary(bytes);
            }
        }
        Self::parse_text_bytes(bytes)
    }

    /// Parses a binary SCS `.tobj` file.
    pub fn parse_binary(bytes: &[u8]) -> Result<Self, ModelError> {
        if bytes.len() < TOBJ_BINARY_HEADER_SIZE {
            return Err(ModelError::InvalidFormat {
                format: "TOBJ",
                reason: format!(
                    "binary header too short ({} bytes, need at least {})",
                    bytes.len(),
                    TOBJ_BINARY_HEADER_SIZE
                ),
            });
        }

        let magic_le = read_u32_le(bytes, 0)?;
        let magic_be = read_u32_be(bytes, 0)?;
        let is_big_endian = if magic_le == TOBJ_MAGIC_LE {
            false
        } else if magic_be == TOBJ_MAGIC_LE || magic_le == TOBJ_MAGIC_BE {
            // Standard SCS binary TOBJ starts with bytes [0x01, 0x0A, 0xB1, 0x70] which is
            // 0x70B10A01 in LE and 0x010AB170 in BE; handle reversed [0x70, 0xB1, 0x0A, 0x01] too.
            magic_le == TOBJ_MAGIC_BE
        } else {
            return Err(ModelError::InvalidFormat {
                format: "TOBJ",
                reason: format!("invalid binary magic 0x{magic_le:08X}"),
            });
        };

        let map_type = bytes[0x18];
        let mip_filter = bytes[0x1B];
        let addr_u = decode_binary_address_mode(bytes[0x1C]);
        let addr_v = decode_binary_address_mode(bytes[0x1D]);
        // In SCS binary TOBJ: byte 0x20 is anisotropic flag (1 = disabled / no_anisotropic, 0 = default).
        let no_anisotropic = bytes[0x20] == 1;
        // Byte 0x22: custom color space (0 = default sRGB, 1 = linear / tsnormal).
        let color_space_srgb = bytes[0x22] == 0;
        let is_cube = map_type == 5;
        let no_mipmaps = mip_filter == 1;

        let expected_paths = if is_cube { 6usize } else { 1usize };
        let mut cursor = TOBJ_BINARY_HEADER_SIZE;
        let mut texture_paths = Vec::with_capacity(expected_paths);

        for idx in 0..expected_paths {
            if cursor + 8 > bytes.len() {
                return Err(ModelError::InvalidFormat {
                    format: "TOBJ",
                    reason: format!("truncated texture path header at entry {idx}"),
                });
            }
            let path_len = if is_big_endian {
                read_u32_be(bytes, cursor)? as usize
            } else {
                read_u32_le(bytes, cursor)? as usize
            };
            // Skip u32 path_len + u32 padding/high-word.
            cursor += 8;

            if path_len == 0 || cursor + path_len > bytes.len() {
                return Err(ModelError::InvalidFormat {
                    format: "TOBJ",
                    reason: format!(
                        "invalid texture path length {path_len} at entry {idx} (remaining {} bytes)",
                        bytes.len().saturating_sub(cursor)
                    ),
                });
            }

            let raw_path = &bytes[cursor..cursor + path_len];
            let path = std::str::from_utf8(raw_path).map_err(|err| ModelError::InvalidFormat {
                format: "TOBJ",
                reason: format!("invalid UTF-8 in texture path {idx}: {err}"),
            })?;
            texture_paths.push(path.trim_end_matches('\0').to_owned());
            cursor += path_len;
        }

        Ok(Self {
            texture_paths,
            is_cube,
            addr_u,
            addr_v,
            no_mipmaps,
            no_anisotropic,
            color_space_srgb,
        })
    }

    /// Parses a UTF-8 text `.tobj` byte slice.
    pub fn parse_text_bytes(bytes: &[u8]) -> Result<Self, ModelError> {
        let text = std::str::from_utf8(bytes).map_err(|err| ModelError::InvalidFormat {
            format: "TOBJ",
            reason: format!("invalid UTF-8 text TOBJ: {err}"),
        })?;
        Self::parse_text(text)
    }

    /// Parses a text `.tobj` descriptor.
    pub fn parse_text(input: &str) -> Result<Self, ModelError> {
        let text = input.trim_start_matches('\u{feff}');
        let mut asset = Self::default();
        let mut lines = text
            .lines()
            .map(|line| {
                let without_comment = line
                    .split("//")
                    .next()
                    .unwrap_or("")
                    .split('#')
                    .next()
                    .unwrap_or("");
                without_comment.trim()
            })
            .filter(|line| !line.is_empty())
            .peekable();

        while let Some(line) = lines.next() {
            let mut parts = line.split_whitespace();
            let Some(keyword) = parts.next() else {
                continue;
            };

            match keyword.to_ascii_lowercase().as_str() {
                "map" => {
                    let kind = parts.next().unwrap_or("2d").to_ascii_lowercase();
                    asset.is_cube = kind == "cube";
                    let expected = if asset.is_cube { 6 } else { 1 };
                    for _ in 0..expected {
                        if let Some(path_line) = lines.next() {
                            asset.texture_paths.push(path_line.trim_matches('"').to_owned());
                        }
                    }
                }
                "addr" => {
                    let mut modes = Vec::new();
                    for inline in parts {
                        if let Some(mode) = TextureAddressMode::from_keyword(inline) {
                            modes.push(mode);
                        }
                    }
                    while modes.len() < 2 {
                        let Some(next_line) = lines.peek().copied() else {
                            break;
                        };
                        if let Some(mode) = TextureAddressMode::from_keyword(next_line) {
                            modes.push(mode);
                            lines.next();
                        } else {
                            break;
                        }
                    }
                    // Consume optional third W address mode on cubemaps.
                    if let Some(next_line) = lines.peek().copied() {
                        if TextureAddressMode::from_keyword(next_line).is_some() {
                            lines.next();
                        }
                    }
                    if let Some(&u) = modes.first() {
                        asset.addr_u = u;
                    }
                    if let Some(&v) = modes.get(1) {
                        asset.addr_v = v;
                    }
                }
                "nomips" => {
                    asset.no_mipmaps = true;
                }
                "noanisotropic" => {
                    asset.no_anisotropic = true;
                }
                "usage" => {
                    let usage = parts.next().unwrap_or("").to_ascii_lowercase();
                    if usage == "tsnormal" || usage == "linear" {
                        asset.color_space_srgb = false;
                    }
                }
                "color_space" => {
                    let cs = parts.next().unwrap_or("").to_ascii_lowercase();
                    asset.color_space_srgb = cs != "linear";
                }
                _ => {}
            }
        }

        if asset.texture_paths.is_empty() {
            return Err(ModelError::InvalidFormat {
                format: "TOBJ",
                reason: "text TOBJ does not specify any texture path".to_owned(),
            });
        }

        Ok(asset)
    }

    /// Returns the primary `.dds` texture path (first path in `texture_paths`), if any.
    pub fn primary_texture_path(&self) -> Option<&str> {
        self.texture_paths.first().map(String::as_str)
    }

    /// Resolves all texture paths against the `.tobj` file's VFS path.
    pub fn resolved_texture_paths(&self, tobj_vfs_path: &str) -> Vec<String> {
        self.texture_paths
            .iter()
            .map(|p| resolve_vfs_path(tobj_vfs_path, p))
            .collect()
    }
}

fn decode_binary_address_mode(raw: u8) -> TextureAddressMode {
    match raw {
        0 => TextureAddressMode::Repeat,
        1 => TextureAddressMode::Clamp,
        2 => TextureAddressMode::ClampToEdge,
        3 => TextureAddressMode::ClampToBorder,
        4 => TextureAddressMode::Mirror,
        5 => TextureAddressMode::MirrorClamp,
        6 => TextureAddressMode::MirrorClampToEdge,
        _ => TextureAddressMode::Repeat,
    }
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, ModelError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| ModelError::InvalidFormat {
            format: "TOBJ",
            reason: format!("unexpected EOF reading u32 at offset {offset}"),
        })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Result<u32, ModelError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| ModelError::InvalidFormat {
            format: "TOBJ",
            reason: format!("unexpected EOF reading u32 at offset {offset}"),
        })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_binary_tobj(
        paths: &[&str],
        is_cube: bool,
        addr_u: u8,
        addr_v: u8,
        no_mipmaps: bool,
        no_anisotropic: bool,
        linear: bool,
    ) -> Vec<u8> {
        let mut buf = vec![0u8; TOBJ_BINARY_HEADER_SIZE];
        buf[0..4].copy_from_slice(&TOBJ_MAGIC_LE.to_le_bytes());
        buf[0x14] = 1;
        buf[0x18] = if is_cube { 5 } else { 2 };
        buf[0x1B] = if no_mipmaps { 1 } else { 2 };
        buf[0x1C] = addr_u;
        buf[0x1D] = addr_v;
        buf[0x20] = if no_anisotropic { 1 } else { 0 };
        buf[0x22] = if linear { 1 } else { 0 };

        for p in paths {
            buf.extend_from_slice(&(p.len() as u32).to_le_bytes());
            buf.extend_from_slice(&0u32.to_le_bytes());
            buf.extend_from_slice(p.as_bytes());
        }
        buf
    }

    #[test]
    fn parses_binary_2d_tobj() {
        let data = build_binary_tobj(
            &["/vehicle/truck/volvo_fh16_2012/color.dds"],
            false,
            0,
            2,
            true,
            true,
            true,
        );
        let asset = TobjAsset::parse(&data).expect("valid binary tobj");
        assert!(!asset.is_cube);
        assert_eq!(
            asset.texture_paths,
            vec!["/vehicle/truck/volvo_fh16_2012/color.dds"]
        );
        assert_eq!(asset.addr_u, TextureAddressMode::Repeat);
        assert_eq!(asset.addr_v, TextureAddressMode::ClampToEdge);
        assert!(asset.no_mipmaps);
        assert!(asset.no_anisotropic);
        assert!(!asset.color_space_srgb);
    }

    #[test]
    fn parses_binary_cubemap_tobj() {
        let faces = [
            "/env/px.dds",
            "/env/nx.dds",
            "/env/py.dds",
            "/env/ny.dds",
            "/env/pz.dds",
            "/env/nz.dds",
        ];
        let data = build_binary_tobj(&faces, true, 2, 2, false, false, false);
        let asset = TobjAsset::parse(&data).expect("valid cube tobj");
        assert!(asset.is_cube);
        assert_eq!(asset.texture_paths.len(), 6);
        assert_eq!(asset.texture_paths[0], "/env/px.dds");
        assert_eq!(asset.texture_paths[5], "/env/nz.dds");
        assert!(asset.color_space_srgb);
    }

    #[test]
    fn parses_text_2d_tobj() {
        let src = r#"
map 2d
    /vehicle/truck/daf_xf/color.dds
addr
    repeat
    clamp_to_edge
nomips
noanisotropic
usage tsnormal
"#;
        let asset = TobjAsset::parse(src.as_bytes()).expect("valid text tobj");
        assert!(!asset.is_cube);
        assert_eq!(asset.primary_texture_path(), Some("/vehicle/truck/daf_xf/color.dds"));
        assert_eq!(asset.addr_u, TextureAddressMode::Repeat);
        assert_eq!(asset.addr_v, TextureAddressMode::ClampToEdge);
        assert!(asset.no_mipmaps);
        assert!(asset.no_anisotropic);
        assert!(!asset.color_space_srgb);
    }

    #[test]
    fn rejects_truncated_binary_tobj() {
        let mut bad = vec![0u8; 20];
        bad[0..4].copy_from_slice(&TOBJ_MAGIC_LE.to_le_bytes());
        let err = TobjAsset::parse(&bad).unwrap_err();
        assert!(matches!(err, ModelError::InvalidFormat { format: "TOBJ", .. }));
    }

    #[test]
    #[ignore = "requires local ETS2 installation"]
    fn live_ets2_parses_real_tobj_files() {
        let install = scs_archive::detect_ets2_installation().expect("detect ETS2");
        let mut vfs = scs_archive::ScsVfs::new();
        for name in ["base.scs", "base_share.scs", "base_vehicle.scs"] {
            let p = install.install_dir.join(name);
            if p.is_file() {
                vfs.mount(scs_archive::ScsArchive::open(&p).expect("open archive"));
            }
        }

        let base_vehicle = install.install_dir.join("base_vehicle.scs");
        let mut archive = scs_archive::ScsArchive::open(&base_vehicle).expect("open base_vehicle.scs");

        // Discover real `.tobj` paths from `/automat` `.mat` files in base_vehicle.scs.
        let automat = archive
            .list_dir("automat")
            .expect("list automat dir")
            .expect("automat dir present");
        let mut parsed_count = 0usize;
        for subdir in automat.subdirs.iter().take(12) {
            let sub_path = format!("automat/{subdir}");
            let Ok(Some(listing)) = archive.list_dir(&sub_path) else {
                continue;
            };
            for file in listing.files.iter().filter(|f| f.ends_with(".mat")).take(5) {
                let full_mat = format!("{sub_path}/{file}");
                let Ok(Some(mat_bytes)) = archive.read_file(&full_mat) else {
                    continue;
                };
                let Ok(mat) = crate::mat::ScsMaterial::parse_bytes(&mat_bytes) else {
                    continue;
                };
                for slot in &mat.textures {
                    let tobj_path = slot.resolved_source(&format!("/{full_mat}"));
                    let trimmed = tobj_path.trim_start_matches('/');
                    let Ok(Some(tobj_bytes)) = vfs.read_file(trimmed) else {
                        continue;
                    };
                    let tobj = TobjAsset::parse(&tobj_bytes)
                        .unwrap_or_else(|e| panic!("failed to parse {tobj_path}: {e}"));
                    assert!(
                        !tobj.texture_paths.is_empty(),
                        "{tobj_path} had no texture paths"
                    );
                    if parsed_count < 5 {
                        println!(
                            "TOBJ {tobj_path} -> {:?} (cube={}, u={:?}, v={:?}, nomips={}, noaniso={}, srgb={})",
                            tobj.texture_paths,
                            tobj.is_cube,
                            tobj.addr_u,
                            tobj.addr_v,
                            tobj.no_mipmaps,
                            tobj.no_anisotropic,
                            tobj.color_space_srgb
                        );
                    }
                    parsed_count += 1;
                    if parsed_count >= 25 {
                        break;
                    }
                }
                if parsed_count >= 25 {
                    break;
                }
            }
            if parsed_count >= 25 {
                break;
            }
        }
        println!("Live ETS2 .tobj verification: parsed {parsed_count} .tobj assets");
        assert!(parsed_count >= 5, "expected at least 5 live .tobj files");
    }
}
