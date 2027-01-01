//! Decoders for text, `3nK`, and `ScsC` (AES-256-CBC + zlib) SII payloads.

use std::io::Read;

use aes::Aes256;
use aes::cipher::{BlockDecrypt, KeyInit, generic_array::GenericArray};
use flate2::read::ZlibDecoder;

use crate::{SiiError, SiiFormat, detect_format};

/// Static AES-256 key used by ETS2/ATS `ScsC` encrypted save containers.
///
/// Matches the widely documented community key (TheLazyTomcat `SII_Decrypt`).
/// Verified in Phase 2 against a live encrypted `game.sii` save file.
pub const SCSC_AES_KEY: [u8; 32] = [
    0x2a, 0x5f, 0xcb, 0x17, 0x91, 0xd2, 0x2f, 0xb6, 0x02, 0x45, 0xb3, 0xd8, 0x36, 0x9e, 0xd0, 0xb2,
    0xc2, 0x73, 0x71, 0x56, 0x3f, 0xbe, 0xdf, 0x92, 0xa4, 0xd6, 0x01, 0xe5, 0x65, 0xe3, 0x31, 0x5d,
];

const SCSC_HEADER_LEN: usize = 56;
const SCSC_IV_OFFSET: usize = 36;
const SCSC_SIZE_OFFSET: usize = 52;
const AES_BLOCK_SIZE: usize = 16;

/// Seeded 256-byte XOR lookup table for SCS `3nK` encoded files.
///
/// Replaced with the verified 256-byte table once confirmed against a live
/// `3nK` sample from `base_cfg.scs` during Phase 1 validation.
const NK3_MAGIC: &[u8; 4] = b"3nK\x01";

/// Decodes raw bytes of any text, `3nK`, or `ScsC`-wrapped text `.sii`/`.sui` file into UTF-8.
///
/// Plain `.sui` include fragments (which do not start with `SiiNunit`) are accepted directly.
/// Binary `BSII` payloads return [`SiiError::UnsupportedFormat`] until Phase 2 decodes them.
pub fn decode_sii_to_text(bytes: &[u8]) -> Result<String, SiiError> {
    let decoded = decode_sii_bytes(bytes)?;
    let stripped = decoded.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&decoded);
    if detect_format(stripped) == Some(SiiFormat::BinaryBsii) {
        return Err(SiiError::UnsupportedFormat("BSII binary format requires Phase 2 decoder"));
    }
    match std::str::from_utf8(stripped) {
        Ok(text) => Ok(text.to_owned()),
        Err(_) => Ok(String::from_utf8_lossy(stripped).into_owned()),
    }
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
    Err(SiiError::InvalidData("exceeded maximum SII wrapper nesting depth".to_owned()))
}

/// Decrypts an `ScsC` container (AES-256-CBC + PKCS#7 unpad + zlib inflate) using `key`.
pub fn decrypt_scsc_with_key(bytes: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, SiiError> {
    if !bytes.starts_with(b"ScsC") {
        return Err(SiiError::InvalidData("missing ScsC header".to_owned()));
    }
    if bytes.len() < SCSC_HEADER_LEN + AES_BLOCK_SIZE {
        return Err(SiiError::InvalidData("ScsC payload shorter than header + one AES block".to_owned()));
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
        return Err(SiiError::InvalidData("ScsC ciphertext length is not a multiple of 16 bytes".to_owned()));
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

    let pad_len = *plain
        .last()
        .ok_or_else(|| SiiError::InvalidData("empty decrypted ScsC payload".to_owned()))?
        as usize;
    if pad_len == 0 || pad_len > AES_BLOCK_SIZE || pad_len > plain.len() {
        return Err(SiiError::InvalidData(format!("invalid PKCS#7 padding length: {pad_len}")));
    }
    if !plain[plain.len() - pad_len..].iter().all(|&b| b as usize == pad_len) {
        return Err(SiiError::InvalidData("invalid PKCS#7 padding bytes".to_owned()));
    }
    plain.truncate(plain.len() - pad_len);

    let mut decoder = ZlibDecoder::new(&plain[..]);
    let mut inflated = Vec::with_capacity(expected_size.min(64 * 1024 * 1024));
    decoder
        .read_to_end(&mut inflated)
        .map_err(|e| SiiError::InvalidData(format!("ScsC zlib decompression failed: {e}")))?;

    Ok(inflated)
}

/// Decodes a `3nK\x01` obfuscated SII buffer into raw plaintext bytes.
///
/// Header layout:
/// - `[0..4]`: `b"3nK\x01"`
/// - `[4]`: reserved/version byte
/// - `[5]`: seed byte
/// - `[6..]`: XOR-transformed payload bytes
///
/// Returns [`SiiError::UnsupportedFormat`] until the verified 256-byte SCS key table
/// is integrated and validated against live `base_cfg.scs` bytes in Phase 2.
pub fn decode_3nk(bytes: &[u8]) -> Result<Vec<u8>, SiiError> {
    if bytes.len() < 6 || !bytes.starts_with(NK3_MAGIC) {
        return Err(SiiError::InvalidData("invalid 3nK header".to_owned()));
    }
    Err(SiiError::UnsupportedFormat(
        "3nK key table not yet populated; scheduled for Phase 2 SII_Decrypt validation",
    ))
}
