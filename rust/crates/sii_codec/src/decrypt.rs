//! Decoders for text, `3nK`, `ScsC` (AES-256-CBC + zlib), and `BSII` SII payloads.

use std::io::Read;

use aes::Aes256;
use aes::cipher::{BlockDecrypt, KeyInit, generic_array::GenericArray};
use flate2::read::ZlibDecoder;

use crate::bsii::decode_bsii_to_text;
use crate::{SiiError, SiiFormat, detect_format};

/// Static AES-256 key used by ETS2/ATS `ScsC` encrypted save containers.
///
/// Matches the widely documented community key (TheLazyTomcat `SII_Decrypt`).
pub const SCSC_AES_KEY: [u8; 32] = [
    0x2a, 0x5f, 0xcb, 0x17, 0x91, 0xd2, 0x2f, 0xb6, 0x02, 0x45, 0xb3, 0xd8, 0x36, 0x9e, 0xd0, 0xb2,
    0xc2, 0x73, 0x71, 0x56, 0x3f, 0xbf, 0x1f, 0x3c, 0x9e, 0xdf, 0x6b, 0x11, 0x82, 0x5a, 0x5d, 0x0a,
];

const SCSC_HEADER_LEN: usize = 56;
const SCSC_IV_OFFSET: usize = 36;
const SCSC_SIZE_OFFSET: usize = 52;
const AES_BLOCK_SIZE: usize = 16;

const NK3_MAGIC: &[u8; 4] = b"3nK\x01";

/// Computes the 256-byte SCS `3nK` XOR key table derived from TheLazyTomcat `3nK_Transcode`.
///
/// Formula: `KEY[i] = (((i << 2) ^ !i) << 3) ^ i` (wrapping 8-bit arithmetic).
const fn build_nk3_key_table() -> [u8; 256] {
    let mut table = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        let b = i as u8;
        table[i] = (b.wrapping_shl(2) ^ !b).wrapping_shl(3) ^ b;
        i += 1;
    }
    table
}

/// Verified 256-byte SCS `3nK` key lookup table.
pub const NK3_KEY_TABLE: [u8; 256] = build_nk3_key_table();

/// Decodes raw bytes of any text, `3nK`, `ScsC`, or `BSII` `.sii`/`.sui` file into UTF-8.
///
/// Plain `.sui` include fragments (which do not start with `SiiNunit`) are accepted directly.
pub fn decode_sii_to_text(bytes: &[u8]) -> Result<String, SiiError> {
    let (text, _) = decode_sii_with_format(bytes)?;
    Ok(text)
}

/// Decodes an SII buffer to UTF-8 text while also reporting the outermost detected format.
pub fn decode_sii_with_format(bytes: &[u8]) -> Result<(String, SiiFormat), SiiError> {
    let outer_format = detect_format(bytes).unwrap_or(SiiFormat::Text);
    let mut current = decode_sii_bytes(bytes)?;
    for _ in 0..4 {
        let trimmed = current.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&current);
        if detect_format(trimmed) == Some(SiiFormat::BinaryBsii) {
            let text = decode_bsii_to_text(trimmed)?;
            return Ok((text, outer_format));
        }
        if trimmed.starts_with(b"ScsC") || trimmed.starts_with(NK3_MAGIC) {
            current = decode_sii_bytes(trimmed)?;
            continue;
        }
        let text = match std::str::from_utf8(trimmed) {
            Ok(valid) => valid.to_owned(),
            Err(_) => String::from_utf8_lossy(trimmed).into_owned(),
        };
        return Ok((text, outer_format));
    }
    Err(SiiError::InvalidData(
        "exceeded maximum SII wrapper nesting depth".to_owned(),
    ))
}

/// Unwraps `ScsC` and `3nK` layers iteratively until plain text or `BSII` bytes remain.
pub fn decode_sii_bytes(bytes: &[u8]) -> Result<Vec<u8>, SiiError> {
    let mut current = bytes.to_vec();
    for _ in 0..4 {
        let trimmed = current.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&current);
        if trimmed.starts_with(b"ScsC") {
            current = decrypt_scsc_with_key(trimmed, &SCSC_AES_KEY)?;
        } else if trimmed.starts_with(NK3_MAGIC) {
            current = decode_3nk(trimmed)?;
        } else {
            return Ok(current);
        }
    }
    Err(SiiError::InvalidData(
        "exceeded maximum SII wrapper nesting depth".to_owned(),
    ))
}

/// Decrypts an `ScsC` container (AES-256-CBC + PKCS#7 unpad + zlib inflate) using `key`.
pub fn decrypt_scsc_with_key(bytes: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, SiiError> {
    if !bytes.starts_with(b"ScsC") {
        return Err(SiiError::InvalidData("missing ScsC header".to_owned()));
    }
    if bytes.len() < SCSC_HEADER_LEN + AES_BLOCK_SIZE {
        return Err(SiiError::InvalidData(
            "ScsC payload shorter than header + one AES block".to_owned(),
        ));
    }

    let iv = &bytes[SCSC_IV_OFFSET..SCSC_IV_OFFSET + AES_BLOCK_SIZE];
    let expected_size = u32::from_le_bytes([
        bytes[SCSC_SIZE_OFFSET],
        bytes[SCSC_SIZE_OFFSET + 1],
        bytes[SCSC_SIZE_OFFSET + 2],
        bytes[SCSC_SIZE_OFFSET + 3],
    ]) as usize;

    let ciphertext = &bytes[SCSC_HEADER_LEN..];
    if !ciphertext.len().is_multiple_of(AES_BLOCK_SIZE) {
        return Err(SiiError::InvalidData(
            "ScsC ciphertext length is not a multiple of 16 bytes".to_owned(),
        ));
    }

    let cipher = Aes256::new(GenericArray::from_slice(key));
    let mut plain = ciphertext.to_vec();
    let mut prev_block = [0u8; AES_BLOCK_SIZE];
    prev_block.copy_from_slice(iv);

    for chunk in plain.chunks_exact_mut(AES_BLOCK_SIZE) {
        let mut next_prev = [0u8; AES_BLOCK_SIZE];
        next_prev.copy_from_slice(chunk);

        let block = GenericArray::from_mut_slice(chunk);
        cipher.decrypt_block(block);

        for (b, p) in chunk.iter_mut().zip(prev_block.iter()) {
            *b ^= *p;
        }
        prev_block = next_prev;
    }

    // ETS2 ScsC containers may use PKCS#7 padding or raw/zero block padding around the zlib stream.
    // Try stripping valid PKCS#7 padding first; otherwise pass the full decrypted buffer to zlib,
    // which stops cleanly at the stream terminator (and validates Adler-32).
    if let Some(&pad_byte) = plain.last() {
        let pad_len = pad_byte as usize;
        if pad_len > 0
            && pad_len <= AES_BLOCK_SIZE
            && pad_len <= plain.len()
            && plain[plain.len() - pad_len..]
                .iter()
                .all(|&b| b as usize == pad_len)
        {
            plain.truncate(plain.len() - pad_len);
        }
    }

    let mut decoder = ZlibDecoder::new(&plain[..]);
    let mut inflated = Vec::with_capacity(expected_size.min(64 * 1024 * 1024));
    decoder.read_to_end(&mut inflated).map_err(|e| {
        let head_hex: Vec<String> = plain.iter().take(8).map(|b| format!("{b:02x}")).collect();
        SiiError::InvalidData(format!(
            "ScsC zlib decompression failed: {e} (decrypted head: {}, len: {}, expected: {expected_size})",
            head_hex.join(" "),
            plain.len()
        ))
    })?;

    Ok(inflated)
}

/// Decodes a `3nK\x01` obfuscated SII buffer into raw plaintext bytes.
///
/// Header layout:
/// - `[0..4]`: `b"3nK\x01"`
/// - `[4]`: reserved/version byte
/// - `[5]`: seed byte
/// - `[6..]`: XOR-transformed payload bytes (`byte ^= NK3_KEY_TABLE[(seed + j) & 0xFF]`)
pub fn decode_3nk(bytes: &[u8]) -> Result<Vec<u8>, SiiError> {
    if bytes.len() < 6 || !bytes.starts_with(NK3_MAGIC) {
        return Err(SiiError::InvalidData("invalid 3nK header".to_owned()));
    }
    let seed = bytes[5];
    let payload = &bytes[6..];
    let mut out = Vec::with_capacity(payload.len());
    for (idx, &byte) in payload.iter().enumerate() {
        let key_idx = seed.wrapping_add((idx & 0xFF) as u8) as usize;
        out.push(byte ^ NK3_KEY_TABLE[key_idx]);
    }
    Ok(out)
}

/// Encodes raw bytes using SCS `3nK\x01` obfuscation with the given `seed` (primarily for tests).
pub fn encode_3nk(plain: &[u8], seed: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(6 + plain.len());
    out.extend_from_slice(NK3_MAGIC);
    out.push(0);
    out.push(seed);
    for (idx, &byte) in plain.iter().enumerate() {
        let key_idx = seed.wrapping_add((idx & 0xFF) as u8) as usize;
        out.push(byte ^ NK3_KEY_TABLE[key_idx]);
    }
    out
}
