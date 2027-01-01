//! ETS2 UI accessory/paint icon resolver, CPU DDS decoder, thumbnail resizer,
//! pure-Rust PNG encoder, and byte-budgeted LRU cache.
//!
//! Resolves `/material/ui/accessory/<icon>.mat` -> `.tobj` -> `.dds` using an
//! already-mounted [`ScsVfs`], decodes uncompressed (BGRA8/RGBA8/RGB24/BGR24) and
//! compressed (BC1/BC2/BC3/BC4/BC5/BC7 single-subset) textures on CPU, shrinks
//! large icons while keeping aspect ratio, and caches compact PNG bytes in RAM.

use std::collections::{HashMap, VecDeque};
use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use crate::cityhash::normalize_scs_path;
use crate::error::ArchiveError;
use crate::hashfs::ScsVfs;

/// Default RAM budget for cached catalog PNG icons (8 MiB).
pub const DEFAULT_ICON_CACHE_BUDGET_BYTES: usize = 8 * 1024 * 1024;
/// Maximum thumbnail width in pixels (ETS2 accessory icons are typically 256x64).
pub const MAX_ICON_WIDTH: u32 = 160;
/// Maximum thumbnail height in pixels.
pub const MAX_ICON_HEIGHT: u32 = 80;

const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
const DDS_MAGIC: u32 = 0x2053_4444;
const DDS_HEADER_SIZE: usize = 124;
const DDS_MIN_SIZE: usize = 4 + DDS_HEADER_SIZE;
const DX10_HEADER_SIZE: usize = 20;
const DDPF_FOURCC: u32 = 0x0000_0004;
const DDPF_RGB: u32 = 0x0000_0040;
const TOBJ_MAGIC_LE: u32 = 0x70B1_0A01;
const TOBJ_MAGIC_BE: u32 = 0x010A_B170;
const TOBJ_HEADER_SIZE: usize = 40;
const NEGATIVE_CACHE_COST_BYTES: usize = 64;

/// Telemetry for the catalog icon LRU cache.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IconCacheStats {
    pub entry_count: usize,
    pub current_bytes: usize,
    pub budget_bytes: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
}

/// Byte-budgeted LRU cache storing encoded PNG icon bytes (and negative misses).
pub struct IconCache {
    budget_bytes: usize,
    current_bytes: usize,
    entries: HashMap<String, (Option<Vec<u8>>, usize)>,
    order: VecDeque<String>,
    hits: u64,
    misses: u64,
    evictions: u64,
}

impl Default for IconCache {
    fn default() -> Self {
        Self::new(DEFAULT_ICON_CACHE_BUDGET_BYTES)
    }
}

impl IconCache {
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            budget_bytes: budget_bytes.max(4096),
            current_bytes: 0,
            entries: HashMap::new(),
            order: VecDeque::new(),
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.current_bytes = 0;
    }

    pub fn stats(&self) -> IconCacheStats {
        IconCacheStats {
            entry_count: self.entries.len(),
            current_bytes: self.current_bytes,
            budget_bytes: self.budget_bytes,
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
        }
    }

    /// Returns cached PNG bytes for `icon_name`, or resolves/decodes/encodes from `vfs`.
    pub fn get_or_load_png(
        &mut self,
        vfs: &mut ScsVfs,
        icon_name: &str,
    ) -> Result<Option<Vec<u8>>, ArchiveError> {
        let key = sanitize_icon_key(icon_name);
        if key.is_empty() {
            return Ok(None);
        }

        if let Some((cached, _)) = self.entries.get(&key) {
            let result = cached.clone();
            self.touch(&key);
            self.hits = self.hits.wrapping_add(1);
            return Ok(result);
        }

        self.misses = self.misses.wrapping_add(1);
        let resolved = load_catalog_icon_png(vfs, &key)?;
        let cost = resolved
            .as_ref()
            .map(|b| b.len().max(64))
            .unwrap_or(NEGATIVE_CACHE_COST_BYTES);
        self.insert(key, resolved.clone(), cost);
        Ok(resolved)
    }

    fn insert(&mut self, key: String, value: Option<Vec<u8>>, cost: usize) {
        if let Some((_, old_cost)) = self.entries.remove(&key) {
            self.current_bytes = self.current_bytes.saturating_sub(old_cost);
            self.remove_from_order(&key);
        }
        self.entries.insert(key.clone(), (value, cost));
        self.order.push_back(key);
        self.current_bytes = self.current_bytes.saturating_add(cost);
        while self.current_bytes > self.budget_bytes && self.order.len() > 1 {
            if let Some(oldest) = self.order.pop_front()
                && let Some((_, old_cost)) = self.entries.remove(&oldest)
            {
                self.current_bytes = self.current_bytes.saturating_sub(old_cost);
                self.evictions = self.evictions.wrapping_add(1);
            }
        }
    }

    fn touch(&mut self, key: &str) {
        self.remove_from_order(key);
        self.order.push_back(key.to_owned());
    }

    fn remove_from_order(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
    }
}

/// Resolves an ETS2 accessory/paint icon name to compact PNG thumbnail bytes.
pub fn load_catalog_icon_png(
    vfs: &mut ScsVfs,
    icon_name: &str,
) -> Result<Option<Vec<u8>>, ArchiveError> {
    let key = sanitize_icon_key(icon_name);
    if key.is_empty() {
        return Ok(None);
    }

    let Some(dds_bytes) = resolve_icon_dds_bytes(vfs, &key)? else {
        return Ok(None);
    };
    let Some((width, height, rgba)) = decode_dds_to_rgba8(&dds_bytes) else {
        return Ok(None);
    };
    let (tw, th, thumb) = downsample_rgba8(width, height, &rgba, MAX_ICON_WIDTH, MAX_ICON_HEIGHT);
    Ok(encode_rgba_png(tw, th, &thumb))
}

/// Sanitizes a catalog `icon` field into a normalized relative key without extension.
pub fn sanitize_icon_key(raw: &str) -> String {
    let trimmed = raw
        .trim()
        .trim_matches('"')
        .replace('\\', "/")
        .trim_start_matches('/')
        .to_owned();
    let without_ext = if let Some(s) = trimmed.strip_suffix(".mat") {
        s
    } else if let Some(s) = trimmed.strip_suffix(".tobj") {
        s
    } else if let Some(s) = trimmed.strip_suffix(".dds") {
        s
    } else {
        &trimmed
    };
    without_ext.to_ascii_lowercase()
}

fn resolve_icon_dds_bytes(vfs: &mut ScsVfs, key: &str) -> Result<Option<Vec<u8>>, ArchiveError> {
    let bases = if key.starts_with("material/") {
        vec![key.to_owned()]
    } else {
        vec![
            format!("material/ui/accessory/{key}"),
            format!("material/ui/{key}"),
        ]
    };

    for base in bases {
        let mat_path = format!("{base}.mat");
        if let Some(mat_bytes) = vfs.read_file(&mat_path)?
            && let Some(tobj_ref) = extract_mat_texture_ref(&mat_bytes)
        {
            let tobj_path = resolve_relative_vfs(&mat_path, &tobj_ref);
            if let Some(dds_bytes) = read_dds_via_tobj(vfs, &tobj_path)? {
                return Ok(Some(dds_bytes));
            }
        }

        let direct_tobj = format!("{base}.tobj");
        if let Some(dds_bytes) = read_dds_via_tobj(vfs, &direct_tobj)? {
            return Ok(Some(dds_bytes));
        }

        let direct_dds = format!("{base}.dds");
        if let Some(dds_bytes) = vfs.read_file(&direct_dds)? {
            return Ok(Some(dds_bytes));
        }
    }

    Ok(None)
}

fn read_dds_via_tobj(vfs: &mut ScsVfs, tobj_path: &str) -> Result<Option<Vec<u8>>, ArchiveError> {
    let Some(tobj_bytes) = vfs.read_file(tobj_path)? else {
        return Ok(None);
    };
    let Some(dds_ref) = extract_tobj_texture_ref(&tobj_bytes) else {
        return Ok(None);
    };
    let dds_path = resolve_relative_vfs(tobj_path, &dds_ref);
    vfs.read_file(&dds_path)
}

fn extract_mat_texture_ref(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    for raw_line in text.trim_start_matches('\u{feff}').lines() {
        let line = raw_line
            .split("//")
            .next()
            .unwrap_or("")
            .split('#')
            .next()
            .unwrap_or("")
            .trim();
        let Some((left, right)) = line.split_once(':') else {
            continue;
        };
        let key = left.trim().to_ascii_lowercase();
        if key == "texture" || key == "texture[0]" || key == "source" {
            let val = right.trim();
            if let Some(quoted) = extract_first_quoted(val)
                && (quoted.ends_with(".tobj") || quoted.ends_with(".dds"))
            {
                return Some(quoted);
            }
        }
    }
    None
}

fn extract_tobj_texture_ref(bytes: &[u8]) -> Option<String> {
    if bytes.len() >= TOBJ_HEADER_SIZE {
        let magic_le = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let magic_be = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        if magic_le == TOBJ_MAGIC_LE || magic_be == TOBJ_MAGIC_LE || magic_le == TOBJ_MAGIC_BE {
            let is_big_endian = magic_le == TOBJ_MAGIC_BE;
            let len_bytes = bytes.get(TOBJ_HEADER_SIZE..TOBJ_HEADER_SIZE + 4)?;
            let path_len = if is_big_endian {
                u32::from_be_bytes([len_bytes[0], len_bytes[1], len_bytes[2], len_bytes[3]])
            } else {
                u32::from_le_bytes([len_bytes[0], len_bytes[1], len_bytes[2], len_bytes[3]])
            } as usize;
            let start = TOBJ_HEADER_SIZE + 8;
            let slice = bytes.get(start..start.checked_add(path_len)?)?;
            let path = std::str::from_utf8(slice).ok()?;
            return Some(path.trim_end_matches('\0').to_owned());
        }
    }

    let text = std::str::from_utf8(bytes).ok()?;
    let mut after_map = false;
    for raw_line in text.trim_start_matches('\u{feff}').lines() {
        let line = raw_line
            .split("//")
            .next()
            .unwrap_or("")
            .split('#')
            .next()
            .unwrap_or("")
            .trim();
        if line.is_empty() {
            continue;
        }
        if after_map {
            return Some(line.trim_matches('"').to_owned());
        }
        if line.to_ascii_lowercase().starts_with("map ") {
            after_map = true;
        }
    }
    None
}

fn resolve_relative_vfs(base_file: &str, target: &str) -> String {
    let clean_target = target.trim().replace('\\', "/");
    if clean_target.starts_with('/') {
        return normalize_scs_path(&clean_target);
    }
    let clean_base = normalize_scs_path(base_file);
    let parent = clean_base.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
    let combined = if parent.is_empty() {
        clean_target
    } else {
        format!("{parent}/{clean_target}")
    };
    let mut stack = Vec::new();
    for seg in combined.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            other => stack.push(other),
        }
    }
    stack.join("/")
}

fn extract_first_quoted(s: &str) -> Option<String> {
    let start = s.find('"')?;
    let rest = &s[start + 1..];
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DdsPixelFormat {
    Rgba8,
    Bgra8,
    Rgb24 { bgr: bool },
    Bc1,
    Bc2,
    Bc3,
    Bc4,
    Bc5,
    Bc7,
}

/// Decodes mip 0 of a DX9 or DX10 DDS image into tightly packed RGBA8 bytes.
pub fn decode_dds_to_rgba8(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if bytes.len() < DDS_MIN_SIZE || read_u32_le(bytes, 0)? != DDS_MAGIC {
        return None;
    }
    if read_u32_le(bytes, 4)? as usize != DDS_HEADER_SIZE {
        return None;
    }
    let height = read_u32_le(bytes, 12)?;
    let width = read_u32_le(bytes, 16)?;
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return None;
    }

    let pf_flags = read_u32_le(bytes, 80)?;
    let fourcc = [bytes[84], bytes[85], bytes[86], bytes[87]];
    let rgb_bits = read_u32_le(bytes, 88)?;
    let r_mask = read_u32_le(bytes, 92)?;
    let g_mask = read_u32_le(bytes, 96)?;
    let b_mask = read_u32_le(bytes, 100)?;

    let (format, data_off) = if (pf_flags & DDPF_FOURCC) != 0 && &fourcc == b"DX10" {
        if bytes.len() < DDS_MIN_SIZE + DX10_HEADER_SIZE {
            return None;
        }
        let dxgi = read_u32_le(bytes, 128)?;
        let fmt = match dxgi {
            27..=29 => DdsPixelFormat::Rgba8,
            70..=72 => DdsPixelFormat::Bc1,
            73..=75 => DdsPixelFormat::Bc2,
            76..=78 => DdsPixelFormat::Bc3,
            79..=80 => DdsPixelFormat::Bc4,
            82..=83 => DdsPixelFormat::Bc5,
            87 | 90 | 91 => DdsPixelFormat::Bgra8,
            97..=99 => DdsPixelFormat::Bc7,
            _ => return None,
        };
        (fmt, DDS_MIN_SIZE + DX10_HEADER_SIZE)
    } else if (pf_flags & DDPF_FOURCC) != 0 {
        let fmt = match &fourcc {
            b"DXT1" => DdsPixelFormat::Bc1,
            b"DXT3" => DdsPixelFormat::Bc2,
            b"DXT5" => DdsPixelFormat::Bc3,
            b"ATI1" | b"BC4U" => DdsPixelFormat::Bc4,
            b"ATI2" | b"BC5U" => DdsPixelFormat::Bc5,
            _ => return None,
        };
        (fmt, DDS_MIN_SIZE)
    } else if (pf_flags & DDPF_RGB) != 0 {
        let fmt = match rgb_bits {
            32 if r_mask == 0x00FF_0000 && g_mask == 0x0000_FF00 && b_mask == 0x0000_00FF => {
                DdsPixelFormat::Bgra8
            }
            32 if r_mask == 0x0000_00FF && g_mask == 0x0000_FF00 && b_mask == 0x00FF_0000 => {
                DdsPixelFormat::Rgba8
            }
            24 => DdsPixelFormat::Rgb24 {
                bgr: r_mask == 0x00FF_0000,
            },
            _ => return None,
        };
        (fmt, DDS_MIN_SIZE)
    } else {
        return None;
    };

    let payload = bytes.get(data_off..)?;
    let rgba = match format {
        DdsPixelFormat::Rgba8 => {
            let need = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
            payload.get(..need)?.to_vec()
        }
        DdsPixelFormat::Bgra8 => {
            let need = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
            let src = payload.get(..need)?;
            let mut out = Vec::with_capacity(need);
            for p in src.chunks_exact(4) {
                out.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
            }
            out
        }
        DdsPixelFormat::Rgb24 { bgr } => {
            let need = (width as usize).checked_mul(height as usize)?.checked_mul(3)?;
            let src = payload.get(..need)?;
            let mut out = Vec::with_capacity((width as usize) * (height as usize) * 4);
            for p in src.chunks_exact(3) {
                if bgr {
                    out.extend_from_slice(&[p[2], p[1], p[0], 255]);
                } else {
                    out.extend_from_slice(&[p[0], p[1], p[2], 255]);
                }
            }
            out
        }
        DdsPixelFormat::Bc1 => decode_bc_image(width, height, payload, 8, decode_bc1_block)?,
        DdsPixelFormat::Bc2 => decode_bc_image(width, height, payload, 16, decode_bc2_block)?,
        DdsPixelFormat::Bc3 => decode_bc_image(width, height, payload, 16, decode_bc3_block)?,
        DdsPixelFormat::Bc4 => decode_bc_image(width, height, payload, 8, decode_bc4_block)?,
        DdsPixelFormat::Bc5 => decode_bc_image(width, height, payload, 16, decode_bc5_block)?,
        DdsPixelFormat::Bc7 => decode_bc_image(width, height, payload, 16, decode_bc7_block)?,
    };

    Some((width, height, rgba))
}

fn decode_bc_image(
    width: u32,
    height: u32,
    payload: &[u8],
    block_bytes: usize,
    decode_block: fn(&[u8]) -> [[u8; 4]; 16],
) -> Option<Vec<u8>> {
    let bx = width.div_ceil(4) as usize;
    let by = height.div_ceil(4) as usize;
    let need = bx.checked_mul(by)?.checked_mul(block_bytes)?;
    let src = payload.get(..need)?;

    let mut out = vec![0u8; (width as usize) * (height as usize) * 4];
    for ty in 0..by {
        for tx in 0..bx {
            let block_idx = (ty * bx + tx) * block_bytes;
            let pixels = decode_block(&src[block_idx..block_idx + block_bytes]);
            for py in 0..4usize {
                let y = ty * 4 + py;
                if y >= height as usize {
                    break;
                }
                for px in 0..4usize {
                    let x = tx * 4 + px;
                    if x >= width as usize {
                        break;
                    }
                    let dst = (y * width as usize + x) * 4;
                    out[dst..dst + 4].copy_from_slice(&pixels[py * 4 + px]);
                }
            }
        }
    }
    Some(out)
}

fn rgb565_to_rgb8(v: u16) -> [u8; 3] {
    let r = ((v >> 11) & 0x1F) as u32;
    let g = ((v >> 5) & 0x3F) as u32;
    let b = (v & 0x1F) as u32;
    [
        ((r << 3) | (r >> 2)) as u8,
        ((g << 2) | (g >> 4)) as u8,
        ((b << 3) | (b >> 2)) as u8,
    ]
}

fn decode_bc1_colors(block: &[u8], allow_transparent: bool) -> [[u8; 4]; 4] {
    let c0_raw = u16::from_le_bytes([block[0], block[1]]);
    let c1_raw = u16::from_le_bytes([block[2], block[3]]);
    let c0 = rgb565_to_rgb8(c0_raw);
    let c1 = rgb565_to_rgb8(c1_raw);

    if c0_raw > c1_raw || !allow_transparent {
        [
            [c0[0], c0[1], c0[2], 255],
            [c1[0], c1[1], c1[2], 255],
            [
                ((2 * c0[0] as u32 + c1[0] as u32 + 1) / 3) as u8,
                ((2 * c0[1] as u32 + c1[1] as u32 + 1) / 3) as u8,
                ((2 * c0[2] as u32 + c1[2] as u32 + 1) / 3) as u8,
                255,
            ],
            [
                ((c0[0] as u32 + 2 * c1[0] as u32 + 1) / 3) as u8,
                ((c0[1] as u32 + 2 * c1[1] as u32 + 1) / 3) as u8,
                ((c0[2] as u32 + 2 * c1[2] as u32 + 1) / 3) as u8,
                255,
            ],
        ]
    } else {
        [
            [c0[0], c0[1], c0[2], 255],
            [c1[0], c1[1], c1[2], 255],
            [
                ((c0[0] as u32 + c1[0] as u32) / 2) as u8,
                ((c0[1] as u32 + c1[1] as u32) / 2) as u8,
                ((c0[2] as u32 + c1[2] as u32) / 2) as u8,
                255,
            ],
            [0, 0, 0, 0],
        ]
    }
}

fn decode_bc1_block(block: &[u8]) -> [[u8; 4]; 16] {
    let palette = decode_bc1_colors(block, true);
    let bits = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
    let mut out = [[0u8; 4]; 16];
    for (i, px) in out.iter_mut().enumerate() {
        *px = palette[((bits >> (i * 2)) & 0x3) as usize];
    }
    out
}

fn decode_bc2_block(block: &[u8]) -> [[u8; 4]; 16] {
    let palette = decode_bc1_colors(&block[8..16], false);
    let bits = u32::from_le_bytes([block[12], block[13], block[14], block[15]]);
    let mut out = [[0u8; 4]; 16];
    for (i, px) in out.iter_mut().enumerate() {
        let mut c = palette[((bits >> (i * 2)) & 0x3) as usize];
        let nib = if i % 2 == 0 {
            block[i / 2] & 0x0F
        } else {
            block[i / 2] >> 4
        };
        c[3] = nib * 17;
        *px = c;
    }
    out
}

fn decode_bc4_channel(block: &[u8]) -> [u8; 16] {
    let a0 = block[0];
    let a1 = block[1];
    let mut palette = [0u8; 8];
    palette[0] = a0;
    palette[1] = a1;
    if a0 > a1 {
        for i in 1..7 {
            palette[i + 1] =
                (((7 - i as u32) * a0 as u32 + i as u32 * a1 as u32 + 3) / 7) as u8;
        }
    } else {
        for i in 1..5 {
            palette[i + 1] =
                (((5 - i as u32) * a0 as u32 + i as u32 * a1 as u32 + 2) / 5) as u8;
        }
        palette[6] = 0;
        palette[7] = 255;
    }

    let mut bits = 0u64;
    for i in 0..6 {
        bits |= (block[2 + i] as u64) << (i * 8);
    }
    let mut out = [0u8; 16];
    for (i, v) in out.iter_mut().enumerate() {
        *v = palette[((bits >> (i * 3)) & 0x7) as usize];
    }
    out
}

fn decode_bc3_block(block: &[u8]) -> [[u8; 4]; 16] {
    let alphas = decode_bc4_channel(&block[0..8]);
    let palette = decode_bc1_colors(&block[8..16], false);
    let bits = u32::from_le_bytes([block[12], block[13], block[14], block[15]]);
    let mut out = [[0u8; 4]; 16];
    for (i, px) in out.iter_mut().enumerate() {
        let mut c = palette[((bits >> (i * 2)) & 0x3) as usize];
        c[3] = alphas[i];
        *px = c;
    }
    out
}

fn decode_bc4_block(block: &[u8]) -> [[u8; 4]; 16] {
    let reds = decode_bc4_channel(block);
    let mut out = [[0u8; 4]; 16];
    for i in 0..16 {
        let r = reds[i];
        out[i] = [r, r, r, 255];
    }
    out
}

fn decode_bc5_block(block: &[u8]) -> [[u8; 4]; 16] {
    let reds = decode_bc4_channel(&block[0..8]);
    let greens = decode_bc4_channel(&block[8..16]);
    let mut out = [[0u8; 4]; 16];
    for i in 0..16 {
        let nx = (reds[i] as f32 / 127.5) - 1.0;
        let ny = (greens[i] as f32 / 127.5) - 1.0;
        let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
        out[i] = [reds[i], greens[i], ((nz * 0.5 + 0.5) * 255.0) as u8, 255];
    }
    out
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> BitReader<'a> {
    fn read(&mut self, bits: usize) -> u32 {
        let mut val = 0u32;
        for i in 0..bits {
            let bit_pos = self.pos + i;
            let byte = self.data.get(bit_pos / 8).copied().unwrap_or(0);
            val |= (((byte >> (bit_pos % 8)) & 1) as u32) << i;
        }
        self.pos += bits;
        val
    }
}

const BC7_WEIGHT2: [u32; 4] = [0, 21, 43, 64];
const BC7_WEIGHT3: [u32; 8] = [0, 9, 18, 27, 37, 46, 55, 64];
const BC7_WEIGHT4: [u32; 16] = [
    0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64,
];

fn expand_endpoint(v: u32, bits: u32) -> u8 {
    let shift = 8 - bits;
    let expanded = (v << shift) | (v >> bits.saturating_sub(shift));
    expanded.min(255) as u8
}

fn lerp_u8(e0: u8, e1: u8, weight: u32) -> u8 {
    (((64 - weight) * e0 as u32 + weight * e1 as u32 + 32) >> 6).min(255) as u8
}

fn apply_bc7_rotation(mut px: [u8; 4], rotation: u32) -> [u8; 4] {
    match rotation {
        1 => px.swap(0, 3),
        2 => px.swap(1, 3),
        3 => px.swap(2, 3),
        _ => {}
    }
    px
}

/// Decodes a BC7 block with exact single-subset modes 4, 5, and 6 (and safe endpoint-0
/// fallback for multi-subset modes 0..3 and 7 so no garbage or panics occur).
fn decode_bc7_block(block: &[u8]) -> [[u8; 4]; 16] {
    let first = block[0];
    let mode = first.trailing_zeros();
    if mode >= 8 {
        return [[0, 0, 0, 255]; 16];
    }

    let mut r = BitReader {
        data: block,
        pos: (mode + 1) as usize,
    };

    match mode {
        4 => {
            let rot = r.read(2);
            let idx_mode = r.read(1);
            let mut rgb = [[0u8; 3]; 2];
            for ch in 0..3 {
                rgb[0][ch] = expand_endpoint(r.read(5), 5);
                rgb[1][ch] = expand_endpoint(r.read(5), 5);
            }
            let a0 = expand_endpoint(r.read(6), 6);
            let a1 = expand_endpoint(r.read(6), 6);

            let mut primary_idx = [0usize; 16];
            for (i, slot) in primary_idx.iter_mut().enumerate() {
                *slot = r.read(if i == 0 { 1 } else { 2 }) as usize;
            }
            let mut secondary_idx = [0usize; 16];
            for (i, slot) in secondary_idx.iter_mut().enumerate() {
                *slot = r.read(if i == 0 { 2 } else { 3 }) as usize;
            }

            let mut out = [[0u8; 4]; 16];
            for i in 0..16 {
                let (cw, aw) = if idx_mode == 0 {
                    (BC7_WEIGHT2[primary_idx[i]], BC7_WEIGHT3[secondary_idx[i]])
                } else {
                    (BC7_WEIGHT3[secondary_idx[i]], BC7_WEIGHT2[primary_idx[i]])
                };
                out[i] = apply_bc7_rotation(
                    [
                        lerp_u8(rgb[0][0], rgb[1][0], cw),
                        lerp_u8(rgb[0][1], rgb[1][1], cw),
                        lerp_u8(rgb[0][2], rgb[1][2], cw),
                        lerp_u8(a0, a1, aw),
                    ],
                    rot,
                );
            }
            out
        }
        5 => {
            let rot = r.read(2);
            let mut rgb = [[0u8; 3]; 2];
            for ch in 0..3 {
                rgb[0][ch] = expand_endpoint(r.read(7), 7);
                rgb[1][ch] = expand_endpoint(r.read(7), 7);
            }
            let a0 = r.read(8) as u8;
            let a1 = r.read(8) as u8;
            let mut c_idx = [0usize; 16];
            for (i, slot) in c_idx.iter_mut().enumerate() {
                *slot = r.read(if i == 0 { 1 } else { 2 }) as usize;
            }
            let mut a_idx = [0usize; 16];
            for (i, slot) in a_idx.iter_mut().enumerate() {
                *slot = r.read(if i == 0 { 1 } else { 2 }) as usize;
            }
            let mut out = [[0u8; 4]; 16];
            for i in 0..16 {
                let cw = BC7_WEIGHT2[c_idx[i]];
                let aw = BC7_WEIGHT2[a_idx[i]];
                out[i] = apply_bc7_rotation(
                    [
                        lerp_u8(rgb[0][0], rgb[1][0], cw),
                        lerp_u8(rgb[0][1], rgb[1][1], cw),
                        lerp_u8(rgb[0][2], rgb[1][2], cw),
                        lerp_u8(a0, a1, aw),
                    ],
                    rot,
                );
            }
            out
        }
        6 => {
            let mut rgba_raw = [[0u32; 4]; 2];
            for ch in 0..4 {
                rgba_raw[0][ch] = r.read(7);
                rgba_raw[1][ch] = r.read(7);
            }
            let p0 = r.read(1);
            let p1 = r.read(1);
            let e0 = [
                ((rgba_raw[0][0] << 1) | p0) as u8,
                ((rgba_raw[0][1] << 1) | p0) as u8,
                ((rgba_raw[0][2] << 1) | p0) as u8,
                ((rgba_raw[0][3] << 1) | p0) as u8,
            ];
            let e1 = [
                ((rgba_raw[1][0] << 1) | p1) as u8,
                ((rgba_raw[1][1] << 1) | p1) as u8,
                ((rgba_raw[1][2] << 1) | p1) as u8,
                ((rgba_raw[1][3] << 1) | p1) as u8,
            ];
            let mut out = [[0u8; 4]; 16];
            for (i, px) in out.iter_mut().enumerate() {
                let idx = r.read(if i == 0 { 3 } else { 4 }) as usize;
                let w = BC7_WEIGHT4[idx];
                *px = [
                    lerp_u8(e0[0], e1[0], w),
                    lerp_u8(e0[1], e1[1], w),
                    lerp_u8(e0[2], e1[2], w),
                    lerp_u8(e0[3], e1[3], w),
                ];
            }
            out
        }
        0 | 1 | 2 | 3 | 7 => {
            let (part_bits, subsets, color_bits, has_alpha) = match mode {
                0 => (4, 3, 4, false),
                1 => (6, 2, 6, false),
                2 => (6, 3, 5, false),
                3 => (6, 2, 7, false),
                _ => (6, 2, 5, true),
            };
            let _part = r.read(part_bits);
            let ep_count = subsets * 2;
            let mut ch_vals = [[0u32; 4]; 6];
            for ch in 0..if has_alpha { 4 } else { 3 } {
                for ep in ch_vals.iter_mut().take(ep_count) {
                    ep[ch] = r.read(color_bits);
                }
            }
            let cb = color_bits as u32;
            let c0 = [
                expand_endpoint(ch_vals[0][0], cb),
                expand_endpoint(ch_vals[0][1], cb),
                expand_endpoint(ch_vals[0][2], cb),
                if has_alpha {
                    expand_endpoint(ch_vals[0][3], cb)
                } else {
                    255
                },
            ];
            let c1 = [
                expand_endpoint(ch_vals[1][0], cb),
                expand_endpoint(ch_vals[1][1], cb),
                expand_endpoint(ch_vals[1][2], cb),
                if has_alpha {
                    expand_endpoint(ch_vals[1][3], cb)
                } else {
                    255
                },
            ];
            let avg = [
                ((c0[0] as u32 + c1[0] as u32) / 2) as u8,
                ((c0[1] as u32 + c1[1] as u32) / 2) as u8,
                ((c0[2] as u32 + c1[2] as u32) / 2) as u8,
                ((c0[3] as u32 + c1[3] as u32) / 2) as u8,
            ];
            [avg; 16]
        }
        _ => [[0, 0, 0, 255]; 16],
    }
}

/// Downsamples an RGBA8 image preserving aspect ratio when larger than `(max_w, max_h)`.
pub fn downsample_rgba8(
    width: u32,
    height: u32,
    rgba: &[u8],
    max_w: u32,
    max_h: u32,
) -> (u32, u32, Vec<u8>) {
    if width <= max_w && height <= max_h {
        return (width, height, rgba.to_vec());
    }
    let scale = (max_w as f32 / width as f32).min(max_h as f32 / height as f32);
    let dst_w = ((width as f32 * scale).round() as u32).max(1);
    let dst_h = ((height as f32 * scale).round() as u32).max(1);
    let mut out = vec![0u8; (dst_w as usize) * (dst_h as usize) * 4];

    for dy in 0..dst_h {
        let sy0 = (dy * height) / dst_h;
        let sy1 = (((dy + 1) * height) / dst_h).max(sy0 + 1).min(height);
        for dx in 0..dst_w {
            let sx0 = (dx * width) / dst_w;
            let sx1 = (((dx + 1) * width) / dst_w).max(sx0 + 1).min(width);
            let mut sum = [0u32; 4];
            let mut count = 0u32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let idx = ((sy * width + sx) * 4) as usize;
                    sum[0] += rgba[idx] as u32;
                    sum[1] += rgba[idx + 1] as u32;
                    sum[2] += rgba[idx + 2] as u32;
                    sum[3] += rgba[idx + 3] as u32;
                    count += 1;
                }
            }
            let dst = ((dy * dst_w + dx) * 4) as usize;
            let c = count.max(1);
            out[dst] = (sum[0] / c) as u8;
            out[dst + 1] = (sum[1] / c) as u8;
            out[dst + 2] = (sum[2] / c) as u8;
            out[dst + 3] = (sum[3] / c) as u8;
        }
    }
    (dst_w, dst_h, out)
}

/// Encodes tightly packed RGBA8 pixels into a compact PNG byte buffer.
pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    if width == 0 || height == 0 || rgba.len() < expected {
        return None;
    }

    let row_bytes = (width as usize) * 4;
    let mut raw = Vec::with_capacity((row_bytes + 1) * height as usize);
    for y in 0..height as usize {
        raw.push(0u8);
        let start = y * row_bytes;
        raw.extend_from_slice(&rgba[start..start + row_bytes]);
    }

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&raw).ok()?;
    let compressed = encoder.finish().ok()?;

    let mut out = Vec::with_capacity(64 + compressed.len());
    out.extend_from_slice(&PNG_SIGNATURE);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 6;
    write_png_chunk(&mut out, b"IHDR", &ihdr);
    write_png_chunk(&mut out, b"IDAT", &compressed);
    write_png_chunk(&mut out, b"IEND", &[]);
    Some(out)
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc = crc32_update(0xFFFF_FFFF, chunk_type);
    crc = crc32_update(crc, data) ^ 0xFFFF_FFFF;
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    crc
}

fn read_u32_le(bytes: &[u8], off: usize) -> Option<u32> {
    let s = bytes.get(off..off + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashfs::test_helpers::build_synthetic_hashfs_v2;
    use std::fs;

    fn make_dx9_header(width: u32, height: u32, fourcc: Option<[u8; 4]>, bgra: bool) -> Vec<u8> {
        let mut buf = vec![0u8; DDS_MIN_SIZE];
        buf[0..4].copy_from_slice(&DDS_MAGIC.to_le_bytes());
        buf[4..8].copy_from_slice(&(DDS_HEADER_SIZE as u32).to_le_bytes());
        buf[8..12].copy_from_slice(&0x1007u32.to_le_bytes());
        buf[12..16].copy_from_slice(&height.to_le_bytes());
        buf[16..20].copy_from_slice(&width.to_le_bytes());
        buf[76..80].copy_from_slice(&32u32.to_le_bytes());
        if let Some(cc) = fourcc {
            buf[80..84].copy_from_slice(&DDPF_FOURCC.to_le_bytes());
            buf[84..88].copy_from_slice(&cc);
        } else {
            buf[80..84].copy_from_slice(&(DDPF_RGB | 1).to_le_bytes());
            buf[88..92].copy_from_slice(&32u32.to_le_bytes());
            if bgra {
                buf[92..96].copy_from_slice(&0x00FF_0000u32.to_le_bytes());
                buf[96..100].copy_from_slice(&0x0000_FF00u32.to_le_bytes());
                buf[100..104].copy_from_slice(&0x0000_00FFu32.to_le_bytes());
            } else {
                buf[92..96].copy_from_slice(&0x0000_00FFu32.to_le_bytes());
                buf[96..100].copy_from_slice(&0x0000_FF00u32.to_le_bytes());
                buf[100..104].copy_from_slice(&0x00FF_0000u32.to_le_bytes());
            }
            buf[104..108].copy_from_slice(&0xFF00_0000u32.to_le_bytes());
        }
        buf
    }

    fn make_dx10_dds(width: u32, height: u32, dxgi: u32, payload: &[u8]) -> Vec<u8> {
        let mut buf = vec![0u8; DDS_MIN_SIZE + DX10_HEADER_SIZE];
        buf[0..4].copy_from_slice(&DDS_MAGIC.to_le_bytes());
        buf[4..8].copy_from_slice(&(DDS_HEADER_SIZE as u32).to_le_bytes());
        buf[8..12].copy_from_slice(&0x1007u32.to_le_bytes());
        buf[12..16].copy_from_slice(&height.to_le_bytes());
        buf[16..20].copy_from_slice(&width.to_le_bytes());
        buf[76..80].copy_from_slice(&32u32.to_le_bytes());
        buf[80..84].copy_from_slice(&DDPF_FOURCC.to_le_bytes());
        buf[84..88].copy_from_slice(b"DX10");
        buf[128..132].copy_from_slice(&dxgi.to_le_bytes());
        buf[132..136].copy_from_slice(&3u32.to_le_bytes());
        buf[140..144].copy_from_slice(&1u32.to_le_bytes());
        buf.extend_from_slice(payload);
        buf
    }

    #[test]
    fn decodes_bgra8_bc1_bc3_bc5_and_bc7_mode6() {
        // BGRA8: blue=10, green=20, red=30, alpha=255 -> RGBA [30,20,10,255].
        let mut bgra = make_dx9_header(2, 2, None, true);
        for _ in 0..4 {
            bgra.extend_from_slice(&[10, 20, 30, 255]);
        }
        let (w, h, px) = decode_dds_to_rgba8(&bgra).expect("bgra decode");
        assert_eq!((w, h), (2, 2));
        assert_eq!(&px[0..4], &[30, 20, 10, 255]);

        // BC1 pure red block (c0=0xF800, c1=0x0000, all indices=0).
        let mut bc1 = make_dx9_header(4, 4, Some(*b"DXT1"), false);
        bc1.extend_from_slice(&0xF800u16.to_le_bytes());
        bc1.extend_from_slice(&0x0000u16.to_le_bytes());
        bc1.extend_from_slice(&0u32.to_le_bytes());
        let (_, _, px1) = decode_dds_to_rgba8(&bc1).expect("bc1 decode");
        assert_eq!(&px1[0..4], &[255, 0, 0, 255]);

        // BC3 opaque green block (alpha=255, c0=0x07E0).
        let mut bc3 = make_dx9_header(4, 4, Some(*b"DXT5"), false);
        bc3.extend_from_slice(&[255, 255, 0, 0, 0, 0, 0, 0]);
        bc3.extend_from_slice(&0x07E0u16.to_le_bytes());
        bc3.extend_from_slice(&0x0000u16.to_le_bytes());
        bc3.extend_from_slice(&0u32.to_le_bytes());
        let (_, _, px3) = decode_dds_to_rgba8(&bc3).expect("bc3 decode");
        assert_eq!(&px3[0..4], &[0, 255, 0, 255]);

        // BC5 normal block (R=128, G=128 -> B~255).
        let mut bc5 = make_dx9_header(4, 4, Some(*b"ATI2"), false);
        bc5.extend_from_slice(&[128, 128, 0, 0, 0, 0, 0, 0]);
        bc5.extend_from_slice(&[128, 128, 0, 0, 0, 0, 0, 0]);
        let (_, _, px5) = decode_dds_to_rgba8(&bc5).expect("bc5 decode");
        assert_eq!(px5[0], 128);
        assert_eq!(px5[1], 128);
        assert!(px5[2] >= 250);

        // BC7 mode 6 (bit 6 set = 0x40), all zeros except endpoints.
        let mut bc7_block = [0u8; 16];
        bc7_block[0] = 0x40;
        let bc7 = make_dx10_dds(4, 4, 99, &bc7_block);
        let (_, _, px7) = decode_dds_to_rgba8(&bc7).expect("bc7 decode");
        assert_eq!(px7.len(), 64);
    }

    #[test]
    fn resolves_mat_tobj_dds_icon_and_caches_png() {
        let dir = tempfile::tempdir().unwrap();
        let scs_path = dir.path().join("icons.scs");

        let mut dds = make_dx9_header(256, 64, None, true);
        for _ in 0..(256 * 64) {
            dds.extend_from_slice(&[20, 140, 255, 255]);
        }
        let mat = br#"material : "ui" {
    texture : "paint1.tobj"
    texture_name : "texture"
}"#;
        let tobj = b"map 2d\n    paint1.dds\n";

        fs::write(
            &scs_path,
            build_synthetic_hashfs_v2(&[
                (
                    "material/ui/accessory/truck/volvo/f_bumper/paint1.mat",
                    mat,
                ),
                (
                    "material/ui/accessory/truck/volvo/f_bumper/paint1.tobj",
                    tobj,
                ),
                (
                    "material/ui/accessory/truck/volvo/f_bumper/paint1.dds",
                    &dds,
                ),
            ]),
        )
        .unwrap();

        let mut vfs = ScsVfs::new();
        vfs.mount(crate::ScsArchive::open(&scs_path).unwrap());

        let mut cache = IconCache::new(64 * 1024);
        let png = cache
            .get_or_load_png(&mut vfs, "truck/volvo/f_bumper/paint1")
            .unwrap()
            .expect("icon png resolved");
        assert!(png.starts_with(&PNG_SIGNATURE));
        assert_eq!(cache.stats().misses, 1);

        let png2 = cache
            .get_or_load_png(&mut vfs, "truck/volvo/f_bumper/paint1")
            .unwrap()
            .expect("cache hit");
        assert_eq!(png, png2);
        assert_eq!(cache.stats().hits, 1);

        let missing = cache
            .get_or_load_png(&mut vfs, "truck/volvo/nonexistent")
            .unwrap();
        assert!(missing.is_none());
    }
}
