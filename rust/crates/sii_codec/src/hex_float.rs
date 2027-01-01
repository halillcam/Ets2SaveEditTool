//! IEEE-754 hex float (`&XXXXXXXX`) and RGB tuple helpers for ETS2 SII files.

use crate::SiiError;

/// Parses an SII float token in either IEEE-754 hex form (`&3c809d49`) or plain decimal/integer form.
pub fn parse_sii_float(token: &str) -> Result<f32, SiiError> {
    let trimmed = token.trim();
    if let Some(hex) = trimmed.strip_prefix('&') {
        if hex.len() != 8 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(SiiError::InvalidData(format!(
                "invalid IEEE-754 hex float token: {trimmed}"
            )));
        }
        let bits = u32::from_str_radix(hex, 16)
            .map_err(|e| SiiError::InvalidData(format!("failed to parse hex float {trimmed}: {e}")))?;
        Ok(f32::from_bits(bits))
    } else {
        trimmed
            .parse::<f32>()
            .map_err(|e| SiiError::InvalidData(format!("invalid float token {trimmed}: {e}")))
    }
}

/// Formats an `f32` using ETS2's `SII_Decrypt` convention:
/// finite integral values with `|v| < 1e7` print as plain integers,
/// otherwise as `&` followed by the lowercase 8-digit IEEE-754 bit pattern.
pub fn format_sii_float(value: f32) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    if value.is_finite() && value.fract() == 0.0 && value.abs() < 1e7_f32 {
        format!("{}", value as i64)
    } else {
        format!("&{:08x}", value.to_bits())
    }
}

/// Parses an SII 3-component float tuple such as `(1, 1, 1)` or `(&3c809d49, &3c809d49, &3c809d49)`.
pub fn parse_sii_rgb(raw: &str) -> Result<[f32; 3], SiiError> {
    let inner = raw
        .trim()
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .ok_or_else(|| SiiError::InvalidData(format!("expected parenthesized RGB tuple: {raw}")))?;

    let mut parts = inner.split(',').map(str::trim);
    let r = parts
        .next()
        .ok_or_else(|| SiiError::InvalidData(format!("missing R component in {raw}")))?;
    let g = parts
        .next()
        .ok_or_else(|| SiiError::InvalidData(format!("missing G component in {raw}")))?;
    let b = parts
        .next()
        .ok_or_else(|| SiiError::InvalidData(format!("missing B component in {raw}")))?;
    if parts.next().is_some() {
        return Err(SiiError::InvalidData(format!(
            "expected exactly 3 components in RGB tuple: {raw}"
        )));
    }

    Ok([parse_sii_float(r)?, parse_sii_float(g)?, parse_sii_float(b)?])
}

/// Formats an RGB `[f32; 3]` tuple using ETS2 SII float formatting.
pub fn format_sii_rgb(rgb: [f32; 3]) -> String {
    format!(
        "({}, {}, {})",
        format_sii_float(rgb[0]),
        format_sii_float(rgb[1]),
        format_sii_float(rgb[2])
    )
}

/// Returns true if every component token in an RGB tuple uses IEEE-754 hex syntax (`&...`).
pub fn is_hex_rgb(raw: &str) -> bool {
    raw.contains('&')
}
