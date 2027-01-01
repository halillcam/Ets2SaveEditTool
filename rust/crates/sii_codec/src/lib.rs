//! Lossless SII decryptor, AST parser, and serializer (Phase 1 decode helpers + Phase 2 AST).

pub mod decrypt;

use thiserror::Error;

pub use decrypt::{
    SCSC_AES_KEY, decode_3nk, decode_sii_bytes, decode_sii_to_text, decrypt_scsc_with_key,
};

/// Errors produced while decoding, parsing, or writing ETS2 SII save files.
#[derive(Debug, Error)]
pub enum SiiError {
    #[error("feature not implemented yet: {0}")]
    NotImplemented(&'static str),
    #[error("unsupported SII format: {0}")]
    UnsupportedFormat(&'static str),
    #[error("invalid SII data: {0}")]
    InvalidData(String),
}

/// Known header formats for ETS2 `game.sii` and definition `.sii` files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiiFormat {
    Text,
    EncryptedScsC,
    BinaryBsii,
    Encoded3nK,
}

/// Detects the storage format prefix of raw `game.sii` or definition bytes.
pub fn detect_format(bytes: &[u8]) -> Option<SiiFormat> {
    let trimmed = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if trimmed.starts_with(b"ScsC") {
        Some(SiiFormat::EncryptedScsC)
    } else if trimmed.starts_with(b"BSII") {
        Some(SiiFormat::BinaryBsii)
    } else if trimmed.starts_with(b"3nK") {
        Some(SiiFormat::Encoded3nK)
    } else if trimmed.starts_with(b"SiiNunit") {
        Some(SiiFormat::Text)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use aes::Aes256;
    use aes::cipher::{BlockEncrypt, KeyInit, generic_array::GenericArray};
    use flate2::{Compression, write::ZlibEncoder};

    use super::*;

    #[test]
    fn detects_known_sii_headers() {
        assert_eq!(detect_format(b"SiiNunit\n{"), Some(SiiFormat::Text));
        assert_eq!(
            detect_format(b"\xEF\xBB\xBFSiiNunit\n{"),
            Some(SiiFormat::Text)
        );
        assert_eq!(detect_format(b"ScsCxxxx"), Some(SiiFormat::EncryptedScsC));
        assert_eq!(detect_format(b"BSII\x01\x00"), Some(SiiFormat::BinaryBsii));
        assert_eq!(detect_format(b"3nK\x01"), Some(SiiFormat::Encoded3nK));
        assert_eq!(detect_format(b"unknown"), None);
    }

    #[test]
    fn decodes_plain_text_and_bom_and_sui_fragments() {
        let plain = b"\xEF\xBB\xBFSiiNunit\n{\n}\n";
        let text = decode_sii_to_text(plain).expect("plain text decodes");
        assert!(text.starts_with("SiiNunit"));

        let fragment = b"accessory_addon_data : .shape1 {\n name: \"Test\"\n}\n";
        let frag_text = decode_sii_to_text(fragment).expect("fragment decodes");
        assert!(frag_text.contains("accessory_addon_data"));
    }

    #[test]
    fn rejects_binary_bsii_cleanly() {
        let err = decode_sii_to_text(b"BSII\x02\x00\x00\x00").unwrap_err();
        assert!(matches!(err, SiiError::UnsupportedFormat(_)));
    }

    #[test]
    fn decrypts_synthetic_scsc_round_trip() {
        let original = b"SiiNunit\n{\nvehicle : .test { }\n}\n";
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(original).expect("zlib write");
        let mut payload = encoder.finish().expect("zlib finish");

        let pad_len = 16 - (payload.len() % 16);
        payload.resize(payload.len() + pad_len, pad_len as u8);

        let iv = [0x11u8; 16];
        let key = SCSC_AES_KEY;
        let cipher = Aes256::new(GenericArray::from_slice(&key));
        let mut prev = iv;
        for chunk in payload.chunks_exact_mut(16) {
            for (b, p) in chunk.iter_mut().zip(prev.iter()) {
                *b ^= *p;
            }
            cipher.encrypt_block(GenericArray::from_mut_slice(chunk));
            prev.copy_from_slice(chunk);
        }

        let mut scsc = Vec::new();
        scsc.extend_from_slice(b"ScsC");
        scsc.extend_from_slice(&[0u8; 32]); // HMAC placeholder
        scsc.extend_from_slice(&iv);
        scsc.extend_from_slice(&(original.len() as u32).to_le_bytes());
        scsc.extend_from_slice(&payload);

        let decoded = decode_sii_to_text(&scsc).expect("scsc decrypts");
        assert_eq!(decoded.as_bytes(), original);
    }
}
