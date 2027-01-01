//! Native Rust SCS `.pmg` (Prism Model Geometry) v0x14 / v0x15 binary parser
//! and 63-bit SCS base-38 token codec.

use glam::{Quat, Vec2, Vec3, Vec4};

use crate::ModelError;

/// PMG format version 0x14 (ETS2 1.35–1.49).
pub const PMG_VERSION_14: u8 = 0x14;
/// PMG format version 0x15 (ETS2 1.50+).
pub const PMG_VERSION_15: u8 = 0x15;

const PMG_SIGNATURE: &[u8; 3] = b"gmP";
const PMG_HEADER_SIZE: usize = 0x70; // 112 bytes
const PMG_PART_SIZE: usize = 24;
const PMG_LOCATOR_SIZE: usize = 44;
const PMG_PIECE_SIZE: usize = 100;

/// SCS base-38 token alphabet (1-indexed: `1..=37`, `0` = terminator).
const SCS_TOKEN_ALPHABET: &[u8; 38] = b"\00123456789abcdefghijklmnopqrstuvwxyz_";

/// Decodes a 63-bit SCS base-38 token into its lowercase ASCII identifier (up to 12 chars).
pub fn decode_scs_token(mut token: u64) -> String {
    let mut out = String::with_capacity(12);
    while token != 0 {
        let idx = (token % 38) as usize;
        token /= 38;
        let ch = SCS_TOKEN_ALPHABET[idx];
        if ch != 0 {
            out.push(ch as char);
        }
    }
    out
}

/// Encodes an ASCII identifier (up to 12 chars from `0-9`, `a-z`, `_`) into a 63-bit SCS token.
pub fn encode_scs_token(name: &str) -> u64 {
    let mut token = 0u64;
    let mut mult = 1u64;
    for byte in name.bytes().take(12) {
        let lower = byte.to_ascii_lowercase();
        let val: u64 = match lower {
            b'0'..=b'9' => (lower - b'0') as u64 + 1,
            b'a'..=b'z' => (lower - b'a') as u64 + 11,
            b'_' => 37,
            _ => 0,
        };
        token = token.saturating_add(val.saturating_mul(mult));
        mult = mult.saturating_mul(38);
    }
    token
}

/// Named part group inside a `.pmg` geometry file (maps pieces and locators to PMD variant masks).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PmgPart {
    pub name: String,
    pub piece_count: usize,
    pub piece_index: usize,
    pub locator_count: usize,
    pub locator_index: usize,
}

/// 3D attachment locator inside a `.pmg` file (e.g. `b_grill`, `cabin`, `slot_0`, `wheel_f_0`).
#[derive(Debug, Clone, PartialEq)]
pub struct PmgLocator {
    pub name: String,
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: f32,
    /// Index of the owning `PmgPart`, if this locator belongs to a part.
    pub part_index: Option<usize>,
    /// Optional hookup string from the PMG string pool (if `name_block_offset >= 0`).
    pub hookup: Option<String>,
}

/// Single renderable mesh piece inside a `.pmg` file.
#[derive(Debug, Clone, PartialEq)]
pub struct PmgPiece {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub tangents: Vec<Vec4>,
    /// UV coordinate channels (`uv_sets[channel][vertex]`).
    pub uv_sets: Vec<Vec<Vec2>>,
    /// Per-vertex RGBA8 colors (`[r, g, b, a]`), empty if not present.
    pub colors: Vec<[u8; 4]>,
    /// Triangle list indices (`indices.len() == edges`).
    pub indices: Vec<u16>,
    /// Index into `PmdModel::look_materials[look_idx]`.
    pub material_index: usize,
    /// Index into `PmgModel::parts` (and `PmdModel::variant_part_visibility[variant_idx]`).
    pub part_index: usize,
    pub uv_mask: u32,
    pub bbox_min: Vec3,
    pub bbox_max: Vec3,
}

/// Parsed SCS `.pmg` v0x14 / v0x15 geometry model.
#[derive(Debug, Clone, PartialEq)]
pub struct PmgModel {
    pub version: u8,
    pub pieces: Vec<PmgPiece>,
    pub parts: Vec<PmgPart>,
    pub locators: Vec<PmgLocator>,
    pub bbox_min: Vec3,
    pub bbox_max: Vec3,
    pub bbox_center: Vec3,
    pub bbox_diagonal: f32,
}

impl PmgModel {
    /// Parses a binary `.pmg` v0x14 or v0x15 buffer.
    pub fn parse(bytes: &[u8]) -> Result<Self, ModelError> {
        if bytes.len() < PMG_HEADER_SIZE {
            return Err(ModelError::InvalidFormat {
                format: "PMG",
                reason: format!(
                    "header too short ({} bytes, need at least {PMG_HEADER_SIZE})",
                    bytes.len()
                ),
            });
        }

        let version = bytes[0];
        if &bytes[1..4] != PMG_SIGNATURE {
            return Err(ModelError::InvalidFormat {
                format: "PMG",
                reason: format!(
                    "invalid PMG signature {:02X} {:02X} {:02X}",
                    bytes[1], bytes[2], bytes[3]
                ),
            });
        }
        if version != PMG_VERSION_14 && version != PMG_VERSION_15 {
            return Err(ModelError::UnsupportedVersion {
                format: "PMG",
                version: version as u32,
            });
        }

        let piece_count = read_nonneg_i32(bytes, 0x04, "piece_count")?;
        let part_count = read_nonneg_i32(bytes, 0x08, "part_count")?;
        let _bone_count = read_nonneg_i32(bytes, 0x0C, "bone_count")?;
        let _weight_width = read_nonneg_i32(bytes, 0x10, "weight_width")?;
        let locator_count = read_nonneg_i32(bytes, 0x14, "locator_count")?;
        // 0x18..0x20: skeleton_hash (u64)

        let bbox_center = read_vec3(bytes, 0x20)?;
        let bbox_diagonal = read_f32(bytes, 0x2C)?;
        let bbox_min = read_vec3(bytes, 0x30)?;
        let bbox_max = read_vec3(bytes, 0x3C)?;

        let _bone_offset = read_nonneg_i32(bytes, 0x48, "bone_offset")?;
        let part_offset = read_nonneg_i32(bytes, 0x4C, "part_offset")?;
        let locator_offset = read_nonneg_i32(bytes, 0x50, "locator_offset")?;
        let piece_offset = read_nonneg_i32(bytes, 0x54, "piece_offset")?;
        let string_pool_offset = read_nonneg_i32(bytes, 0x58, "string_pool_offset")?;
        let string_pool_size = read_nonneg_i32(bytes, 0x5C, "string_pool_size")?;
        let vert_pool_offset = read_nonneg_i32(bytes, 0x60, "vert_pool_offset")?;
        let vert_pool_size = read_nonneg_i32(bytes, 0x64, "vert_pool_size")?;
        let index_pool_offset = read_nonneg_i32(bytes, 0x68, "index_pool_offset")?;
        let index_pool_size = read_nonneg_i32(bytes, 0x6C, "index_pool_size")?;

        let string_pool = slice_checked(bytes, string_pool_offset, string_pool_size, "string_pool")?;
        let _vert_pool = slice_checked(bytes, vert_pool_offset, vert_pool_size, "vert_pool")?;
        let _index_pool = slice_checked(bytes, index_pool_offset, index_pool_size, "index_pool")?;

        // 1. Parse parts.
        let mut parts = Vec::with_capacity(part_count);
        let mut piece_to_part = vec![0usize; piece_count];
        let mut locator_to_part: Vec<Option<usize>> = vec![None; locator_count];

        for p_idx in 0..part_count {
            let off = part_offset.saturating_add(p_idx * PMG_PART_SIZE);
            let name = decode_scs_token(read_u64(bytes, off)?);
            let p_piece_count = read_nonneg_i32(bytes, off + 8, "part.piece_count")?;
            let p_piece_index = read_nonneg_i32(bytes, off + 12, "part.piece_index")?;
            let p_loc_count = read_nonneg_i32(bytes, off + 16, "part.locator_count")?;
            let p_loc_index = read_nonneg_i32(bytes, off + 20, "part.locator_index")?;

            for i in 0..p_piece_count {
                if let Some(slot) = piece_to_part.get_mut(p_piece_index + i) {
                    *slot = p_idx;
                }
            }
            for i in 0..p_loc_count {
                if let Some(slot) = locator_to_part.get_mut(p_loc_index + i) {
                    *slot = Some(p_idx);
                }
            }

            parts.push(PmgPart {
                name,
                piece_count: p_piece_count,
                piece_index: p_piece_index,
                locator_count: p_loc_count,
                locator_index: p_loc_index,
            });
        }

        // 2. Parse locators.
        let mut locators = Vec::with_capacity(locator_count);
        for l_idx in 0..locator_count {
            let off = locator_offset.saturating_add(l_idx * PMG_LOCATOR_SIZE);
            let name = decode_scs_token(read_u64(bytes, off)?);
            let position = read_vec3(bytes, off + 8)?;
            let scale = read_f32(bytes, off + 20)?;
            // SCS PMG stores quaternions in `[w, x, y, z]` order.
            let qw = read_f32(bytes, off + 24)?;
            let qx = read_f32(bytes, off + 28)?;
            let qy = read_f32(bytes, off + 32)?;
            let qz = read_f32(bytes, off + 36)?;
            let rotation = Quat::from_xyzw(qx, qy, qz, qw);
            let name_block_offset = read_i32(bytes, off + 40)?;
            let hookup = if name_block_offset >= 0 && (name_block_offset as usize) < string_pool.len() {
                let s = read_c_string(string_pool, name_block_offset as usize);
                if s.is_empty() { None } else { Some(s) }
            } else {
                None
            };

            locators.push(PmgLocator {
                name,
                position,
                rotation,
                scale,
                part_index: locator_to_part.get(l_idx).copied().flatten(),
                hookup,
            });
        }

        // 3. Parse pieces.
        let mut pieces = Vec::with_capacity(piece_count);
        for i in 0..piece_count {
            let off = piece_offset.saturating_add(i * PMG_PIECE_SIZE);
            let edges = read_nonneg_i32(bytes, off + 0x00, "piece.edges")?;
            let verts = read_nonneg_i32(bytes, off + 0x04, "piece.verts")?;
            let uv_mask = read_u32(bytes, off + 0x08)?;
            let uv_channels = read_nonneg_i32(bytes, off + 0x0C, "piece.uv_channels")?;
            let material_index = read_nonneg_i32(bytes, off + 0x10, "piece.material")?;
            // 0x14..0x20: bb_center, 0x20..0x24: bb_diagonal
            let p_bb_min = read_vec3(bytes, off + 0x24)?;
            let p_bb_max = read_vec3(bytes, off + 0x30)?;

            // In PMG v0x15, `+0x3C` is the interleaved vertex stride in bytes and `+0x40..+0x60`
            // are absolute file offsets of each attribute for vertex 0.
            // In PMG v0x14, attributes are planar (non-interleaved) arrays at `+0x40..+0x60`.
            let interleaved_stride = if version == PMG_VERSION_15 {
                let s = read_nonneg_i32(bytes, off + 0x3C, "piece.vert_stride")?;
                Some(s)
            } else {
                None
            };

            let pos_off = read_i32(bytes, off + 0x40)?;
            let norm_off = read_i32(bytes, off + 0x44)?;
            let uv_off = read_i32(bytes, off + 0x48)?;
            let rgba_off = read_i32(bytes, off + 0x4C)?;
            let _rgba2_off = read_i32(bytes, off + 0x50)?;
            let tang_off = read_i32(bytes, off + 0x54)?;
            let _bone_idx_off = read_i32(bytes, off + 0x58)?;
            let _bone_w_off = read_i32(bytes, off + 0x5C)?;
            let idx_off = read_i32(bytes, off + 0x60)?;

            let mut positions = Vec::with_capacity(verts);
            if pos_off >= 0 {
                let base = pos_off as usize;
                let step = interleaved_stride.unwrap_or(12);
                for v in 0..verts {
                    positions.push(read_vec3(bytes, base.saturating_add(v * step))?);
                }
            }

            let mut normals = Vec::with_capacity(if norm_off >= 0 { verts } else { 0 });
            if norm_off >= 0 {
                let base = norm_off as usize;
                let step = interleaved_stride.unwrap_or(12);
                for v in 0..verts {
                    normals.push(read_vec3(bytes, base.saturating_add(v * step))?);
                }
            }

            let mut tangents = Vec::with_capacity(if tang_off >= 0 { verts } else { 0 });
            if tang_off >= 0 {
                let base = tang_off as usize;
                let step = interleaved_stride.unwrap_or(16);
                for v in 0..verts {
                    let o = base.saturating_add(v * step);
                    tangents.push(Vec4::new(
                        read_f32(bytes, o)?,
                        read_f32(bytes, o + 4)?,
                        read_f32(bytes, o + 8)?,
                        read_f32(bytes, o + 12)?,
                    ));
                }
            }

            let mut uv_sets = Vec::with_capacity(if uv_off >= 0 { uv_channels } else { 0 });
            if uv_off >= 0 && uv_channels > 0 {
                let base = uv_off as usize;
                if let Some(stride) = interleaved_stride {
                    for ch in 0..uv_channels {
                        let mut uvs = Vec::with_capacity(verts);
                        for v in 0..verts {
                            let o = base.saturating_add(v * stride).saturating_add(ch * 8);
                            uvs.push(Vec2::new(read_f32(bytes, o)?, read_f32(bytes, o + 4)?));
                        }
                        uv_sets.push(uvs);
                    }
                } else {
                    for ch in 0..uv_channels {
                        let ch_base = base.saturating_add(ch.saturating_mul(verts).saturating_mul(8));
                        let mut uvs = Vec::with_capacity(verts);
                        for v in 0..verts {
                            let o = ch_base.saturating_add(v * 8);
                            uvs.push(Vec2::new(read_f32(bytes, o)?, read_f32(bytes, o + 4)?));
                        }
                        uv_sets.push(uvs);
                    }
                }
            }

            let mut colors = Vec::with_capacity(if rgba_off >= 0 { verts } else { 0 });
            if rgba_off >= 0 {
                let base = rgba_off as usize;
                let step = interleaved_stride.unwrap_or(4);
                for v in 0..verts {
                    let o = base.saturating_add(v * step);
                    let s = bytes
                        .get(o..o + 4)
                        .ok_or_else(|| ModelError::InvalidFormat {
                            format: "PMG",
                            reason: format!("vertex color out of bounds at offset {o}"),
                        })?;
                    colors.push([s[0], s[1], s[2], s[3]]);
                }
            }

            let mut indices = Vec::with_capacity(edges);
            if idx_off >= 0 && edges > 0 {
                let base = idx_off as usize;
                for e in 0..edges {
                    indices.push(read_u16(bytes, base.saturating_add(e * 2))?);
                }
            }

            pieces.push(PmgPiece {
                positions,
                normals,
                tangents,
                uv_sets,
                colors,
                indices,
                material_index,
                part_index: piece_to_part.get(i).copied().unwrap_or(0),
                uv_mask,
                bbox_min: p_bb_min,
                bbox_max: p_bb_max,
            });
        }

        Ok(Self {
            version,
            pieces,
            parts,
            locators,
            bbox_min,
            bbox_max,
            bbox_center,
            bbox_diagonal,
        })
    }

    /// Finds the first locator matching `name` (case-insensitive).
    pub fn find_locator(&self, name: &str) -> Option<&PmgLocator> {
        self.locators
            .iter()
            .find(|loc| loc.name.eq_ignore_ascii_case(name))
    }

    /// Returns all locators matching `name` (case-insensitive), optionally filtered by visible parts.
    pub fn find_locators_visible<'a>(
        &'a self,
        name: &str,
        part_visibility: Option<&[bool]>,
    ) -> Vec<&'a PmgLocator> {
        self.locators
            .iter()
            .filter(|loc| {
                if !loc.name.eq_ignore_ascii_case(name) {
                    return false;
                }
                match (loc.part_index, part_visibility) {
                    (Some(pidx), Some(vis)) => vis.get(pidx).copied().unwrap_or(true),
                    _ => true,
                }
            })
            .collect()
    }
}

fn slice_checked<'a>(
    bytes: &'a [u8],
    offset: usize,
    size: usize,
    name: &str,
) -> Result<&'a [u8], ModelError> {
    let end = offset
        .checked_add(size)
        .ok_or_else(|| ModelError::InvalidFormat {
            format: "PMG",
            reason: format!("{name} offset+size overflow"),
        })?;
    bytes
        .get(offset..end)
        .ok_or_else(|| ModelError::InvalidFormat {
            format: "PMG",
            reason: format!(
                "{name} slice {offset}..{end} exceeds file length {}",
                bytes.len()
            ),
        })
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, ModelError> {
    let s = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| ModelError::InvalidFormat {
            format: "PMG",
            reason: format!("unexpected EOF reading u16 at offset {offset}"),
        })?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, ModelError> {
    let s = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| ModelError::InvalidFormat {
            format: "PMG",
            reason: format!("unexpected EOF reading u32 at offset {offset}"),
        })?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_i32(bytes: &[u8], offset: usize) -> Result<i32, ModelError> {
    Ok(read_u32(bytes, offset)? as i32)
}

fn read_nonneg_i32(bytes: &[u8], offset: usize, field: &str) -> Result<usize, ModelError> {
    let v = read_i32(bytes, offset)?;
    if v < 0 {
        return Err(ModelError::InvalidFormat {
            format: "PMG",
            reason: format!("negative {field} = {v}"),
        });
    }
    Ok(v as usize)
}

fn read_u64(bytes: &[u8], offset: usize) -> Result<u64, ModelError> {
    let s = bytes
        .get(offset..offset + 8)
        .ok_or_else(|| ModelError::InvalidFormat {
            format: "PMG",
            reason: format!("unexpected EOF reading u64 at offset {offset}"),
        })?;
    Ok(u64::from_le_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn read_f32(bytes: &[u8], offset: usize) -> Result<f32, ModelError> {
    Ok(f32::from_bits(read_u32(bytes, offset)?))
}

fn read_vec3(bytes: &[u8], offset: usize) -> Result<Vec3, ModelError> {
    Ok(Vec3::new(
        read_f32(bytes, offset)?,
        read_f32(bytes, offset + 4)?,
        read_f32(bytes, offset + 8)?,
    ))
}

fn read_c_string(pool: &[u8], offset: usize) -> String {
    let slice = &pool[offset..];
    let nul_pos = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..nul_pos]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_synthetic_pmg(version: u8) -> Vec<u8> {
        let mut buf = vec![0u8; PMG_HEADER_SIZE];
        let part_offset = buf.len() as i32;
        // 1 part: "cabin", 1 piece (idx 0), 1 locator (idx 0)
        buf.extend_from_slice(&encode_scs_token("cabin").to_le_bytes());
        buf.extend_from_slice(&1i32.to_le_bytes());
        buf.extend_from_slice(&0i32.to_le_bytes());
        buf.extend_from_slice(&1i32.to_le_bytes());
        buf.extend_from_slice(&0i32.to_le_bytes());

        let locator_offset = buf.len() as i32;
        // 1 locator: "b_grill" at (0, 1.5, -2.0), scale 1.0, identity quat [1, 0, 0, 0]
        buf.extend_from_slice(&encode_scs_token("b_grill").to_le_bytes());
        for f in [0.0f32, 1.5, -2.0, 1.0, 1.0, 0.0, 0.0, 0.0] {
            buf.extend_from_slice(&f.to_le_bytes());
        }
        buf.extend_from_slice(&0i32.to_le_bytes()); // hookup at string_pool[0]

        let piece_offset = buf.len() as i32;
        // 1 piece: 3 indices (1 tri), 3 verts, 1 uv channel, mat 0
        buf.extend_from_slice(&3i32.to_le_bytes()); // 0x00 edges
        buf.extend_from_slice(&3i32.to_le_bytes()); // 0x04 verts
        buf.extend_from_slice(&0xFFFF_FFF0u32.to_le_bytes()); // 0x08 uv_mask
        buf.extend_from_slice(&1i32.to_le_bytes()); // 0x0C uv_channels
        buf.extend_from_slice(&0i32.to_le_bytes()); // 0x10 material
        for f in [0.0f32, 0.5, 0.0, 1.732, -1.0, 0.0, -1.0, 1.0, 1.0, 1.0] {
            buf.extend_from_slice(&f.to_le_bytes());
        }
        // Placeholder offsets (10 x i32 at 0x3C..0x64); patched after pools are written.
        let piece_offsets_pos = buf.len();
        for _ in 0..10 {
            buf.extend_from_slice(&(-1i32).to_le_bytes());
        }

        let string_pool_offset = buf.len() as i32;
        let hookup_str = b"smalllight7.addon_hookup\0";
        buf.extend_from_slice(hookup_str);
        let string_pool_size = hookup_str.len() as i32;

        let vert_pool_offset = buf.len() as i32;
        let positions_data = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let normals_data = [[0.0f32, 0.0, 1.0]; 3];
        let uvs_data = [[0.0f32, 0.0], [1.0, 0.0], [0.0, 1.0]];
        let rgba_data = [[255u8, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]];
        let tang_data = [[1.0f32, 0.0, 0.0, 1.0]; 3];

        let (stride_field, pos_off, norm_off, uv_off, rgba_off, tang_off) =
            if version == PMG_VERSION_15 {
                // Interleaved: pos(12) + norm(12) + rgba(4) + uv(8) + tang(16) = 52 bytes/vert.
                let base = buf.len() as i32;
                for v in 0..3 {
                    for f in positions_data[v] {
                        buf.extend_from_slice(&f.to_le_bytes());
                    }
                    for f in normals_data[v] {
                        buf.extend_from_slice(&f.to_le_bytes());
                    }
                    buf.extend_from_slice(&rgba_data[v]);
                    for f in uvs_data[v] {
                        buf.extend_from_slice(&f.to_le_bytes());
                    }
                    for f in tang_data[v] {
                        buf.extend_from_slice(&f.to_le_bytes());
                    }
                }
                (52i32, base, base + 12, base + 28, base + 24, base + 36)
            } else {
                // Planar (v0x14).
                let p_off = buf.len() as i32;
                for p in positions_data {
                    for f in p {
                        buf.extend_from_slice(&f.to_le_bytes());
                    }
                }
                let n_off = buf.len() as i32;
                for n in normals_data {
                    for f in n {
                        buf.extend_from_slice(&f.to_le_bytes());
                    }
                }
                let u_off = buf.len() as i32;
                for uv in uvs_data {
                    for f in uv {
                        buf.extend_from_slice(&f.to_le_bytes());
                    }
                }
                let c_off = buf.len() as i32;
                for c in rgba_data {
                    buf.extend_from_slice(&c);
                }
                let t_off = buf.len() as i32;
                for t in tang_data {
                    for f in t {
                        buf.extend_from_slice(&f.to_le_bytes());
                    }
                }
                (0i32, p_off, n_off, u_off, c_off, t_off)
            };
        let vert_pool_size = (buf.len() as i32) - vert_pool_offset;

        let index_pool_offset = buf.len() as i32;
        for idx in [0u16, 1, 2] {
            buf.extend_from_slice(&idx.to_le_bytes());
        }
        let index_pool_size = 6i32;

        // Patch piece stride + absolute attribute & index offsets (10 x i32 at 0x3C..0x64).
        let offs = [
            stride_field,
            pos_off,
            norm_off,
            uv_off,
            rgba_off,
            -1,
            tang_off,
            -1,
            -1,
            index_pool_offset,
        ];
        for (i, val) in offs.iter().enumerate() {
            let p = piece_offsets_pos + i * 4;
            buf[p..p + 4].copy_from_slice(&val.to_le_bytes());
        }

        // Fill header
        buf[0] = version;
        buf[1..4].copy_from_slice(PMG_SIGNATURE);
        let write_i32 = |b: &mut [u8], off: usize, v: i32| {
            b[off..off + 4].copy_from_slice(&v.to_le_bytes());
        };
        let write_f32 = |b: &mut [u8], off: usize, v: f32| {
            b[off..off + 4].copy_from_slice(&v.to_le_bytes());
        };
        write_i32(&mut buf, 0x04, 1); // piece_count
        write_i32(&mut buf, 0x08, 1); // part_count
        write_i32(&mut buf, 0x14, 1); // locator_count
        write_f32(&mut buf, 0x30, -1.0);
        write_f32(&mut buf, 0x34, 0.0);
        write_f32(&mut buf, 0x38, -1.0);
        write_f32(&mut buf, 0x3C, 1.0);
        write_f32(&mut buf, 0x40, 1.0);
        write_f32(&mut buf, 0x44, 1.0);
        write_i32(&mut buf, 0x48, part_offset);
        write_i32(&mut buf, 0x4C, part_offset);
        write_i32(&mut buf, 0x50, locator_offset);
        write_i32(&mut buf, 0x54, piece_offset);
        write_i32(&mut buf, 0x58, string_pool_offset);
        write_i32(&mut buf, 0x5C, string_pool_size);
        write_i32(&mut buf, 0x60, vert_pool_offset);
        write_i32(&mut buf, 0x64, vert_pool_size);
        write_i32(&mut buf, 0x68, index_pool_offset);
        write_i32(&mut buf, 0x6C, index_pool_size);
        buf
    }

    #[test]
    fn scs_base38_token_roundtrip_and_known_values() {
        assert_eq!(decode_scs_token(0x0000_0015_73C3_E700), "default");
        assert_eq!(decode_scs_token(0x0000_000A_ED71_B9CE), "visible");
        for name in ["default", "visible", "b_grill", "slot_0", "chs_4x2", "wheel_f_0"] {
            let tok = encode_scs_token(name);
            assert_eq!(decode_scs_token(tok), name);
        }
    }

    #[test]
    fn parses_synthetic_pmg_v14_and_v15() {
        for ver in [PMG_VERSION_14, PMG_VERSION_15] {
            let raw = build_synthetic_pmg(ver);
            let pmg = PmgModel::parse(&raw).expect("parse synthetic PMG");
            assert_eq!(pmg.version, ver);
            assert_eq!(pmg.parts.len(), 1);
            assert_eq!(pmg.parts[0].name, "cabin");
            assert_eq!(pmg.locators.len(), 1);
            assert_eq!(pmg.locators[0].name, "b_grill");
            assert_eq!(pmg.locators[0].position, Vec3::new(0.0, 1.5, -2.0));
            assert_eq!(pmg.locators[0].rotation, Quat::IDENTITY);
            assert_eq!(pmg.locators[0].part_index, Some(0));
            assert_eq!(
                pmg.locators[0].hookup.as_deref(),
                Some("smalllight7.addon_hookup")
            );
            assert_eq!(pmg.pieces.len(), 1);
            assert_eq!(pmg.pieces[0].positions.len(), 3);
            assert_eq!(pmg.pieces[0].normals.len(), 3);
            assert_eq!(pmg.pieces[0].tangents.len(), 3);
            assert_eq!(pmg.pieces[0].uv_sets.len(), 1);
            assert_eq!(pmg.pieces[0].colors.len(), 3);
            assert_eq!(pmg.pieces[0].indices, vec![0, 1, 2]);
        }
    }

    #[test]
    fn rejects_invalid_pmg_signature_and_version() {
        assert!(matches!(
            PmgModel::parse(&[0u8; 32]),
            Err(ModelError::InvalidFormat { format: "PMG", .. })
        ));
        let mut bad_ver = vec![0u8; PMG_HEADER_SIZE];
        bad_ver[0] = 0x10;
        bad_ver[1..4].copy_from_slice(PMG_SIGNATURE);
        assert!(matches!(
            PmgModel::parse(&bad_ver),
            Err(ModelError::UnsupportedVersion {
                format: "PMG",
                version: 0x10
            })
        ));
    }

    #[test]
    #[ignore = "requires local ETS2 installation"]
    fn live_ets2_parses_real_pmg_models_and_locators() {
        let install = scs_archive::detect_ets2_installation().expect("detect ETS2");
        let mut vfs = scs_archive::ScsVfs::from_installation_lazy(&install);

        let mut model_paths: Vec<String> = vec![
            "/vehicle/truck/upgrade/windowtrim/daf_xf_euro6/windowtrim_01.pmg".to_owned(),
        ];

        for def_path in [
            "/def/vehicle/truck/volvo.fh16_2012/chassis/4x2.sii",
            "/def/vehicle/truck/volvo.fh16_2012/cabin/l2h3.sii",
            "/def/vehicle/truck/daf.xf/accessory/b_grill/shape1.sii",
            "/def/vehicle/addon_hookups/smalllight.sui",
        ] {
            if let Ok(Some(bytes)) = vfs.read_file(def_path) {
                if let Ok(text) = String::from_utf8(bytes) {
                    for line in text.lines() {
                        if line.contains(".pmd") {
                            if let Some(start) = line.find('"') {
                                if let Some(end) = line[start + 1..].find('"') {
                                    let candidate = &line[start + 1..start + 1 + end];
                                    if let Some(stem) = candidate.strip_suffix(".pmd") {
                                        let pmg_path = format!("{stem}.pmg");
                                        if !model_paths.iter().any(|p| p == &pmg_path) {
                                            model_paths.push(pmg_path);
                                            if model_paths.len() >= 8 {
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        let mut parsed = 0usize;
        let mut total_locators = 0usize;
        for path in &model_paths {
            if let Some(bytes) = vfs.read_file(path).expect("read pmg") {
                let pmg = PmgModel::parse(&bytes)
                    .unwrap_or_else(|e| panic!("failed to parse {path}: {e}"));
                assert!(pmg.version == PMG_VERSION_14 || pmg.version == PMG_VERSION_15);
                assert!(!pmg.pieces.is_empty());
                assert!(!pmg.parts.is_empty());
                for piece in &pmg.pieces {
                    assert!(!piece.positions.is_empty());
                    assert_eq!(piece.indices.len() % 3, 0);
                    let max_idx = piece.indices.iter().copied().max().unwrap_or(0) as usize;
                    assert!(
                        max_idx < piece.positions.len(),
                        "index {max_idx} out of bounds for {} verts in {path}",
                        piece.positions.len()
                    );
                    for pos in &piece.positions {
                        assert!(pos.is_finite(), "non-finite vertex in {path}");
                        assert!(
                            pos.x >= piece.bbox_min.x - 0.05
                                && pos.x <= piece.bbox_max.x + 0.05
                                && pos.y >= piece.bbox_min.y - 0.05
                                && pos.y <= piece.bbox_max.y + 0.05
                                && pos.z >= piece.bbox_min.z - 0.05
                                && pos.z <= piece.bbox_max.z + 0.05,
                            "vertex {pos:?} outside piece bbox {:?}..{:?} in {path}",
                            piece.bbox_min,
                            piece.bbox_max
                        );
                    }
                }
                total_locators += pmg.locators.len();
                let loc_sample: Vec<&str> =
                    pmg.locators.iter().take(6).map(|l| l.name.as_str()).collect();
                println!(
                    "PMG {path}: v0x{:02X} parts={} pieces={} locators={} sample_locs={:?}",
                    pmg.version,
                    pmg.parts.len(),
                    pmg.pieces.len(),
                    pmg.locators.len(),
                    loc_sample
                );
                if let Some(first_loc) = pmg.locators.first() {
                    println!(
                        "  first locator '{}': pos={:?} rot={:?} scale={} part={:?}",
                        first_loc.name,
                        first_loc.position,
                        first_loc.rotation,
                        first_loc.scale,
                        first_loc.part_index
                    );
                    assert!(
                        (first_loc.rotation.length() - 1.0).abs() < 0.05,
                        "locator rotation quaternion not unit length: {:?}",
                        first_loc.rotation
                    );
                }
                parsed += 1;
            }
        }
        assert!(parsed >= 3, "expected at least 3 live PMG models parsed, got {parsed}");
        assert!(total_locators > 0, "expected real locators in live ETS2 PMG models");
    }
}
