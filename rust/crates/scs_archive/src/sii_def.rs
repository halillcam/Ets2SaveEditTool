//! Lightweight parser for ETS2 definition `.sii` and `.sui` files with `@include` expansion.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::cityhash::normalize_scs_path;
use crate::hashfs::ScsVfs;

const MAX_INCLUDE_DEPTH: usize = 8;

/// Paint job color/mask metadata extracted from `accessory_paint_job_data`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PaintJobMeta {
    pub airbrush: Option<bool>,
    pub flipflake: Option<bool>,
    pub stock: Option<bool>,
    pub alternate_uvset: Option<bool>,
    pub paint_job_mask: Option<String>,
    pub base_color: Option<String>,
    pub flip_color: Option<String>,
    pub flake_color: Option<String>,
    pub mask_r_color: Option<String>,
    pub mask_g_color: Option<String>,
    pub mask_b_color: Option<String>,
    pub base_color_locked: Option<bool>,
    pub flip_color_locked: Option<bool>,
    pub flake_color_locked: Option<bool>,
    pub mask_r_locked: Option<bool>,
    pub mask_g_locked: Option<bool>,
    pub mask_b_locked: Option<bool>,
    pub flake_noise: Option<String>,
    pub flake_density: Option<String>,
    pub flake_scale: Option<String>,
    pub flake_clearcoat_rolloff: Option<String>,
    pub flip_strength: Option<String>,
    pub color_variant: Option<String>,
}

impl PaintJobMeta {
    pub fn is_empty(&self) -> bool {
        self.airbrush.is_none()
            && self.flipflake.is_none()
            && self.stock.is_none()
            && self.alternate_uvset.is_none()
            && self.paint_job_mask.is_none()
            && self.base_color.is_none()
            && self.flip_color.is_none()
            && self.flake_color.is_none()
            && self.mask_r_color.is_none()
            && self.mask_g_color.is_none()
            && self.mask_b_color.is_none()
            && self.base_color_locked.is_none()
            && self.flip_color_locked.is_none()
            && self.flake_color_locked.is_none()
            && self.mask_r_locked.is_none()
            && self.mask_g_locked.is_none()
            && self.mask_b_locked.is_none()
            && self.flake_noise.is_none()
            && self.flake_density.is_none()
            && self.flake_scale.is_none()
            && self.flake_clearcoat_rolloff.is_none()
            && self.flip_strength.is_none()
            && self.color_variant.is_none()
    }
}

/// Structured fields extracted from a single SII unit block.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedDefUnit {
    pub unit_type: String,
    pub unit_name: String,
    pub name: Option<String>,
    pub sort_name: Option<String>,
    pub trailer_look: Option<String>,
    pub price: Option<i64>,
    pub unlock: Option<i32>,
    pub icon: Option<String>,
    pub exterior_model: Option<String>,
    pub interior_model: Option<String>,
    pub suitable_for: Vec<String>,
    pub conflict_with: Vec<String>,
    pub defaults: Vec<String>,
    pub overrides: Vec<String>,
    pub paint: PaintJobMeta,
}

/// Expands `@include` directives using `vfs` and parses all unit blocks inside `raw_text`.
pub fn parse_def_with_includes(
    raw_text: &str,
    current_virtual_path: &str,
    vfs: &mut ScsVfs,
) -> Vec<ParsedDefUnit> {
    let mut visited = HashSet::new();
    visited.insert(normalize_scs_path(current_virtual_path));
    let expanded = expand_includes(raw_text, current_virtual_path, vfs, 0, &mut visited);
    parse_def_text(&expanded)
}

/// Parses unit blocks directly from already-expanded SII/SUI text.
pub fn parse_def_text(text: &str) -> Vec<ParsedDefUnit> {
    let cleaned = strip_comments(text);
    let mut units = Vec::new();
    let mut current: Option<ParsedDefUnit> = None;
    let mut unit_depth: i32 = 0;

    for raw_line in cleaned.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line == "SiiNunit" {
            continue;
        }

        if current.is_none() {
            if let Some((unit_type, unit_name, opens_brace)) = parse_unit_header(line) {
                current = Some(ParsedDefUnit {
                    unit_type,
                    unit_name,
                    ..Default::default()
                });
                unit_depth = i32::from(opens_brace);
            }
            continue;
        }

        if unit_depth == 0 {
            if line.starts_with('{') {
                unit_depth = 1;
                let rest = line[1..].trim();
                if let Some(u) = current.as_mut()
                    && !rest.is_empty()
                {
                    if rest.starts_with('}') {
                        units.push(current.take().unwrap_or_default());
                        unit_depth = 0;
                    } else {
                        apply_kv_line(u, rest);
                    }
                }
            }
            continue;
        }

        let open_count = count_unquoted_char(line, '{') as i32;
        let close_count = count_unquoted_char(line, '}') as i32;

        if let Some(u) = current.as_mut() {
            let trimmed_braces = line.trim_matches(|c| c == '{' || c == '}' || c == ' ' || c == '\t');
            if !trimmed_braces.is_empty() {
                apply_kv_line(u, trimmed_braces);
            }
        }

        unit_depth += open_count - close_count;
        if unit_depth <= 0 {
            if let Some(done) = current.take() {
                units.push(done);
            }
            unit_depth = 0;
        }
    }

    if let Some(done) = current {
        units.push(done);
    }

    units
}

fn expand_includes(
    text: &str,
    current_path: &str,
    vfs: &mut ScsVfs,
    depth: usize,
    visited: &mut HashSet<String>,
) -> String {
    if depth >= MAX_INCLUDE_DEPTH {
        return text.to_owned();
    }
    let parent_dir = current_path
        .rsplit_once('/')
        .map(|(dir, _)| dir)
        .unwrap_or("");
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("@include")
            && let Some(inc_target) = extract_quoted_string(rest.trim())
        {
            let resolved = if inc_target.starts_with('/') {
                normalize_scs_path(&inc_target)
            } else if parent_dir.is_empty() {
                normalize_scs_path(&inc_target)
            } else {
                normalize_scs_path(&format!("{parent_dir}/{inc_target}"))
            };
            if visited.insert(resolved.clone())
                && let Ok(Some(bytes)) = vfs.read_file(&resolved)
                && let Ok(inc_text) = sii_codec::decode_sii_to_text(&bytes)
            {
                let nested = expand_includes(&inc_text, &resolved, vfs, depth + 1, visited);
                out.push_str(&nested);
                out.push('\n');
                visited.remove(&resolved);
                continue;
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn strip_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut in_quotes = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_quotes {
            out.push(input[i..].chars().next().unwrap_or(' '));
            let ch_len = input[i..].chars().next().map(char::len_utf8).unwrap_or(1);
            if b == b'\\' && i + 1 < bytes.len() {
                let next_ch = input[i + 1..].chars().next().unwrap_or(' ');
                out.push(next_ch);
                i += 1 + next_ch.len_utf8();
                continue;
            }
            if b == b'"' {
                in_quotes = false;
            }
            i += ch_len;
            continue;
        }

        if b == b'"' {
            in_quotes = true;
            out.push('"');
            i += 1;
        } else if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else if b == b'#' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else {
            let ch = input[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn parse_unit_header(line: &str) -> Option<(String, String, bool)> {
    if line.starts_with('{') || line.starts_with('}') {
        return None;
    }
    let (left, right_raw) = line.split_once(':')?;
    let unit_type = left.trim();
    if unit_type.is_empty()
        || !unit_type
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    let right_trimmed = right_raw.trim();
    let (unit_name, opens_brace) = if let Some(stripped) = right_trimmed.strip_suffix('{') {
        (stripped.trim(), true)
    } else {
        (right_trimmed, false)
    };
    if unit_name.is_empty() {
        return None;
    }
    Some((unit_type.to_owned(), unit_name.to_owned(), opens_brace))
}

fn apply_kv_line(unit: &mut ParsedDefUnit, line: &str) {
    let Some((raw_key, raw_val)) = line.split_once(':') else {
        return;
    };
    let key_base = raw_key.trim();
    let key = key_base
        .split_once('[')
        .map(|(k, _)| k.trim())
        .unwrap_or(key_base);
    let val = raw_val.trim();
    let unquoted = unquote(val);

    match key {
        "name" => unit.name = Some(unquoted),
        "sort_name" => unit.sort_name = Some(unquoted),
        "trailer_look" => unit.trailer_look = Some(unquoted),
        "price" => unit.price = parse_i64(val),
        "unlock" => unit.unlock = parse_i64(val).and_then(|v| i32::try_from(v).ok()),
        "icon" => unit.icon = Some(unquoted),
        "exterior_model" | "model" if unit.exterior_model.is_none() => {
            unit.exterior_model = Some(unquoted);
        }
        "interior_model" => unit.interior_model = Some(unquoted),
        "suitable_for" => unit.suitable_for.push(unquoted),
        "conflict_with" => unit.conflict_with.push(unquoted),
        "defaults" => unit.defaults.push(unquoted),
        "overrides" => unit.overrides.push(unquoted),
        "airbrush" => unit.paint.airbrush = parse_bool(val),
        "flipflake" => unit.paint.flipflake = parse_bool(val),
        "stock" => unit.paint.stock = parse_bool(val),
        "alternate_uvset" => unit.paint.alternate_uvset = parse_bool(val),
        "paint_job_mask" => unit.paint.paint_job_mask = Some(unquoted),
        "base_color" => unit.paint.base_color = Some(val.to_owned()),
        "flip_color" => unit.paint.flip_color = Some(val.to_owned()),
        "flake_color" => unit.paint.flake_color = Some(val.to_owned()),
        "mask_r_color" => unit.paint.mask_r_color = Some(val.to_owned()),
        "mask_g_color" => unit.paint.mask_g_color = Some(val.to_owned()),
        "mask_b_color" => unit.paint.mask_b_color = Some(val.to_owned()),
        "base_color_locked" => unit.paint.base_color_locked = parse_bool(val),
        "flip_color_locked" => unit.paint.flip_color_locked = parse_bool(val),
        "flake_color_locked" => unit.paint.flake_color_locked = parse_bool(val),
        "mask_r_locked" => unit.paint.mask_r_locked = parse_bool(val),
        "mask_g_locked" => unit.paint.mask_g_locked = parse_bool(val),
        "mask_b_locked" => unit.paint.mask_b_locked = parse_bool(val),
        "flake_noise" => unit.paint.flake_noise = Some(unquoted),
        "flake_density" => unit.paint.flake_density = Some(val.to_owned()),
        "flake_scale" => unit.paint.flake_scale = Some(val.to_owned()),
        "flake_clearcoat_rolloff" => unit.paint.flake_clearcoat_rolloff = Some(val.to_owned()),
        "flip_strength" => unit.paint.flip_strength = Some(val.to_owned()),
        "color_variant" => unit.paint.color_variant = Some(val.to_owned()),
        _ => {}
    }
}

fn extract_quoted_string(s: &str) -> Option<String> {
    let start = s.find('"')? + 1;
    let rest = &s[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

fn unquote(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1].to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn parse_i64(s: &str) -> Option<i64> {
    s.trim().parse::<i64>().ok()
}

fn count_unquoted_char(line: &str, needle: char) -> usize {
    let mut in_quotes = false;
    let mut count = 0usize;
    let mut prev_escape = false;
    for ch in line.chars() {
        if prev_escape {
            prev_escape = false;
            continue;
        }
        if in_quotes {
            if ch == '\\' {
                prev_escape = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == needle {
            count += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashfs::{ScsArchive, test_helpers::build_synthetic_hashfs_v2};
    use std::fs;

    #[test]
    fn parses_accessory_and_paint_fields() {
        let sii = r#"
SiiNunit
{
accessory_addon_data : shape1.volvo.fh16.b_grill
{
    name: "@@custom_grill@@"
    price: 4500
    unlock: 12
    icon: "b_grill/volvo_fh16/shape1"
    exterior_model: "/vehicle/truck/upgrade/b_grill/volvo_fh16/shape1.pmd"
    suitable_for[]: "glob_xl.volvo.fh16.cabin"
    conflict_with[]: "shape2.volvo.fh16.b_grill"
    defaults[]: "/def/vehicle/truck/volvo.fh16/accessory/slot/default.sii"
    // comment line
}
accessory_paint_job_data : metall.volvo.fh16.paint_job
{
    name: "Metallic Blue"
    price: 12000
    flipflake: true
    base_color: (0.05, 0.12, 0.45)
    flake_color: (0.3, 0.5, 0.9)
    mask_r_color: (1, 0, 0)
    mask_r_locked: false
    paint_job_mask: "/vehicle/truck/upgrade/paintjob/example.tobj"
}
}
"#;
        let units = parse_def_text(sii);
        assert_eq!(units.len(), 2);
        assert_eq!(units[0].unit_type, "accessory_addon_data");
        assert_eq!(units[0].price, Some(4500));
        assert_eq!(units[0].unlock, Some(12));
        assert_eq!(units[0].suitable_for, vec!["glob_xl.volvo.fh16.cabin"]);
        assert_eq!(units[0].conflict_with, vec!["shape2.volvo.fh16.b_grill"]);
        assert_eq!(units[0].defaults.len(), 1);

        assert_eq!(units[1].paint.flipflake, Some(true));
        assert_eq!(
            units[1].paint.base_color.as_deref(),
            Some("(0.05, 0.12, 0.45)")
        );
        assert_eq!(units[1].paint.mask_r_locked, Some(false));
    }

    #[test]
    fn expands_relative_and_absolute_includes() {
        let dir = tempfile::tempdir().unwrap();
        let archive_path = dir.path().join("def.scs");
        fs::write(
            &archive_path,
            build_synthetic_hashfs_v2(&[
                (
                    "def/vehicle/truck/test/base.sui",
                    b"    price: 1999\n    unlock: 5\n",
                ),
                (
                    "def/vehicle/truck/test/item.sii",
                    br#"SiiNunit
{
accessory_addon_data : x.test.slot
{
    name: "Included"
@include "base.sui"
}
}"#,
                ),
            ]),
        )
        .unwrap();
        let mut vfs = ScsVfs::new();
        vfs.mount(ScsArchive::open(&archive_path).unwrap());
        let raw = String::from_utf8(
            vfs.read_file("def/vehicle/truck/test/item.sii")
                .unwrap()
                .unwrap(),
        )
        .unwrap();
        let units = parse_def_with_includes(&raw, "def/vehicle/truck/test/item.sii", &mut vfs);
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].price, Some(1999));
        assert_eq!(units[0].unlock, Some(5));
    }
}
