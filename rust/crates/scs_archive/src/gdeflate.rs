//! Pure-Rust Microsoft DirectStorage GDeflate decompressor for SCS HashFS v2 textures.
//!
//! ETS2/ATS 1.50+ stores `.tobj` texture payloads (`meta_type == 0x84`, `compression == 3`)
//! compressed as DirectStorage GDeflate tile streams (magic `0x04 0xFB`).

use std::path::Path;

use crate::error::ArchiveError;

const GDEFLATE_ID: u8 = 0x04;
const GDEFLATE_MAGIC: u8 = GDEFLATE_ID ^ 0xFF; // 0xFB
const NUM_STREAMS: usize = 32;
const DEFAULT_TILE_SIZE: usize = 65_536;
const MAX_CODE_BITS: usize = 15;

const PRECODE_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 3,
];

const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 16,
];

const DIST_BASE: [u16; 32] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577, 32769, 49153,
];

const DIST_EXTRA: [u8; 32] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13, 14, 14,
];

/// Decompresses a DirectStorage GDeflate tile stream into raw bytes.
pub fn decompress_gdeflate(
    input: &[u8],
    expected_uncomp_size: usize,
    archive_path: &Path,
) -> Result<Vec<u8>, ArchiveError> {
    let err = |reason: String| ArchiveError::Decompress {
        path: archive_path.to_path_buf(),
        reason,
    };

    if input.len() < 8 {
        return Err(err("GDeflate stream shorter than 8-byte header".to_owned()));
    }
    if input[0] != GDEFLATE_ID || input[1] != GDEFLATE_MAGIC {
        return Err(err(format!(
            "invalid GDeflate magic {:02X} {:02X}",
            input[0], input[1]
        )));
    }

    let num_tiles = u16::from_le_bytes([input[2], input[3]]) as usize;
    if num_tiles == 0 {
        return Ok(Vec::new());
    }

    let flags = u32::from_le_bytes([input[4], input[5], input[6], input[7]]);
    let tile_size_idx = flags & 0x3;
    if tile_size_idx != 1 {
        return Err(err(format!(
            "unsupported GDeflate tile_size_idx {tile_size_idx}"
        )));
    }
    let last_tile_raw = ((flags >> 2) & 0x3_FFFF) as usize;
    let last_tile_uncomp = if last_tile_raw == 0 {
        DEFAULT_TILE_SIZE
    } else {
        last_tile_raw
    };

    let header_end = 8usize
        .checked_add(num_tiles.saturating_mul(4))
        .ok_or_else(|| err("GDeflate tile table overflow".to_owned()))?;
    if input.len() < header_end {
        return Err(err("GDeflate tile offset table truncated".to_owned()));
    }

    let mut tile_offsets = Vec::with_capacity(num_tiles);
    for i in 0..num_tiles {
        let pos = 8 + i * 4;
        tile_offsets.push(u32::from_le_bytes([
            input[pos],
            input[pos + 1],
            input[pos + 2],
            input[pos + 3],
        ]) as usize);
    }

    let total_uncomp = (num_tiles - 1)
        .saturating_mul(DEFAULT_TILE_SIZE)
        .saturating_add(last_tile_uncomp);
    let capacity = expected_uncomp_size.max(total_uncomp).min(256 * 1024 * 1024);
    let mut output = Vec::with_capacity(capacity);

    let tile_data = &input[header_end..];
    for tile_idx in 0..num_tiles {
        let (start, end) = if num_tiles == 1 {
            (0usize, tile_offsets[0])
        } else if tile_idx == 0 {
            (0usize, tile_offsets[1])
        } else if tile_idx + 1 < num_tiles {
            (tile_offsets[tile_idx], tile_offsets[tile_idx + 1])
        } else {
            let s = tile_offsets[tile_idx];
            (s, s.saturating_add(tile_offsets[0]))
        };

        if start > end || end > tile_data.len() {
            return Err(err(format!(
                "GDeflate tile {tile_idx} range {start}..{end} out of bounds (len={})",
                tile_data.len()
            )));
        }

        let tile_expected = if tile_idx + 1 == num_tiles {
            last_tile_uncomp
        } else {
            DEFAULT_TILE_SIZE
        };
        decompress_tile(&tile_data[start..end], tile_expected, &mut output, archive_path)?;
    }

    Ok(output)
}

/// 32-lane interleaved bit reader matching Microsoft DirectStorage GDeflate.
struct GDeflateBitReader<'a> {
    data: &'a [u8],
    pos: usize,
    lanes: [u64; NUM_STREAMS],
    bits: [u32; NUM_STREAMS],
}

impl<'a> GDeflateBitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        let mut reader = Self {
            data,
            pos: 0,
            lanes: [0u64; NUM_STREAMS],
            bits: [0u32; NUM_STREAMS],
        };
        // DirectStorage GDeflate initializes all 32 sub-streams with 64 bits (two 32-bit waves).
        for lane in 0..NUM_STREAMS {
            let word = reader.read_u32_le() as u64;
            reader.lanes[lane] = word;
            reader.bits[lane] = 32;
        }
        for lane in 0..NUM_STREAMS {
            let word = reader.read_u32_le() as u64;
            reader.lanes[lane] |= word << 32;
            reader.bits[lane] = 64;
        }
        reader
    }

    #[inline]
    fn read_u32_le(&mut self) -> u32 {
        if self.pos + 4 <= self.data.len() {
            let v = u32::from_le_bytes([
                self.data[self.pos],
                self.data[self.pos + 1],
                self.data[self.pos + 2],
                self.data[self.pos + 3],
            ]);
            self.pos += 4;
            v
        } else if self.pos < self.data.len() {
            let mut tmp = [0u8; 4];
            let avail = self.data.len() - self.pos;
            tmp[..avail].copy_from_slice(&self.data[self.pos..]);
            self.pos = self.data.len();
            u32::from_le_bytes(tmp)
        } else {
            0
        }
    }

    #[inline]
    fn refill_lane(&mut self, lane: usize) {
        if self.bits[lane] < 32 {
            let word = self.read_u32_le() as u64;
            self.lanes[lane] |= word << self.bits[lane];
            self.bits[lane] += 32;
        }
    }

    #[inline]
    fn refill_all_lanes(&mut self) {
        for lane in 0..NUM_STREAMS {
            self.refill_lane(lane);
        }
    }

    #[inline]
    fn peek_bits(&self, lane: usize, count: u32) -> u32 {
        if count == 0 {
            return 0;
        }
        (self.lanes[lane] & ((1u64 << count) - 1)) as u32
    }

    #[inline]
    fn consume_bits(&mut self, lane: usize, count: u32) {
        self.lanes[lane] >>= count;
        self.bits[lane] = self.bits[lane].saturating_sub(count);
    }

    #[inline]
    fn read_bits_lane0(&mut self, count: u32) -> u32 {
        if self.bits[0] < count {
            self.refill_lane(0);
        }
        let v = self.peek_bits(0, count);
        self.consume_bits(0, count);
        v
    }

    #[inline]
    fn read_bits_lane(&mut self, lane: usize, count: u32) -> u32 {
        if count == 0 {
            return 0;
        }
        let v = self.peek_bits(lane, count);
        self.consume_bits(lane, count);
        v
    }
}

/// Canonical Huffman decoder using a flat lookup table (fast for <= 15-bit codes).
struct HuffmanTable {
    max_bits: u32,
    /// Packed entries: low 16 bits = symbol, high 16 bits = bit length (0 = invalid).
    table: Vec<u32>,
}

impl HuffmanTable {
    fn from_lengths(lengths: &[u8], archive_path: &Path) -> Result<Self, ArchiveError> {
        let mut bl_count = [0u32; MAX_CODE_BITS + 1];
        let mut max_bits = 0usize;
        for &len in lengths {
            let l = len as usize;
            if l > MAX_CODE_BITS {
                return Err(ArchiveError::Decompress {
                    path: archive_path.to_path_buf(),
                    reason: format!("Huffman code length {l} exceeds {MAX_CODE_BITS}"),
                });
            }
            if l > 0 {
                bl_count[l] += 1;
                if l > max_bits {
                    max_bits = l;
                }
            }
        }

        if max_bits == 0 {
            return Ok(Self {
                max_bits: 1,
                table: vec![0; 2],
            });
        }

        let mut next_code = [0u32; MAX_CODE_BITS + 1];
        let mut code = 0u32;
        for bits in 1..=max_bits {
            code = (code + bl_count[bits - 1]) << 1;
            next_code[bits] = code;
        }

        let table_size = 1usize << max_bits;
        let mut table = vec![0u32; table_size];

        for (sym, &len) in lengths.iter().enumerate() {
            let l = len as usize;
            if l == 0 {
                continue;
            }
            let c = next_code[l];
            next_code[l] += 1;

            // Reverse the `l` bits for LSB-first lookup.
            let rev = reverse_bits(c, l as u32) as usize;
            let entry = ((l as u32) << 16) | (sym as u32);
            let step = 1usize << l;
            let mut idx = rev;
            while idx < table_size {
                table[idx] = entry;
                idx += step;
            }
        }

        Ok(Self {
            max_bits: max_bits as u32,
            table,
        })
    }

    fn fixed_litlen(archive_path: &Path) -> Result<Self, ArchiveError> {
        let mut lengths = [0u8; 288];
        lengths[0..144].fill(8);
        lengths[144..256].fill(9);
        lengths[256..280].fill(7);
        lengths[280..288].fill(8);
        Self::from_lengths(&lengths, archive_path)
    }

    fn fixed_dist(archive_path: &Path) -> Result<Self, ArchiveError> {
        let lengths = [5u8; 32];
        Self::from_lengths(&lengths, archive_path)
    }

    #[inline]
    fn decode_lane(&self, br: &mut GDeflateBitReader<'_>, lane: usize, archive_path: &Path) -> Result<u16, ArchiveError> {
        let idx = br.peek_bits(lane, self.max_bits) as usize;
        let entry = self.table[idx];
        let len = entry >> 16;
        if len == 0 {
            return Err(ArchiveError::Decompress {
                path: archive_path.to_path_buf(),
                reason: format!("invalid GDeflate Huffman code at lane {lane}"),
            });
        }
        br.consume_bits(lane, len);
        Ok((entry & 0xFFFF) as u16)
    }
}

#[inline]
fn reverse_bits(mut val: u32, bits: u32) -> u32 {
    let mut rev = 0u32;
    for _ in 0..bits {
        rev = (rev << 1) | (val & 1);
        val >>= 1;
    }
    rev
}

fn decompress_tile(
    tile: &[u8],
    expected_size: usize,
    output: &mut Vec<u8>,
    archive_path: &Path,
) -> Result<(), ArchiveError> {
    let tile_start_out = output.len();
    let mut br = GDeflateBitReader::new(tile);

    let mut block_count = 0usize;
    loop {
        block_count += 1;
        if block_count > 1024 {
            return Err(ArchiveError::Decompress {
                path: archive_path.to_path_buf(),
                reason: "GDeflate exceeded max blocks per tile".to_owned(),
            });
        }
        br.refill_all_lanes();
        let bfinal = br.read_bits_lane0(1);
        let btype = br.read_bits_lane0(2);

        match btype {
            0 => {
                // Uncompressed block in GDeflate: 16-bit length in lane 0, then bytes in 32-lane rounds.
                let len = br.read_bits_lane0(16) as usize;
                let mut remaining = len;
                while remaining > 0 {
                    br.refill_all_lanes();
                    let batch = remaining.min(NUM_STREAMS);
                    for lane in 0..batch {
                        output.push(br.read_bits_lane(lane, 8) as u8);
                    }
                    remaining -= batch;
                }
            }
            1 | 2 => {
                let (litlen_table, dist_table) = if btype == 1 {
                    (
                        HuffmanTable::fixed_litlen(archive_path)?,
                        HuffmanTable::fixed_dist(archive_path)?,
                    )
                } else {
                    read_dynamic_huffman_tables(&mut br, archive_path)?
                };

                // DirectStorage GDeflate 32-lane staggered scheduler:
                // Each round, every active lane decodes exactly ONE Huffman symbol:
                // - if the lane decoded a match length in the previous round, it decodes `dist + extra_dist`;
                // - otherwise it decodes `litlen + extra_len`.
                // At the end of each round, all lanes with `bits <= 32` refill a 32-bit word.
                #[derive(Clone, Copy)]
                enum Token {
                    Literal(u8),
                    Match { len: usize, dist: usize },
                }

                let mut prev_tokens: Vec<Token> = Vec::with_capacity(NUM_STREAMS);
                let mut pending_dist: [Option<usize>; NUM_STREAMS] = [None; NUM_STREAMS];
                let mut eob = false;
                let mut rounds = 0usize;

                loop {
                    rounds += 1;
                    if rounds > expected_size + 64 {
                        return Err(ArchiveError::Decompress {
                            path: archive_path.to_path_buf(),
                            reason: "GDeflate round limit exceeded".to_owned(),
                        });
                    }
                    br.refill_all_lanes();

                    let mut curr_tokens: Vec<Token> = Vec::with_capacity(NUM_STREAMS);
                    let mut next_pending: [Option<usize>; NUM_STREAMS] = [None; NUM_STREAMS];
                    let mut any_next_pending = false;

                    for lane in 0..NUM_STREAMS {
                        if let Some(prev_idx) = pending_dist[lane].take() {
                            let dist_sym =
                                dist_table.decode_lane(&mut br, lane, archive_path)? as usize;
                            if dist_sym >= DIST_BASE.len() {
                                return Err(ArchiveError::Decompress {
                                    path: archive_path.to_path_buf(),
                                    reason: format!("invalid GDeflate distance symbol {dist_sym}"),
                                });
                            }
                            let extra_dist =
                                br.read_bits_lane(lane, DIST_EXTRA[dist_sym] as u32) as usize;
                            let dist = DIST_BASE[dist_sym] as usize + extra_dist;
                            if let Token::Match { len, .. } = prev_tokens[prev_idx] {
                                prev_tokens[prev_idx] = Token::Match { len, dist };
                            }
                        } else if !eob {
                            let sym = litlen_table.decode_lane(&mut br, lane, archive_path)?;
                            if sym < 256 {
                                curr_tokens.push(Token::Literal(sym as u8));
                            } else if sym == 256 {
                                eob = true;
                            } else {
                                let len_idx = (sym - 257) as usize;
                                if len_idx >= LENGTH_BASE.len() {
                                    return Err(ArchiveError::Decompress {
                                        path: archive_path.to_path_buf(),
                                        reason: format!("invalid GDeflate length symbol {sym}"),
                                    });
                                }
                                let extra_len =
                                    br.read_bits_lane(lane, LENGTH_EXTRA[len_idx] as u32) as usize;
                                let match_len = LENGTH_BASE[len_idx] as usize + extra_len;
                                let idx = curr_tokens.len();
                                curr_tokens.push(Token::Match {
                                    len: match_len,
                                    dist: 0,
                                });
                                next_pending[lane] = Some(idx);
                                any_next_pending = true;
                            }
                        }
                    }

                    // All pending matches in `prev_tokens` are now resolved; emit them.
                    for tok in prev_tokens.drain(..) {
                        match tok {
                            Token::Literal(b) => {
                                if output.len() - tile_start_out >= expected_size {
                                    return Err(ArchiveError::Decompress {
                                        path: archive_path.to_path_buf(),
                                        reason: format!("GDeflate literal overflow > {expected_size}"),
                                    });
                                }
                                output.push(b);
                            }
                            Token::Match { len, dist } => {
                                let tile_written = output.len() - tile_start_out;
                                if dist == 0 || dist > tile_written {
                                    return Err(ArchiveError::Decompress {
                                        path: archive_path.to_path_buf(),
                                        reason: format!(
                                            "GDeflate match len={len} dist={dist} exceeds tile output {tile_written}"
                                        ),
                                    });
                                }
                                let src_start = output.len() - dist;
                                if (output.len() - tile_start_out) + len > expected_size {
                                    return Err(ArchiveError::Decompress {
                                        path: archive_path.to_path_buf(),
                                        reason: format!(
                                            "GDeflate tile output overflow: {} + {len} > {expected_size}",
                                            output.len() - tile_start_out
                                        ),
                                    });
                                }
                                for i in 0..len {
                                    let b = output[src_start + i];
                                    output.push(b);
                                }
                            }
                        }
                    }

                    prev_tokens = curr_tokens;
                    pending_dist = next_pending;

                    if eob && !any_next_pending {
                        // Emit final literals (no matches remain).
                        for tok in prev_tokens.drain(..) {
                            if let Token::Literal(b) = tok {
                                output.push(b);
                            }
                        }
                        break;
                    }
                }
            }
            other => {
                return Err(ArchiveError::Decompress {
                    path: archive_path.to_path_buf(),
                    reason: format!("invalid GDeflate block type {other}"),
                });
            }
        }

        if bfinal != 0 {
            break;
        }
    }

    let produced = output.len() - tile_start_out;
    if produced != expected_size {
        return Err(ArchiveError::Decompress {
            path: archive_path.to_path_buf(),
            reason: format!("GDeflate tile produced {produced} bytes, expected {expected_size}"),
        });
    }
    Ok(())
}

fn read_dynamic_huffman_tables(
    br: &mut GDeflateBitReader<'_>,
    archive_path: &Path,
) -> Result<(HuffmanTable, HuffmanTable), ArchiveError> {
    let hlit = br.read_bits_lane0(5) as usize + 257;
    let hdist = br.read_bits_lane0(5) as usize + 1;
    let hclen = br.read_bits_lane0(4) as usize + 4;

    if hlit > 286 || hdist > 32 {
        return Err(ArchiveError::Decompress {
            path: archive_path.to_path_buf(),
            reason: format!("invalid GDeflate dynamic header: hlit={hlit}, hdist={hdist}"),
        });
    }

    // In DirectStorage GDeflate, the `hclen` 3-bit precode lengths are stored
    // one per sub-stream in lanes `0..hclen`.
    let mut precode_lens = [0u8; 19];
    for i in 0..hclen {
        precode_lens[PRECODE_ORDER[i]] = br.read_bits_lane(i, 3) as u8;
    }
    let precode_table = HuffmanTable::from_lengths(&precode_lens, archive_path)?;

    let total = hlit + hdist;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        br.refill_all_lanes();
        for lane in 0..NUM_STREAMS {
            if lengths.len() >= total {
                break;
            }
            let sym = precode_table.decode_lane(br, lane, archive_path)?;
            match sym {
                0..=15 => lengths.push(sym as u8),
                16 => {
                    let Some(&prev) = lengths.last() else {
                        return Err(ArchiveError::Decompress {
                            path: archive_path.to_path_buf(),
                            reason: "GDeflate repeat-previous with empty lengths".to_owned(),
                        });
                    };
                    let repeat = br.read_bits_lane(lane, 2) as usize + 3;
                    for _ in 0..repeat {
                        lengths.push(prev);
                    }
                }
                17 => {
                    let repeat = br.read_bits_lane(lane, 3) as usize + 3;
                    lengths.resize(lengths.len() + repeat, 0);
                }
                18 => {
                    let repeat = br.read_bits_lane(lane, 7) as usize + 11;
                    lengths.resize(lengths.len() + repeat, 0);
                }
                other => {
                    return Err(ArchiveError::Decompress {
                        path: archive_path.to_path_buf(),
                        reason: format!("invalid precode symbol {other}"),
                    });
                }
            }
        }
    }
    if lengths.len() != total {
        return Err(ArchiveError::Decompress {
            path: archive_path.to_path_buf(),
            reason: format!(
                "GDeflate dynamic lengths overflow: got {}, expected {total}",
                lengths.len()
            ),
        });
    }

    let litlen = HuffmanTable::from_lengths(&lengths[..hlit], archive_path)?;
    let dist = HuffmanTable::from_lengths(&lengths[hlit..], archive_path)?;
    Ok((litlen, dist))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_gdeflate_magic_and_short_header() {
        let p = Path::new("test.scs");
        assert!(decompress_gdeflate(&[0x04, 0xFB], 16, p).is_err());
        assert!(decompress_gdeflate(&[0x00, 0x00, 1, 0, 1, 0, 0, 0], 16, p).is_err());
    }

    #[test]
    fn decompresses_zero_tile_stream_to_empty() {
        let p = Path::new("test.scs");
        let stream = [0x04u8, 0xFB, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00];
        let out = decompress_gdeflate(&stream, 0, p).expect("zero tiles");
        assert!(out.is_empty());
    }
}
