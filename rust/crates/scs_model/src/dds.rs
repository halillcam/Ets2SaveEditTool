//! DDS (DX9 + DX10) compressed and uncompressed GPU texture parser.
//!
//! Minimum-RAM rule: BC1..BC7 block-compressed textures are NEVER decompressed to RGBA8
//! on the CPU. Their mipmap payloads are kept as tightly packed GPU-ready block slices.

use crate::ModelError;

const DDS_MAGIC: u32 = 0x2053_4444; // "DDS "
const DDS_HEADER_SIZE: usize = 124;
const DDS_MIN_FILE_SIZE: usize = 4 + DDS_HEADER_SIZE;
const DX10_HEADER_SIZE: usize = 20;

const DDSD_MIPMAPCOUNT: u32 = 0x0002_0000;
const DDPF_FOURCC: u32 = 0x0000_0004;
const DDPF_RGB: u32 = 0x0000_0040;
const DDSCAPS2_CUBEMAP: u32 = 0x0000_0200;
const DDS_RESOURCE_MISC_TEXTURECUBE: u32 = 0x0000_0004;

/// GPU-native texture format compatible with `wgpu::TextureFormat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GpuTextureFormat {
    Bc1RgbaUnorm,
    Bc1RgbaUnormSrgb,
    Bc2RgbaUnorm,
    Bc2RgbaUnormSrgb,
    Bc3RgbaUnorm,
    Bc3RgbaUnormSrgb,
    Bc4RUnorm,
    Bc5RgUnorm,
    Bc7RgbaUnorm,
    Bc7RgbaUnormSrgb,
    Rgba8Unorm,
    Rgba8UnormSrgb,
    Bgra8Unorm,
    Bgra8UnormSrgb,
}

impl GpuTextureFormat {
    /// Returns `(block_width, block_height)` in texels (`(4, 4)` for BCn, `(1, 1)` for RGBA8/BGRA8).
    pub const fn block_dimensions(self) -> (u32, u32) {
        match self {
            Self::Bc1RgbaUnorm
            | Self::Bc1RgbaUnormSrgb
            | Self::Bc2RgbaUnorm
            | Self::Bc2RgbaUnormSrgb
            | Self::Bc3RgbaUnorm
            | Self::Bc3RgbaUnormSrgb
            | Self::Bc4RUnorm
            | Self::Bc5RgUnorm
            | Self::Bc7RgbaUnorm
            | Self::Bc7RgbaUnormSrgb => (4, 4),
            Self::Rgba8Unorm
            | Self::Rgba8UnormSrgb
            | Self::Bgra8Unorm
            | Self::Bgra8UnormSrgb => (1, 1),
        }
    }

    /// Returns the number of bytes per compressed block (or per pixel for uncompressed formats).
    pub const fn bytes_per_block(self) -> u32 {
        match self {
            Self::Bc1RgbaUnorm | Self::Bc1RgbaUnormSrgb | Self::Bc4RUnorm => 8,
            Self::Bc2RgbaUnorm
            | Self::Bc2RgbaUnormSrgb
            | Self::Bc3RgbaUnorm
            | Self::Bc3RgbaUnormSrgb
            | Self::Bc5RgUnorm
            | Self::Bc7RgbaUnorm
            | Self::Bc7RgbaUnormSrgb => 16,
            Self::Rgba8Unorm
            | Self::Rgba8UnormSrgb
            | Self::Bgra8Unorm
            | Self::Bgra8UnormSrgb => 4,
        }
    }

    /// Returns `true` for BC1..BC7 block-compressed formats.
    pub const fn is_compressed(self) -> bool {
        self.block_dimensions().0 > 1
    }

    /// Returns `true` if the format samples in sRGB space.
    pub const fn is_srgb(self) -> bool {
        matches!(
            self,
            Self::Bc1RgbaUnormSrgb
                | Self::Bc2RgbaUnormSrgb
                | Self::Bc3RgbaUnormSrgb
                | Self::Bc7RgbaUnormSrgb
                | Self::Rgba8UnormSrgb
                | Self::Bgra8UnormSrgb
        )
    }

    /// Converts the format to its sRGB variant when one exists (BC4/BC5 stay linear).
    pub const fn to_srgb(self) -> Self {
        match self {
            Self::Bc1RgbaUnorm => Self::Bc1RgbaUnormSrgb,
            Self::Bc2RgbaUnorm => Self::Bc2RgbaUnormSrgb,
            Self::Bc3RgbaUnorm => Self::Bc3RgbaUnormSrgb,
            Self::Bc7RgbaUnorm => Self::Bc7RgbaUnormSrgb,
            Self::Rgba8Unorm => Self::Rgba8UnormSrgb,
            Self::Bgra8Unorm => Self::Bgra8UnormSrgb,
            other => other,
        }
    }

    /// Converts the format to its linear UNORM variant.
    pub const fn to_linear(self) -> Self {
        match self {
            Self::Bc1RgbaUnormSrgb => Self::Bc1RgbaUnorm,
            Self::Bc2RgbaUnormSrgb => Self::Bc2RgbaUnorm,
            Self::Bc3RgbaUnormSrgb => Self::Bc3RgbaUnorm,
            Self::Bc7RgbaUnormSrgb => Self::Bc7RgbaUnorm,
            Self::Rgba8UnormSrgb => Self::Rgba8Unorm,
            Self::Bgra8UnormSrgb => Self::Bgra8Unorm,
            other => other,
        }
    }

    /// Tightly packed row stride in bytes for a mip level of the given texel width.
    pub const fn bytes_per_row(self, width: u32) -> u32 {
        let (bw, _) = self.block_dimensions();
        let w = if width == 0 { 1 } else { width };
        let blocks_x = w.div_ceil(bw);
        blocks_x * self.bytes_per_block()
    }

    /// Number of block rows (or pixel rows for uncompressed) for a mip level of the given height.
    pub const fn rows_per_image(self, height: u32) -> u32 {
        let (_, bh) = self.block_dimensions();
        let h = if height == 0 { 1 } else { height };
        h.div_ceil(bh)
    }

    /// Tightly packed byte size of a single 2D mip level.
    pub const fn mip_byte_size(self, width: u32, height: u32) -> usize {
        self.bytes_per_row(width) as usize * self.rows_per_image(height) as usize
    }

    /// Row stride rounded up to `alignment` (e.g. `256` for `wgpu::COPY_BYTES_PER_ROW_ALIGNMENT`).
    pub const fn aligned_bytes_per_row(self, width: u32, alignment: u32) -> u32 {
        let raw = self.bytes_per_row(width);
        if alignment <= 1 {
            raw
        } else {
            raw.div_ceil(alignment) * alignment
        }
    }

    /// Physical extent `(width, height)` rounded up to block dimensions as required by `wgpu` BCn copies.
    pub const fn physical_size(self, width: u32, height: u32) -> (u32, u32) {
        let (bw, bh) = self.block_dimensions();
        let w = if width == 0 { 1 } else { width };
        let h = if height == 0 { 1 } else { height };
        (w.div_ceil(bw) * bw, h.div_ceil(bh) * bh)
    }
}

/// A single GPU-ready mipmap level payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdsMipLevel {
    /// Logical mip width in texels (minimum 1).
    pub width: u32,
    /// Logical mip height in texels (minimum 1).
    pub height: u32,
    /// Tightly packed byte stride per block-row (or pixel-row for uncompressed formats).
    pub bytes_per_row: u32,
    /// Number of block-rows (or pixel-rows for uncompressed formats).
    pub rows_per_image: u32,
    /// Raw GPU-ready texture bytes (compressed BCn blocks or RGBA8/BGRA8 pixels).
    pub data: Vec<u8>,
}

/// Parsed DDS texture ready for direct GPU upload without CPU BCn decompression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuTextureData {
    /// Base mip (level 0) width in texels.
    pub width: u32,
    /// Base mip (level 0) height in texels.
    pub height: u32,
    /// Target GPU texture format.
    pub format: GpuTextureFormat,
    /// `true` if the DDS contains 6 cubemap faces per array element.
    pub is_cubemap: bool,
    /// Total number of 2D array layers (`1` for 2D textures, `6` for standard cubemaps).
    pub array_layers: u32,
    /// Number of mipmap levels per array layer.
    pub mip_count: u32,
    /// Layer-major list of mip levels: index = `layer * mip_count + mip_level`.
    pub mip_levels: Vec<DdsMipLevel>,
}

impl GpuTextureData {
    /// Parses a DDS (DX9 or DX10) byte slice into GPU-ready compressed/uncompressed mip levels.
    pub fn parse_dds(bytes: &[u8]) -> Result<Self, ModelError> {
        Self::parse_dds_with_srgb(bytes, false)
    }

    /// Parses a DDS byte slice and promotes DX9 color formats to sRGB when `prefer_srgb` is `true`.
    pub fn parse_dds_with_srgb(bytes: &[u8], prefer_srgb: bool) -> Result<Self, ModelError> {
        if bytes.len() < DDS_MIN_FILE_SIZE {
            return Err(ModelError::InvalidFormat {
                format: "DDS",
                reason: format!(
                    "file too small ({} bytes, need at least {})",
                    bytes.len(),
                    DDS_MIN_FILE_SIZE
                ),
            });
        }

        let magic = read_u32_le(bytes, 0)?;
        if magic != DDS_MAGIC {
            return Err(ModelError::InvalidFormat {
                format: "DDS",
                reason: format!("invalid DDS magic 0x{magic:08X}"),
            });
        }

        let header_size = read_u32_le(bytes, 4)? as usize;
        if header_size != DDS_HEADER_SIZE {
            return Err(ModelError::InvalidFormat {
                format: "DDS",
                reason: format!("unexpected DDS_HEADER size {header_size} (expected 124)"),
            });
        }

        let flags = read_u32_le(bytes, 8)?;
        let height = read_u32_le(bytes, 12)?;
        let width = read_u32_le(bytes, 16)?;
        if width == 0 || height == 0 {
            return Err(ModelError::InvalidFormat {
                format: "DDS",
                reason: format!("invalid zero texture dimensions {width}x{height}"),
            });
        }

        let raw_mip_count = read_u32_le(bytes, 28)?;
        let mut mip_count = if (flags & DDSD_MIPMAPCOUNT) != 0 && raw_mip_count > 0 {
            raw_mip_count
        } else {
            1
        };

        // DDS_PIXELFORMAT starts at byte offset 76 (4 magic + 72 header bytes).
        let pf_flags = read_u32_le(bytes, 80)?;
        let fourcc = [bytes[84], bytes[85], bytes[86], bytes[87]];
        let rgb_bit_count = read_u32_le(bytes, 88)?;
        let r_mask = read_u32_le(bytes, 92)?;
        let g_mask = read_u32_le(bytes, 96)?;
        let b_mask = read_u32_le(bytes, 100)?;
        let a_mask = read_u32_le(bytes, 104)?;

        let caps2 = read_u32_le(bytes, 112)?;
        let mut is_cubemap = (caps2 & DDSCAPS2_CUBEMAP) != 0;
        let mut array_layers = if is_cubemap { 6u32 } else { 1u32 };

        let (mut format, data_offset, is_dx10, rgb24_source) = if (pf_flags & DDPF_FOURCC) != 0
            && &fourcc == b"DX10"
        {
            if bytes.len() < DDS_MIN_FILE_SIZE + DX10_HEADER_SIZE {
                return Err(ModelError::InvalidFormat {
                    format: "DDS",
                    reason: "truncated DX10 extended header".to_owned(),
                });
            }
            let dxgi_format = read_u32_le(bytes, 128)?;
            let misc_flag = read_u32_le(bytes, 136)?;
            let dx10_array_size = read_u32_le(bytes, 140)?.max(1);
            if (misc_flag & DDS_RESOURCE_MISC_TEXTURECUBE) != 0 {
                is_cubemap = true;
            }
            array_layers = if is_cubemap {
                dx10_array_size.saturating_mul(6)
            } else {
                dx10_array_size
            };
            let fmt = dxgi_to_gpu_format(dxgi_format)?;
            (fmt, DDS_MIN_FILE_SIZE + DX10_HEADER_SIZE, true, None)
        } else if (pf_flags & DDPF_FOURCC) != 0 {
            let fmt = fourcc_to_gpu_format(fourcc)?;
            (fmt, DDS_MIN_FILE_SIZE, false, None)
        } else if (pf_flags & DDPF_RGB) != 0 {
            match rgb_bit_count {
                32 => {
                    let fmt = masks_to_rgba_format(r_mask, g_mask, b_mask, a_mask)?;
                    (fmt, DDS_MIN_FILE_SIZE, false, None)
                }
                24 => {
                    // Uncompressed 24-bit RGB/BGR is expanded to 32-bit RGBA8/BGRA8 for GPU compatibility.
                    let is_bgr = r_mask == 0x00FF_0000 && g_mask == 0x0000_FF00 && b_mask == 0x0000_00FF;
                    let fmt = if is_bgr {
                        GpuTextureFormat::Bgra8Unorm
                    } else {
                        GpuTextureFormat::Rgba8Unorm
                    };
                    (fmt, DDS_MIN_FILE_SIZE, false, Some(is_bgr))
                }
                other => {
                    return Err(ModelError::UnsupportedTextureFormat(format!(
                        "uncompressed RGB with {other} bits per pixel"
                    )));
                }
            }
        } else {
            return Err(ModelError::UnsupportedTextureFormat(format!(
                "unsupported DDS pixel format flags 0x{pf_flags:08X}"
            )));
        };

        if !is_dx10 && prefer_srgb {
            format = format.to_srgb();
        }

        // Clamp mip_count to maximum possible mip chain for dimensions.
        let max_mips = (width.max(height).ilog2() + 1).max(1);
        if mip_count > max_mips {
            mip_count = max_mips;
        }

        let mut cursor = data_offset;
        let total_mips = (array_layers as usize).saturating_mul(mip_count as usize);
        let mut mip_levels = Vec::with_capacity(total_mips);

        for layer in 0..array_layers {
            let mut mip_w = width;
            let mut mip_h = height;

            for level in 0..mip_count {
                let bytes_per_row = format.bytes_per_row(mip_w);
                let rows_per_image = format.rows_per_image(mip_h);

                let data = if rgb24_source.is_some() {
                    let src_len = (mip_w as usize)
                        .saturating_mul(mip_h as usize)
                        .saturating_mul(3);
                    let src = bytes.get(cursor..cursor + src_len).ok_or_else(|| {
                        ModelError::InvalidFormat {
                            format: "DDS",
                            reason: format!(
                                "truncated 24-bit mip data at layer {layer} level {level} (need {src_len} bytes)"
                            ),
                        }
                    })?;
                    cursor += src_len;
                    let mut expanded = Vec::with_capacity((mip_w as usize) * (mip_h as usize) * 4);
                    for px in src.chunks_exact(3) {
                        expanded.extend_from_slice(&[px[0], px[1], px[2], 255]);
                    }
                    expanded
                } else {
                    let byte_len = format.mip_byte_size(mip_w, mip_h);
                    let src = bytes.get(cursor..cursor + byte_len).ok_or_else(|| {
                        ModelError::InvalidFormat {
                            format: "DDS",
                            reason: format!(
                                "truncated mip data at layer {layer} level {level} ({mip_w}x{mip_h}, need {byte_len} bytes, have {})",
                                bytes.len().saturating_sub(cursor)
                            ),
                        }
                    })?;
                    cursor += byte_len;
                    src.to_vec()
                };

                mip_levels.push(DdsMipLevel {
                    width: mip_w,
                    height: mip_h,
                    bytes_per_row,
                    rows_per_image,
                    data,
                });

                mip_w = (mip_w / 2).max(1);
                mip_h = (mip_h / 2).max(1);
            }
        }

        Ok(Self {
            width,
            height,
            format,
            is_cubemap,
            array_layers,
            mip_count,
            mip_levels,
        })
    }

    /// Returns the mip level for `(layer, level)`.
    pub fn mip(&self, layer: u32, level: u32) -> Option<&DdsMipLevel> {
        if layer >= self.array_layers || level >= self.mip_count {
            return None;
        }
        let idx = (layer as usize) * (self.mip_count as usize) + (level as usize);
        self.mip_levels.get(idx)
    }

    /// Total heap byte size of all mip payloads (for LRU cache memory accounting).
    pub fn total_byte_size(&self) -> usize {
        self.mip_levels.iter().map(|m| m.data.len()).sum()
    }
}

fn fourcc_to_gpu_format(fourcc: [u8; 4]) -> Result<GpuTextureFormat, ModelError> {
    match &fourcc {
        b"DXT1" => Ok(GpuTextureFormat::Bc1RgbaUnorm),
        b"DXT3" => Ok(GpuTextureFormat::Bc2RgbaUnorm),
        b"DXT5" => Ok(GpuTextureFormat::Bc3RgbaUnorm),
        b"ATI1" | b"BC4U" => Ok(GpuTextureFormat::Bc4RUnorm),
        b"ATI2" | b"BC5U" => Ok(GpuTextureFormat::Bc5RgUnorm),
        other => {
            let label = String::from_utf8_lossy(other);
            Err(ModelError::UnsupportedTextureFormat(format!(
                "unsupported DX9 FourCC '{label}'"
            )))
        }
    }
}

fn dxgi_to_gpu_format(dxgi: u32) -> Result<GpuTextureFormat, ModelError> {
    match dxgi {
        27 | 28 => Ok(GpuTextureFormat::Rgba8Unorm),
        29 => Ok(GpuTextureFormat::Rgba8UnormSrgb),
        70 | 71 => Ok(GpuTextureFormat::Bc1RgbaUnorm),
        72 => Ok(GpuTextureFormat::Bc1RgbaUnormSrgb),
        73 | 74 => Ok(GpuTextureFormat::Bc2RgbaUnorm),
        75 => Ok(GpuTextureFormat::Bc2RgbaUnormSrgb),
        76 | 77 => Ok(GpuTextureFormat::Bc3RgbaUnorm),
        78 => Ok(GpuTextureFormat::Bc3RgbaUnormSrgb),
        79 | 80 => Ok(GpuTextureFormat::Bc4RUnorm),
        82 | 83 => Ok(GpuTextureFormat::Bc5RgUnorm),
        87 | 90 => Ok(GpuTextureFormat::Bgra8Unorm),
        91 => Ok(GpuTextureFormat::Bgra8UnormSrgb),
        97 | 98 => Ok(GpuTextureFormat::Bc7RgbaUnorm),
        99 => Ok(GpuTextureFormat::Bc7RgbaUnormSrgb),
        other => Err(ModelError::UnsupportedTextureFormat(format!(
            "unsupported DXGI_FORMAT {other}"
        ))),
    }
}

fn masks_to_rgba_format(
    r_mask: u32,
    g_mask: u32,
    b_mask: u32,
    _a_mask: u32,
) -> Result<GpuTextureFormat, ModelError> {
    if r_mask == 0x0000_00FF && g_mask == 0x0000_FF00 && b_mask == 0x00FF_0000 {
        Ok(GpuTextureFormat::Rgba8Unorm)
    } else if r_mask == 0x00FF_0000 && g_mask == 0x0000_FF00 && b_mask == 0x0000_00FF {
        Ok(GpuTextureFormat::Bgra8Unorm)
    } else {
        Err(ModelError::UnsupportedTextureFormat(format!(
            "unsupported 32-bit RGB masks R=0x{r_mask:08X} G=0x{g_mask:08X} B=0x{b_mask:08X}"
        )))
    }
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, ModelError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| ModelError::InvalidFormat {
            format: "DDS",
            reason: format!("unexpected EOF reading u32 at offset {offset}"),
        })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_dx9_dds(
        width: u32,
        height: u32,
        mip_count: u32,
        fourcc: Option<[u8; 4]>,
        rgba_masks: Option<(u32, u32, u32, u32)>,
        format: GpuTextureFormat,
    ) -> Vec<u8> {
        let mut buf = vec![0u8; DDS_MIN_FILE_SIZE];
        buf[0..4].copy_from_slice(&DDS_MAGIC.to_le_bytes());
        buf[4..8].copy_from_slice(&(DDS_HEADER_SIZE as u32).to_le_bytes());
        let mut flags = 0x1 | 0x2 | 0x4 | 0x1000;
        if mip_count > 1 {
            flags |= DDSD_MIPMAPCOUNT;
        }
        buf[8..12].copy_from_slice(&flags.to_le_bytes());
        buf[12..16].copy_from_slice(&height.to_le_bytes());
        buf[16..20].copy_from_slice(&width.to_le_bytes());
        buf[28..32].copy_from_slice(&mip_count.to_le_bytes());
        // PixelFormat
        buf[76..80].copy_from_slice(&32u32.to_le_bytes());
        if let Some(cc) = fourcc {
            buf[80..84].copy_from_slice(&DDPF_FOURCC.to_le_bytes());
            buf[84..88].copy_from_slice(&cc);
        } else if let Some((r, g, b, a)) = rgba_masks {
            buf[80..84].copy_from_slice(&(DDPF_RGB | 0x1).to_le_bytes());
            buf[88..92].copy_from_slice(&32u32.to_le_bytes());
            buf[92..96].copy_from_slice(&r.to_le_bytes());
            buf[96..100].copy_from_slice(&g.to_le_bytes());
            buf[100..104].copy_from_slice(&b.to_le_bytes());
            buf[104..108].copy_from_slice(&a.to_le_bytes());
        }

        let mut w = width;
        let mut h = height;
        for lvl in 0..mip_count {
            let sz = format.mip_byte_size(w, h);
            buf.extend(std::iter::repeat(0xA0u8.wrapping_add(lvl as u8)).take(sz));
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        buf
    }

    fn build_dx10_dds(
        width: u32,
        height: u32,
        mip_count: u32,
        dxgi_format: u32,
        format: GpuTextureFormat,
    ) -> Vec<u8> {
        let mut buf = vec![0u8; DDS_MIN_FILE_SIZE + DX10_HEADER_SIZE];
        buf[0..4].copy_from_slice(&DDS_MAGIC.to_le_bytes());
        buf[4..8].copy_from_slice(&(DDS_HEADER_SIZE as u32).to_le_bytes());
        let mut flags = 0x1 | 0x2 | 0x4 | 0x1000;
        if mip_count > 1 {
            flags |= DDSD_MIPMAPCOUNT;
        }
        buf[8..12].copy_from_slice(&flags.to_le_bytes());
        buf[12..16].copy_from_slice(&height.to_le_bytes());
        buf[16..20].copy_from_slice(&width.to_le_bytes());
        buf[28..32].copy_from_slice(&mip_count.to_le_bytes());
        buf[76..80].copy_from_slice(&32u32.to_le_bytes());
        buf[80..84].copy_from_slice(&DDPF_FOURCC.to_le_bytes());
        buf[84..88].copy_from_slice(b"DX10");

        buf[128..132].copy_from_slice(&dxgi_format.to_le_bytes());
        buf[132..136].copy_from_slice(&3u32.to_le_bytes()); // Texture2D
        buf[140..144].copy_from_slice(&1u32.to_le_bytes()); // arraySize = 1

        let mut w = width;
        let mut h = height;
        for lvl in 0..mip_count {
            let sz = format.mip_byte_size(w, h);
            buf.extend(std::iter::repeat(0x10u8.wrapping_add(lvl as u8)).take(sz));
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        buf
    }

    #[test]
    fn parses_dx9_dxt1_dxt5_ati2_without_cpu_decompression() {
        let dxt1 = build_dx9_dds(16, 16, 3, Some(*b"DXT1"), None, GpuTextureFormat::Bc1RgbaUnorm);
        let parsed = GpuTextureData::parse_dds_with_srgb(&dxt1, true).expect("DXT1 parse");
        assert_eq!(parsed.format, GpuTextureFormat::Bc1RgbaUnormSrgb);
        assert_eq!(parsed.mip_count, 3);
        // 16x16 BC1 = 4x4 blocks * 8 bytes = 128 bytes (NOT 16*16*4 = 1024 bytes!)
        assert_eq!(parsed.mip(0, 0).expect("mip0").data.len(), 128);
        assert_eq!(parsed.mip(0, 0).expect("mip0").bytes_per_row, 32);
        // 8x8 BC1 = 2x2 blocks * 8 bytes = 32 bytes
        assert_eq!(parsed.mip(0, 1).expect("mip1").data.len(), 32);
        // 4x4 BC1 = 1x1 block * 8 bytes = 8 bytes
        assert_eq!(parsed.mip(0, 2).expect("mip2").data.len(), 8);

        let dxt5 = build_dx9_dds(8, 8, 2, Some(*b"DXT5"), None, GpuTextureFormat::Bc3RgbaUnorm);
        let parsed5 = GpuTextureData::parse_dds(&dxt5).expect("DXT5 parse");
        assert_eq!(parsed5.format, GpuTextureFormat::Bc3RgbaUnorm);
        assert_eq!(parsed5.mip(0, 0).expect("mip0").data.len(), 64);

        let ati2 = build_dx9_dds(8, 8, 1, Some(*b"ATI2"), None, GpuTextureFormat::Bc5RgUnorm);
        let parsed_ati2 = GpuTextureData::parse_dds_with_srgb(&ati2, true).expect("ATI2 parse");
        // BC5 normal maps stay linear even if prefer_srgb is true.
        assert_eq!(parsed_ati2.format, GpuTextureFormat::Bc5RgUnorm);
    }

    #[test]
    fn parses_dx10_bc7_srgb_and_uncompressed_bgra8() {
        let bc7 = build_dx10_dds(12, 8, 4, 99, GpuTextureFormat::Bc7RgbaUnormSrgb);
        let parsed = GpuTextureData::parse_dds(&bc7).expect("BC7 SRGB parse");
        assert_eq!(parsed.format, GpuTextureFormat::Bc7RgbaUnormSrgb);
        assert!(parsed.format.is_compressed());
        assert!(parsed.format.is_srgb());
        assert_eq!(parsed.mip_count, 4);
        // Mip 0: 12x8 -> 3x2 blocks * 16 bytes = 96 bytes, stride = 48
        assert_eq!(parsed.mip(0, 0).expect("mip0").bytes_per_row, 48);
        assert_eq!(parsed.mip(0, 0).expect("mip0").data.len(), 96);
        // Mip 3: 1x1 -> 1x1 block * 16 bytes = 16 bytes
        assert_eq!(parsed.mip(0, 3).expect("mip3").width, 1);
        assert_eq!(parsed.mip(0, 3).expect("mip3").data.len(), 16);
        assert_eq!(parsed.format.physical_size(1, 1), (4, 4));
        assert_eq!(parsed.format.aligned_bytes_per_row(12, 256), 256);

        let bgra = build_dx9_dds(
            4,
            4,
            1,
            None,
            Some((0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000)),
            GpuTextureFormat::Bgra8Unorm,
        );
        let parsed_bgra = GpuTextureData::parse_dds(&bgra).expect("BGRA8 parse");
        assert_eq!(parsed_bgra.format, GpuTextureFormat::Bgra8Unorm);
        assert_eq!(parsed_bgra.total_byte_size(), 64);
    }

    #[test]
    fn rejects_invalid_magic_and_truncated_payload() {
        let err = GpuTextureData::parse_dds(b"NOT_A_DDS_FILE").unwrap_err();
        assert!(matches!(err, ModelError::InvalidFormat { format: "DDS", .. }));

        let mut dxt5 = build_dx9_dds(8, 8, 1, Some(*b"DXT5"), None, GpuTextureFormat::Bc3RgbaUnorm);
        dxt5.truncate(dxt5.len() - 10);
        let err2 = GpuTextureData::parse_dds(&dxt5).unwrap_err();
        assert!(matches!(err2, ModelError::InvalidFormat { format: "DDS", .. }));
    }

    #[test]
    #[ignore = "requires local ETS2 installation"]
    fn live_ets2_parses_real_dds_textures_via_mat_and_tobj() {
        let install = scs_archive::detect_ets2_installation().expect("detect ETS2");
        let mut vfs = scs_archive::ScsVfs::from_installation_lazy(&install);

        let base_vehicle = install.install_dir.join("base_vehicle.scs");
        let mut archive = scs_archive::ScsArchive::open(&base_vehicle).expect("open base_vehicle.scs");
        let automat = archive
            .list_dir("automat")
            .expect("list automat")
            .expect("automat present");

        let mut cache: crate::cache::LruAssetCache<GpuTextureData> =
            crate::cache::LruAssetCache::new(16 * 1024 * 1024);
        let mut parsed_count = 0usize;
        let mut compressed_count = 0usize;

        'outer: for subdir in automat.subdirs.iter().take(12) {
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
                    let Ok(Some(tobj_bytes)) = vfs.read_file(tobj_path.trim_start_matches('/')) else {
                        continue;
                    };
                    let Ok(tobj) = crate::tobj::TobjAsset::parse(&tobj_bytes) else {
                        continue;
                    };
                    let Some(dds_rel) = tobj.primary_texture_path() else {
                        continue;
                    };
                    let dds_path = crate::mat::resolve_vfs_path(&tobj_path, dds_rel);
                    if cache.contains_key(&dds_path) {
                        continue;
                    }
                    let Ok(Some(dds_bytes)) = vfs.read_file(dds_path.trim_start_matches('/')) else {
                        continue;
                    };
                    let tex = GpuTextureData::parse_dds_with_srgb(&dds_bytes, tobj.color_space_srgb)
                        .unwrap_or_else(|e| panic!("failed to parse {dds_path}: {e}"));
                    assert!(tex.width > 0 && tex.height > 0 && !tex.mip_levels.is_empty());
                    if tex.format.is_compressed() {
                        compressed_count += 1;
                    }
                    let byte_size = tex.total_byte_size();
                    if parsed_count < 5 {
                        println!(
                            "DDS {dds_path}: {}x{} {:?} mips={} bytes={}",
                            tex.width, tex.height, tex.format, tex.mip_count, byte_size
                        );
                    }
                    cache.insert(dds_path, std::sync::Arc::new(tex), byte_size);
                    parsed_count += 1;
                    if parsed_count >= 15 {
                        break 'outer;
                    }
                }
            }
        }

        println!(
            "Live ETS2 .dds verification: parsed {parsed_count} textures ({compressed_count} BCn compressed), cache={} bytes",
            cache.current_bytes()
        );
        assert!(parsed_count >= 5, "expected at least 5 live .dds textures");
        assert!(compressed_count > 0, "expected compressed BCn textures");
    }
}
