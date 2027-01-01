//! Lossless SII decryptor, AST parser, and serializer (Phase 2).

use thiserror::Error;

/// Errors produced while decoding, parsing, or writing ETS2 SII save files.
#[derive(Debug, Error)]
pub enum SiiError {
    #[error("feature not implemented yet: {0}")]
    NotImplemented(&'static str),
}

/// Known header formats for ETS2 `game.sii` files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiiFormat {
    Text,
    EncryptedScsC,
    BinaryBsii,
    Encoded3nK,
}

/// Detects the storage format prefix of raw `game.sii` bytes.
pub fn detect_format(bytes: &[u8]) -> Option<SiiFormat> {
    if bytes.starts_with(b"ScsC") {
        Some(SiiFormat::EncryptedScsC)
    } else if bytes.starts_with(b"BSII") {
        Some(SiiFormat::BinaryBsii)
    } else if bytes.starts_with(b"3nK") {
        Some(SiiFormat::Encoded3nK)
    } else if bytes.starts_with(b"SiiNunit") {
        Some(SiiFormat::Text)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_known_sii_headers() {
        assert_eq!(detect_format(b"SiiNunit\n{"), Some(SiiFormat::Text));
        assert_eq!(detect_format(b"ScsCxxxx"), Some(SiiFormat::EncryptedScsC));
        assert_eq!(detect_format(b"BSII\x01\x00"), Some(SiiFormat::BinaryBsii));
        assert_eq!(detect_format(b"3nK\x01"), Some(SiiFormat::Encoded3nK));
        assert_eq!(detect_format(b"unknown"), None);
    }
}
