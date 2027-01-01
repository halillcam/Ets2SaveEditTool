//! Binary SII (`BSII` versions 1, 2, and 3) to textual `SiiNunit` converter.
//!
//! Layout follows TheLazyTomcat's documented `Binary SII - {Format,Types}.txt`
//! specification with support for version 1 `vec7s` and version 2/3 biased `vec8s`
//! placements.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::SiiError;
use crate::hex_float::format_sii_float;

const BSII_MAGIC: &[u8; 4] = b"BSII";

const BASE38_CHARS: &[u8; 37] = b"0123456789abcdefghijklmnopqrstuvwxyz_";

// BSII value type tags.
const TYPE_STRING: u32 = 0x01;
const TYPE_STRING_ARR: u32 = 0x02;
const TYPE_ENC_STRING: u32 = 0x03;
const TYPE_ENC_STRING_ARR: u32 = 0x04;
const TYPE_FLOAT: u32 = 0x05;
const TYPE_FLOAT_ARR: u32 = 0x06;
const TYPE_DOUBLE: u32 = 0x07;
const TYPE_DOUBLE_ARR: u32 = 0x08;
const TYPE_VEC3S: u32 = 0x09;
const TYPE_VEC3S_ARR: u32 = 0x0A;
const TYPE_VEC3I: u32 = 0x11;
const TYPE_VEC3I_ARR: u32 = 0x12;
const TYPE_VEC4S: u32 = 0x17;
const TYPE_VEC4S_ARR: u32 = 0x18;
const TYPE_PLACEMENT: u32 = 0x19;
const TYPE_PLACEMENT_ARR: u32 = 0x1A;
const TYPE_I32: u32 = 0x25;
const TYPE_I32_ARR: u32 = 0x26;
const TYPE_U32: u32 = 0x27;
const TYPE_U32_ARR: u32 = 0x28;
const TYPE_I16: u32 = 0x29;
const TYPE_I16_ARR: u32 = 0x2A;
const TYPE_U16: u32 = 0x2B;
const TYPE_U16_ARR: u32 = 0x2C;
const TYPE_I64: u32 = 0x31;
const TYPE_I64_ARR: u32 = 0x32;
const TYPE_U64: u32 = 0x33;
const TYPE_U64_ARR: u32 = 0x34;
const TYPE_BOOL: u32 = 0x35;
const TYPE_BOOL_ARR: u32 = 0x36;
const TYPE_ORDINAL: u32 = 0x37;
const TYPE_ORDINAL_ARR: u32 = 0x38;
const TYPE_ID_A: u32 = 0x39;
const TYPE_ID_A_ARR: u32 = 0x3A;
const TYPE_ID_B: u32 = 0x3B;
const TYPE_ID_B_ARR: u32 = 0x3C;
const TYPE_ID_C: u32 = 0x3D;
const TYPE_ID_C_ARR: u32 = 0x3E;

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], SiiError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| SiiError::InvalidData("BSII offset overflow".to_owned()))?;
        if end > self.data.len() {
            return Err(SiiError::InvalidData(format!(
                "unexpected EOF in BSII at offset {} (need {} bytes, have {})",
                self.pos,
                len,
                self.remaining()
            )));
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, SiiError> {
        Ok(self.take(1)?[0])
    }

    fn read_i16(&mut self) -> Result<i16, SiiError> {
        let b = self.take(2)?;
        Ok(i16::from_le_bytes([b[0], b[1]]))
    }

    fn read_u16(&mut self) -> Result<u16, SiiError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn read_i32(&mut self) -> Result<i32, SiiError> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_u32(&mut self) -> Result<u32, SiiError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_i64(&mut self) -> Result<i64, SiiError> {
        let b = self.take(8)?;
        Ok(i64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_u64(&mut self) -> Result<u64, SiiError> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_f32(&mut self) -> Result<f32, SiiError> {
        Ok(f32::from_bits(self.read_u32()?))
    }

    fn read_f64(&mut self) -> Result<f64, SiiError> {
        Ok(f64::from_bits(self.read_u64()?))
    }

    fn read_string_bytes(&mut self) -> Result<&'a [u8], SiiError> {
        let len = self.read_u32()? as usize;
        self.take(len)
    }

    fn read_string(&mut self) -> Result<String, SiiError> {
        let bytes = self.read_string_bytes()?;
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }

    fn ensure_array_len(&self, count: usize, min_elem_bytes: usize) -> Result<(), SiiError> {
        let required = count
            .checked_mul(min_elem_bytes)
            .ok_or_else(|| SiiError::InvalidData("BSII array size overflow".to_owned()))?;
        if required > self.remaining() {
            return Err(SiiError::InvalidData(format!(
                "BSII array length {count} exceeds remaining {} bytes",
                self.remaining()
            )));
        }
        Ok(())
    }

    fn read_id(&mut self) -> Result<String, SiiError> {
        let count = self.read_u8()?;
        if count == 0 {
            return Ok("null".to_owned());
        }
        if count == 0xFF {
            let addr = self.read_u64()?;
            return Ok(format_nameless_u64(addr));
        }
        let parts = count as usize;
        self.ensure_array_len(parts, 8)?;
        let mut out = String::new();
        for i in 0..parts {
            if i > 0 {
                out.push('.');
            }
            let encoded = self.read_u64()?;
            out.push_str(&decode_base38(encoded));
        }
        Ok(out)
    }
}

struct FieldDef {
    value_type: u32,
    name: String,
    ordinals: HashMap<u32, String>,
}

struct StructDef {
    name: String,
    fields: Vec<FieldDef>,
}

/// Converts a raw `BSII` binary save buffer (version 1, 2, or 3) into standard `SiiNunit` text.
pub fn decode_bsii_to_text(bytes: &[u8]) -> Result<String, SiiError> {
    if bytes.len() < 8 || &bytes[0..4] != BSII_MAGIC {
        return Err(SiiError::InvalidData("missing BSII header".to_owned()));
    }

    let mut cursor = Cursor::new(bytes);
    let _magic = cursor.take(4)?;
    let version = cursor.read_u32()?;
    if !(1..=3).contains(&version) {
        return Err(SiiError::UnsupportedFormat(
            "unsupported BSII version (supported: 1, 2, 3)",
        ));
    }

    let mut structs: HashMap<u32, StructDef> = HashMap::new();
    let mut out = String::with_capacity(bytes.len().saturating_mul(2).min(64 * 1024 * 1024));
    out.push_str("SiiNunit\r\n{\r\n");

    let mut emitted_any = false;
    loop {
        if cursor.remaining() < 4 {
            return Err(SiiError::InvalidData(
                "truncated BSII stream before terminator block".to_owned(),
            ));
        }
        let block_type = cursor.read_u32()?;
        if block_type == 0 {
            let validity = cursor.read_u8()?;
            if validity == 0 {
                break;
            }
            let struct_id = cursor.read_u32()?;
            if struct_id == 0 {
                return Err(SiiError::InvalidData(
                    "BSII structure block has invalid id 0".to_owned(),
                ));
            }
            if structs.contains_key(&struct_id) {
                return Err(SiiError::InvalidData(format!(
                    "duplicate BSII structure id {struct_id}"
                )));
            }
            let name = cursor.read_string()?;
            let mut fields = Vec::new();
            loop {
                let value_type = cursor.read_u32()?;
                if value_type == 0 {
                    break;
                }
                let field_name = cursor.read_string()?;
                let mut ordinals = HashMap::new();
                if value_type == TYPE_ORDINAL || value_type == TYPE_ORDINAL_ARR {
                    let count = cursor.read_u32()? as usize;
                    cursor.ensure_array_len(count, 8)?;
                    ordinals.reserve(count);
                    for _ in 0..count {
                        let ord_key = cursor.read_u32()?;
                        let ord_val = cursor.read_string()?;
                        ordinals.insert(ord_key, ord_val);
                    }
                }
                fields.push(FieldDef {
                    value_type,
                    name: field_name,
                    ordinals,
                });
            }
            structs.insert(struct_id, StructDef { name, fields });
        } else {
            let def = structs.get(&block_type).ok_or_else(|| {
                SiiError::InvalidData(format!(
                    "BSII data block references unknown structure id {block_type}"
                ))
            })?;
            let unit_id = cursor.read_id()?;
            if emitted_any {
                out.push_str("\r\n");
            }
            emitted_any = true;
            let _ = writeln!(out, "{} : {} {{\r", def.name, unit_id);
            for field in &def.fields {
                read_and_write_field(&mut cursor, version, field, &mut out)?;
            }
            out.push_str("}\r\n");
        }
    }

    if emitted_any {
        out.push_str("\r\n");
    }
    out.push_str("}\r\n");
    Ok(out)
}

fn read_and_write_field(
    cursor: &mut Cursor<'_>,
    version: u32,
    field: &FieldDef,
    out: &mut String,
) -> Result<(), SiiError> {
    let name = &field.name;
    match field.value_type {
        TYPE_STRING => {
            let raw = cursor.read_string_bytes()?;
            let _ = writeln!(out, " {}: {}\r", name, format_sii_string(raw));
        }
        TYPE_STRING_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 4)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let raw = cursor.read_string_bytes()?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, format_sii_string(raw));
            }
        }
        TYPE_ENC_STRING => {
            let v = cursor.read_u64()?;
            let _ = writeln!(out, " {}: {}\r", name, decode_base38(v));
        }
        TYPE_ENC_STRING_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 8)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = cursor.read_u64()?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, decode_base38(v));
            }
        }
        TYPE_FLOAT => {
            let v = cursor.read_f32()?;
            let _ = writeln!(out, " {}: {}\r", name, format_sii_float(v));
        }
        TYPE_FLOAT_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 4)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = cursor.read_f32()?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, format_sii_float(v));
            }
        }
        TYPE_DOUBLE => {
            let v = cursor.read_f64()?;
            let _ = writeln!(out, " {}: {}\r", name, v);
        }
        TYPE_DOUBLE_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 8)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = cursor.read_f64()?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, v);
            }
        }
        TYPE_VEC3S => {
            let v = read_vec3s(cursor)?;
            let _ = writeln!(out, " {}: {}\r", name, v);
        }
        TYPE_VEC3S_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 12)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = read_vec3s(cursor)?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, v);
            }
        }
        TYPE_VEC3I => {
            let v = read_vec3i(cursor)?;
            let _ = writeln!(out, " {}: {}\r", name, v);
        }
        TYPE_VEC3I_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 12)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = read_vec3i(cursor)?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, v);
            }
        }
        TYPE_VEC4S => {
            let v = read_vec4s(cursor)?;
            let _ = writeln!(out, " {}: {}\r", name, v);
        }
        TYPE_VEC4S_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 16)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = read_vec4s(cursor)?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, v);
            }
        }
        TYPE_PLACEMENT => {
            let v = read_placement(cursor, version)?;
            let _ = writeln!(out, " {}: {}\r", name, v);
        }
        TYPE_PLACEMENT_ARR => {
            let elem_bytes = if version == 1 { 28 } else { 32 };
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, elem_bytes)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = read_placement(cursor, version)?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, v);
            }
        }
        TYPE_I32 => {
            let v = cursor.read_i32()?;
            let _ = writeln!(out, " {}: {}\r", name, v);
        }
        TYPE_I32_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 4)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = cursor.read_i32()?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, v);
            }
        }
        TYPE_U32 => {
            let v = cursor.read_u32()?;
            let _ = writeln!(out, " {}: {}\r", name, format_u32_nil(v));
        }
        TYPE_U32_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 4)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = cursor.read_u32()?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, format_u32_nil(v));
            }
        }
        TYPE_I16 => {
            let v = cursor.read_i16()?;
            let _ = writeln!(out, " {}: {}\r", name, v);
        }
        TYPE_I16_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 2)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = cursor.read_i16()?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, v);
            }
        }
        TYPE_U16 => {
            let v = cursor.read_u16()?;
            let _ = writeln!(out, " {}: {}\r", name, format_u16_nil(v));
        }
        TYPE_U16_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 2)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = cursor.read_u16()?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, format_u16_nil(v));
            }
        }
        TYPE_I64 => {
            let v = cursor.read_i64()?;
            let _ = writeln!(out, " {}: {}\r", name, v);
        }
        TYPE_I64_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 8)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = cursor.read_i64()?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, v);
            }
        }
        TYPE_U64 => {
            let v = cursor.read_u64()?;
            let _ = writeln!(out, " {}: {}\r", name, format_u64_nil(v));
        }
        TYPE_U64_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 8)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = cursor.read_u64()?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, format_u64_nil(v));
            }
        }
        TYPE_BOOL => {
            let v = cursor.read_u8()? != 0;
            let _ = writeln!(out, " {}: {}\r", name, v);
        }
        TYPE_BOOL_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 1)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let v = cursor.read_u8()? != 0;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, v);
            }
        }
        TYPE_ORDINAL => {
            let ord = cursor.read_u32()?;
            let text = field.ordinals.get(&ord).ok_or_else(|| {
                SiiError::InvalidData(format!(
                    "BSII ordinal value {ord} missing from table for field {name}"
                ))
            })?;
            let _ = writeln!(out, " {}: {}\r", name, format_sii_string(text.as_bytes()));
        }
        TYPE_ORDINAL_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 4)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let ord = cursor.read_u32()?;
                let text = field.ordinals.get(&ord).ok_or_else(|| {
                    SiiError::InvalidData(format!(
                        "BSII ordinal value {ord} missing from table for field {name}[{i}]"
                    ))
                })?;
                let _ = writeln!(
                    out,
                    " {}[{}]: {}\r",
                    name,
                    i,
                    format_sii_string(text.as_bytes())
                );
            }
        }
        TYPE_ID_A | TYPE_ID_B | TYPE_ID_C => {
            let id = cursor.read_id()?;
            let _ = writeln!(out, " {}: {}\r", name, id);
        }
        TYPE_ID_A_ARR | TYPE_ID_B_ARR | TYPE_ID_C_ARR => {
            let count = cursor.read_u32()? as usize;
            cursor.ensure_array_len(count, 1)?;
            let _ = writeln!(out, " {}: {}\r", name, count);
            for i in 0..count {
                let id = cursor.read_id()?;
                let _ = writeln!(out, " {}[{}]: {}\r", name, i, id);
            }
        }
        other => {
            return Err(SiiError::InvalidData(format!(
                "unsupported BSII value type 0x{other:08x} for field '{name}'"
            )));
        }
    }
    Ok(())
}

fn read_vec3s(cursor: &mut Cursor<'_>) -> Result<String, SiiError> {
    let x = cursor.read_f32()?;
    let y = cursor.read_f32()?;
    let z = cursor.read_f32()?;
    Ok(format!(
        "({}, {}, {})",
        format_sii_float(x),
        format_sii_float(y),
        format_sii_float(z)
    ))
}

fn read_vec3i(cursor: &mut Cursor<'_>) -> Result<String, SiiError> {
    let x = cursor.read_i32()?;
    let y = cursor.read_i32()?;
    let z = cursor.read_i32()?;
    Ok(format!("({x}, {y}, {z})"))
}

fn read_vec4s(cursor: &mut Cursor<'_>) -> Result<String, SiiError> {
    let x = cursor.read_f32()?;
    let y = cursor.read_f32()?;
    let z = cursor.read_f32()?;
    let w = cursor.read_f32()?;
    Ok(format!(
        "({}, {}, {}, {})",
        format_sii_float(x),
        format_sii_float(y),
        format_sii_float(z),
        format_sii_float(w)
    ))
}

fn read_placement(cursor: &mut Cursor<'_>, version: u32) -> Result<String, SiiError> {
    let mut x = cursor.read_f32()?;
    let y = cursor.read_f32()?;
    let mut z = cursor.read_f32()?;
    if version >= 2 {
        let bias = cursor.read_f32()?;
        let bias_int = bias as i32;
        let bias_x = ((bias_int & 0x0FFF) - 2048) << 9;
        let bias_z = (((bias_int >> 12) & 0x0FFF) - 2048) << 9;
        x += bias_x as f32;
        z += bias_z as f32;
    }
    let rw = cursor.read_f32()?;
    let rx = cursor.read_f32()?;
    let ry = cursor.read_f32()?;
    let rz = cursor.read_f32()?;
    Ok(format!(
        "({}, {}, {}) ({}; {}, {}, {})",
        format_sii_float(x),
        format_sii_float(y),
        format_sii_float(z),
        format_sii_float(rw),
        format_sii_float(rx),
        format_sii_float(ry),
        format_sii_float(rz)
    ))
}

/// Decodes a 63-bit base-38 encoded SCS token (`[0-9a-z_]`, up to 12 characters).
pub fn decode_base38(encoded: u64) -> String {
    let mut value = encoded & 0x7FFF_FFFF_FFFF_FFFF;
    let mut out = String::with_capacity(12);
    while value != 0 {
        let rem = (value % 38) as usize;
        value /= 38;
        if rem == 0 {
            continue;
        }
        if let Some(&ch) = BASE38_CHARS.get(rem - 1) {
            out.push(ch as char);
        }
    }
    out
}

/// Formats a 64-bit nameless unit address matching `SII_Decrypt` (`_nameless.807.0605.0403.0201`).
pub fn format_nameless_u64(addr: u64) -> String {
    if addr == 0 {
        return "_nameless.0".to_owned();
    }
    let groups = [
        ((addr >> 48) & 0xFFFF) as u16,
        ((addr >> 32) & 0xFFFF) as u16,
        ((addr >> 16) & 0xFFFF) as u16,
        (addr & 0xFFFF) as u16,
    ];
    let first_non_zero = groups.iter().position(|&g| g != 0).unwrap_or(3);
    let mut out = String::from("_nameless");
    for (idx, &group) in groups[first_non_zero..].iter().enumerate() {
        out.push('.');
        if idx == 0 {
            let _ = write!(out, "{group:x}");
        } else {
            let _ = write!(out, "{group:04x}");
        }
    }
    out
}

fn format_u16_nil(v: u16) -> String {
    if v == u16::MAX {
        "nil".to_owned()
    } else {
        v.to_string()
    }
}

fn format_u32_nil(v: u32) -> String {
    if v == u32::MAX {
        "nil".to_owned()
    } else {
        v.to_string()
    }
}

fn format_u64_nil(v: u64) -> String {
    if v == u64::MAX {
        "nil".to_owned()
    } else {
        v.to_string()
    }
}

/// Formats a raw UTF-8/byte string using `SII_Decrypt` quoting rules:
/// non-empty `[0-9A-Za-z_]` tokens print bare; all others are double-quoted with
/// control/non-ASCII bytes escaped as `\xNN`.
fn format_sii_string(bytes: &[u8]) -> String {
    if !bytes.is_empty() && bytes.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_') {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let mut out = String::with_capacity(bytes.len() + 2);
    out.push('"');
    for &b in bytes {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x20..=0x7E => out.push(b as char),
            _ => {
                let _ = write!(out, "\\x{b:02x}");
            }
        }
    }
    out.push('"');
    out
}
