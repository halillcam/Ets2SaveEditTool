//! Native Rust SCS `.pmd` (Prism Model Descriptor) v4 binary parser.

use crate::pmg::decode_scs_token;
use crate::ModelError;

/// Supported `.pmd` format version.
pub const PMD_VERSION_4: u32 = 4;

/// Size of the fixed `.pmd` v4 header in bytes (16 x `u32`).
const PMD_HEADER_SIZE: usize = 64;

/// Attribute slice bounds for a single model part inside `PmdModel::attribs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PmdPartAttribs {
    /// Inclusive start index into `PmdModel::attribs`.
    pub from: u32,
    /// Exclusive end index into `PmdModel::attribs`.
    pub to: u32,
}

/// A single part attribute entry (commonly `"visible"` with `value_type == 0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PmdAttrib {
    /// Decoded SCS base-38 token name (e.g. `"visible"`).
    pub name: String,
    /// Raw SCS attribute type (`0` = int/bool).
    pub value_type: i32,
    /// Byte offset inside each variant's attribute value block.
    pub offset: i32,
}

/// Parsed SCS `.pmd` v4 model descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PmdModel {
    pub version: u32,
    pub material_count: usize,
    pub piece_count: usize,
    /// Decoded look names (e.g. `["default"]`, `["acme", "eurogoodies", ...]`).
    pub looks: Vec<String>,
    /// Decoded variant names (e.g. `["default"]`, `["chs_4x2", "chs_6x2", ...]`).
    pub variants: Vec<String>,
    /// Per-part slice indices into `attribs`.
    pub part_attribs: Vec<PmdPartAttribs>,
    /// Flattened attribute descriptors referenced by `part_attribs`.
    pub attribs: Vec<PmdAttrib>,
    /// Material paths indexed as `look_materials[look_idx][material_idx]`.
    pub look_materials: Vec<Vec<String>>,
    /// Convenience list of material paths for look 0 (empty if `looks` is empty).
    pub material_paths: Vec<String>,
    /// Per-variant part visibility mask indexed as `variant_part_visibility[variant_idx][part_idx]`.
    pub variant_part_visibility: Vec<Vec<bool>>,
}

impl PmdModel {
    /// Parses a binary `.pmd` v4 buffer.
    pub fn parse(bytes: &[u8]) -> Result<Self, ModelError> {
        if bytes.len() < PMD_HEADER_SIZE {
            return Err(ModelError::InvalidFormat {
                format: "PMD",
                reason: format!(
                    "header too short ({} bytes, need at least {PMD_HEADER_SIZE})",
                    bytes.len()
                ),
            });
        }

        let version = read_u32(bytes, 0x00)?;
        if version != PMD_VERSION_4 {
            return Err(ModelError::UnsupportedVersion {
                format: "PMD",
                version,
            });
        }

        let material_count = read_u32(bytes, 0x04)? as usize;
        let look_count = read_u32(bytes, 0x08)? as usize;
        let piece_count = read_u32(bytes, 0x0C)? as usize;
        let variant_count = read_u32(bytes, 0x10)? as usize;
        let part_count = read_u32(bytes, 0x14)? as usize;
        let attribs_count = read_u32(bytes, 0x18)? as usize;
        let attribs_values_size = read_u32(bytes, 0x1C)? as usize;
        let material_block_size = read_u32(bytes, 0x20)? as usize;

        let look_offset = read_u32(bytes, 0x24)? as usize;
        let variant_offset = read_u32(bytes, 0x28)? as usize;
        let part_attribs_offset = read_u32(bytes, 0x2C)? as usize;
        let attribs_value_offset = read_u32(bytes, 0x30)? as usize;
        let attribs_offset = read_u32(bytes, 0x34)? as usize;
        let material_offset = read_u32(bytes, 0x38)? as usize;
        let material_data_offset = read_u32(bytes, 0x3C)? as usize;

        // Parse look tokens.
        let mut looks = Vec::with_capacity(look_count);
        for i in 0..look_count {
            let tok = read_u64(bytes, look_offset.saturating_add(i * 8))?;
            looks.push(decode_scs_token(tok));
        }

        // Parse variant tokens.
        let mut variants = Vec::with_capacity(variant_count);
        for i in 0..variant_count {
            let tok = read_u64(bytes, variant_offset.saturating_add(i * 8))?;
            variants.push(decode_scs_token(tok));
        }

        // Parse per-part attribute ranges.
        let mut part_attribs = Vec::with_capacity(part_count);
        for i in 0..part_count {
            let off = part_attribs_offset.saturating_add(i * 8);
            let from = read_u32(bytes, off)?;
            let to = read_u32(bytes, off + 4)?;
            part_attribs.push(PmdPartAttribs { from, to });
        }

        // Parse attribute descriptors (16 bytes each).
        let mut attribs = Vec::with_capacity(attribs_count);
        for i in 0..attribs_count {
            let off = attribs_offset.saturating_add(i * 16);
            let name_tok = read_u64(bytes, off)?;
            let value_type = read_i32(bytes, off + 8)?;
            let val_offset = read_i32(bytes, off + 12)?;
            attribs.push(PmdAttrib {
                name: decode_scs_token(name_tok),
                value_type,
                offset: val_offset,
            });
        }

        // Parse per-variant part visibility from the attribute value pool.
        // In SCS PMD v4, `attribs_values_size` (0x1C) is the byte size of ONE variant's
        // attribute block; the pool holds `variant_count * attribs_values_size` bytes.
        let total_values_size = if variant_count > 0
            && material_offset > attribs_value_offset
            && material_offset - attribs_value_offset >= attribs_values_size.saturating_mul(variant_count)
        {
            attribs_values_size.saturating_mul(variant_count)
        } else {
            attribs_values_size
        };
        let values_end = attribs_value_offset
            .checked_add(total_values_size)
            .ok_or_else(|| ModelError::InvalidFormat {
                format: "PMD",
                reason: "attribute value block offset overflow".to_owned(),
            })?;
        if values_end > bytes.len() {
            return Err(ModelError::InvalidFormat {
                format: "PMD",
                reason: format!(
                    "attribute value block {attribs_value_offset}..{values_end} exceeds file length {}",
                    bytes.len()
                ),
            });
        }
        let values_block = &bytes[attribs_value_offset..values_end];
        let stride_per_variant = if variant_count > 0 {
            total_values_size / variant_count
        } else {
            0
        };

        let mut variant_part_visibility = Vec::with_capacity(variant_count);
        for v_idx in 0..variant_count {
            let v_base = v_idx.saturating_mul(stride_per_variant);
            let mut part_vis = Vec::with_capacity(part_count);
            for pa in &part_attribs {
                let mut visible = true;
                let from = pa.from as usize;
                let to = (pa.to as usize).min(attribs.len());
                if from < to {
                    for attr in &attribs[from..to] {
                        if attr.name == "visible" && attr.value_type == 0 && attr.offset >= 0 {
                            let val_pos = v_base.saturating_add(attr.offset as usize);
                            if val_pos + 4 <= values_block.len() {
                                let v = i32::from_le_bytes([
                                    values_block[val_pos],
                                    values_block[val_pos + 1],
                                    values_block[val_pos + 2],
                                    values_block[val_pos + 3],
                                ]);
                                visible = v != 0;
                            }
                        }
                    }
                }
                part_vis.push(visible);
            }
            variant_part_visibility.push(part_vis);
        }

        // Validate material data block bounds.
        let mat_data_end = material_data_offset
            .checked_add(material_block_size)
            .ok_or_else(|| ModelError::InvalidFormat {
                format: "PMD",
                reason: "material data block offset overflow".to_owned(),
            })?;
        if mat_data_end > bytes.len() {
            return Err(ModelError::InvalidFormat {
                format: "PMD",
                reason: format!(
                    "material data block {material_data_offset}..{mat_data_end} exceeds file length {}",
                    bytes.len()
                ),
            });
        }

        // Parse material path lookup table: look_count * material_count u32 absolute offsets.
        let mut look_materials = Vec::with_capacity(look_count);
        for l_idx in 0..look_count {
            let mut mats = Vec::with_capacity(material_count);
            for m_idx in 0..material_count {
                let entry_off = material_offset.saturating_add((l_idx * material_count + m_idx) * 4);
                let str_off = read_u32(bytes, entry_off)? as usize;
                let path = read_c_string(bytes, str_off)?;
                mats.push(path);
            }
            look_materials.push(mats);
        }

        let material_paths = look_materials.first().cloned().unwrap_or_default();

        Ok(Self {
            version,
            material_count,
            piece_count,
            looks,
            variants,
            part_attribs,
            attribs,
            look_materials,
            material_paths,
            variant_part_visibility,
        })
    }

    /// Finds the index of a look by name (case-insensitive).
    pub fn find_look_index(&self, name: &str) -> Option<usize> {
        self.looks
            .iter()
            .position(|l| l.eq_ignore_ascii_case(name))
    }

    /// Finds the index of a variant by name (case-insensitive).
    pub fn find_variant_index(&self, name: &str) -> Option<usize> {
        self.variants
            .iter()
            .position(|v| v.eq_ignore_ascii_case(name))
    }

    /// Returns the material path slice for the requested look name, falling back to look 0.
    pub fn materials_for_look(&self, look_name: Option<&str>) -> &[String] {
        let idx = look_name
            .and_then(|n| self.find_look_index(n))
            .unwrap_or(0);
        self.look_materials
            .get(idx)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Returns the per-part visibility mask for the requested variant name, falling back to variant 0.
    pub fn visible_parts_for_variant(&self, variant_name: Option<&str>) -> &[bool] {
        let idx = variant_name
            .and_then(|n| self.find_variant_index(n))
            .unwrap_or(0);
        self.variant_part_visibility
            .get(idx)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, ModelError> {
    let s = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| ModelError::InvalidFormat {
            format: "PMD",
            reason: format!("unexpected EOF reading u32 at offset {offset}"),
        })?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_i32(bytes: &[u8], offset: usize) -> Result<i32, ModelError> {
    Ok(read_u32(bytes, offset)? as i32)
}

fn read_u64(bytes: &[u8], offset: usize) -> Result<u64, ModelError> {
    let s = bytes
        .get(offset..offset + 8)
        .ok_or_else(|| ModelError::InvalidFormat {
            format: "PMD",
            reason: format!("unexpected EOF reading u64 at offset {offset}"),
        })?;
    Ok(u64::from_le_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn read_c_string(bytes: &[u8], offset: usize) -> Result<String, ModelError> {
    if offset >= bytes.len() {
        return Err(ModelError::InvalidFormat {
            format: "PMD",
            reason: format!("string offset {offset} out of bounds (len={})", bytes.len()),
        });
    }
    let slice = &bytes[offset..];
    let nul_pos = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    Ok(String::from_utf8_lossy(&slice[..nul_pos]).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pmg::encode_scs_token;

    fn build_synthetic_pmd(
        looks: &[&str],
        variants: &[&str],
        parts_vis: &[&[bool]],
        look_mats: &[&[&str]],
    ) -> Vec<u8> {
        let look_count = looks.len();
        let variant_count = variants.len();
        let part_count = parts_vis.first().map(|v| v.len()).unwrap_or(0);
        let mat_count = look_mats.first().map(|v| v.len()).unwrap_or(0);

        let mut buf = vec![0u8; PMD_HEADER_SIZE];
        let look_offset = buf.len() as u32;
        for &l in looks {
            buf.extend_from_slice(&encode_scs_token(l).to_le_bytes());
        }

        let variant_offset = buf.len() as u32;
        for &v in variants {
            buf.extend_from_slice(&encode_scs_token(v).to_le_bytes());
        }

        let part_attribs_offset = buf.len() as u32;
        for p in 0..part_count {
            buf.extend_from_slice(&(p as u32).to_le_bytes());
            buf.extend_from_slice(&((p + 1) as u32).to_le_bytes());
        }

        let attribs_offset = buf.len() as u32;
        let vis_tok = encode_scs_token("visible");
        for p in 0..part_count {
            buf.extend_from_slice(&vis_tok.to_le_bytes());
            buf.extend_from_slice(&0i32.to_le_bytes());
            buf.extend_from_slice(&((p * 4) as i32).to_le_bytes());
        }

        let attribs_value_offset = buf.len() as u32;
        for v_row in parts_vis {
            for &vis in *v_row {
                buf.extend_from_slice(&(if vis { 1i32 } else { 0i32 }).to_le_bytes());
            }
        }
        let attribs_values_size = (part_count * 4) as u32;

        let material_offset = buf.len() as u32;
        let mat_table_bytes = look_count * mat_count * 4;
        buf.resize(buf.len() + mat_table_bytes, 0);

        let material_data_offset = buf.len() as u32;
        for (l_idx, mats) in look_mats.iter().enumerate() {
            for (m_idx, &mat) in mats.iter().enumerate() {
                let str_off = buf.len() as u32;
                buf.extend_from_slice(mat.as_bytes());
                buf.push(0);
                let slot = (material_offset as usize) + (l_idx * mat_count + m_idx) * 4;
                buf[slot..slot + 4].copy_from_slice(&str_off.to_le_bytes());
            }
        }
        let material_block_size = (buf.len() as u32) - material_data_offset;

        let write_u32 = |b: &mut [u8], off: usize, v: u32| {
            b[off..off + 4].copy_from_slice(&v.to_le_bytes());
        };
        write_u32(&mut buf, 0x00, PMD_VERSION_4);
        write_u32(&mut buf, 0x04, mat_count as u32);
        write_u32(&mut buf, 0x08, look_count as u32);
        write_u32(&mut buf, 0x0C, part_count as u32);
        write_u32(&mut buf, 0x10, variant_count as u32);
        write_u32(&mut buf, 0x14, part_count as u32);
        write_u32(&mut buf, 0x18, part_count as u32);
        write_u32(&mut buf, 0x1C, attribs_values_size);
        write_u32(&mut buf, 0x20, material_block_size);
        write_u32(&mut buf, 0x24, look_offset);
        write_u32(&mut buf, 0x28, variant_offset);
        write_u32(&mut buf, 0x2C, part_attribs_offset);
        write_u32(&mut buf, 0x30, attribs_value_offset);
        write_u32(&mut buf, 0x34, attribs_offset);
        write_u32(&mut buf, 0x38, material_offset);
        write_u32(&mut buf, 0x3C, material_data_offset);
        buf
    }

    #[test]
    fn parses_synthetic_pmd_v4_multi_look_and_variant() {
        let raw = build_synthetic_pmd(
            &["default", "paint"],
            &["chs_4x2", "chs_6x2"],
            &[&[true, false], &[false, true]],
            &[
                &["/automat/aa/mat0.mat", "/automat/bb/mat1.mat"],
                &["/automat/cc/mat2.mat", "/automat/dd/mat3.mat"],
            ],
        );

        let pmd = PmdModel::parse(&raw).expect("parse synthetic PMD");
        assert_eq!(pmd.version, 4);
        assert_eq!(pmd.looks, vec!["default", "paint"]);
        assert_eq!(pmd.variants, vec!["chs_4x2", "chs_6x2"]);
        assert_eq!(
            pmd.materials_for_look(Some("paint")),
            &["/automat/cc/mat2.mat", "/automat/dd/mat3.mat"]
        );
        assert_eq!(pmd.visible_parts_for_variant(Some("chs_4x2")), &[true, false]);
        assert_eq!(pmd.visible_parts_for_variant(Some("chs_6x2")), &[false, true]);
    }

    #[test]
    fn rejects_unsupported_pmd_version_and_truncated_input() {
        assert!(matches!(
            PmdModel::parse(&[0u8; 16]),
            Err(ModelError::InvalidFormat { format: "PMD", .. })
        ));
        let mut bad_ver = vec![0u8; PMD_HEADER_SIZE];
        bad_ver[0..4].copy_from_slice(&99u32.to_le_bytes());
        assert!(matches!(
            PmdModel::parse(&bad_ver),
            Err(ModelError::UnsupportedVersion {
                format: "PMD",
                version: 99
            })
        ));
    }

    #[test]
    #[ignore = "requires local ETS2 installation"]
    fn live_ets2_parses_real_pmd_models() {
        let install = scs_archive::detect_ets2_installation().expect("detect ETS2");
        let mut vfs = scs_archive::ScsVfs::from_installation_lazy(&install);

        // Resolve real model paths from def files (Volvo FH4 chassis/cabin, DAF b_grill, smalllight7).
        let mut model_paths: Vec<String> = vec![
            "/vehicle/truck/upgrade/windowtrim/daf_xf_euro6/windowtrim_01.pmd".to_owned(),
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
                                    if candidate.ends_with(".pmd")
                                        && !model_paths.iter().any(|p| p == candidate)
                                    {
                                        model_paths.push(candidate.to_owned());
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

        let mut parsed = 0usize;
        for path in &model_paths {
            if let Some(bytes) = vfs.read_file(path).expect("read pmd") {
                let pmd = PmdModel::parse(&bytes)
                    .unwrap_or_else(|e| panic!("failed to parse {path}: {e}"));
                assert_eq!(pmd.version, 4);
                assert!(!pmd.material_paths.is_empty());
                assert!(!pmd.variants.is_empty());
                println!(
                    "PMD {path}: looks={:?} variants={} parts={} mats={}",
                    pmd.looks,
                    pmd.variants.len(),
                    pmd.part_attribs.len(),
                    pmd.material_count
                );
                parsed += 1;
            }
        }
        assert!(parsed >= 3, "expected at least 3 live PMD models parsed, got {parsed}");
    }
}
