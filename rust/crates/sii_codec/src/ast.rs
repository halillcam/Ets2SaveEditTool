//! Lossless SII AST parser, vehicle/accessory extractor, community save-edit
//! operations (stacked slots, sparse hookups, snippet import/export), integrity
//! verification, and atomic writer.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::decrypt::decode_sii_with_format;
use crate::hex_float::{format_sii_rgb, is_hex_rgb, parse_sii_rgb};
use crate::{SiiError, SiiFormat};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

const ACCESSORY_UNIT_TYPES: &[&str] = &[
    "vehicle_accessory",
    "vehicle_addon_accessory",
    "vehicle_paint_job_accessory",
    "vehicle_wheel_accessory",
];

const INTERIOR_SLOT_KEYWORDS: &[&str] = &[
    "set_dashbrd",
    "set_lglass",
    "set_glass",
    "set_cuphold",
    "set_cabinet",
    "set_bed",
    "steering_w",
    "codrv_plate",
    "drv_plate",
    "toyac",
    "toybig",
    "toyhang",
    "toyseat",
    "toystand",
    "toytable",
    "toymirror",
    "toybed",
    "flag_f_l",
    "flag_f_r",
    "flag_l",
    "flag_r",
    "l_pillow",
    "r_pillow",
    "f_int_panel",
    "f_int_trim",
    "dashbrd_col",
    "seats",
    "dashboard",
    "curtain",
    "intlight",
    "interior",
];

/// Parsed field line inside an SII unit block.
#[derive(Debug, Clone)]
pub struct UnitField {
    pub raw_line: String,
    pub indent: String,
    pub key: String,
    pub index: Option<usize>,
    pub value: String,
}

impl UnitField {
    fn from_raw_line(line: &str) -> Option<Self> {
        let trimmed_start = line.trim_start();
        if trimmed_start.is_empty()
            || trimmed_start.starts_with("//")
            || trimmed_start.starts_with('#')
            || trimmed_start == "}"
        {
            return None;
        }
        let colon = trimmed_start.find(':')?;
        let left = trimmed_start[..colon].trim();
        if left.is_empty() {
            return None;
        }
        let right = trimmed_start[colon + 1..].trim();
        let indent_len = line.len() - trimmed_start.len();
        let indent = line[..indent_len].to_owned();

        let (key, index) = if let Some(bracket) = left.find('[') {
            if let Some(close) = left.strip_suffix(']') {
                let idx_str = &close[bracket + 1..];
                if let Ok(idx) = idx_str.parse::<usize>() {
                    (left[..bracket].trim().to_owned(), Some(idx))
                } else {
                    (left.to_owned(), None)
                }
            } else {
                (left.to_owned(), None)
            }
        } else {
            (left.to_owned(), None)
        };

        Some(Self {
            raw_line: line.to_owned(),
            indent,
            key,
            index,
            value: right.to_owned(),
        })
    }

    fn format_line(indent: &str, key: &str, index: Option<usize>, value: &str) -> String {
        match index {
            Some(i) => format!("{indent}{key}[{i}]: {value}"),
            None => format!("{indent}{key}: {value}"),
        }
    }
}

/// A single unit block (`unit_type : unit_id { ... }`) stored losslessly.
#[derive(Debug, Clone)]
pub struct SiiUnit {
    pub unit_type: String,
    pub unit_id: String,
    pub header_raw: String,
    pub closing_raw: String,
    /// Raw lines inside the unit body (excluding header and closing `}`).
    pub body_lines: Vec<String>,
    /// Original exact block text (used verbatim when `!dirty`).
    raw_block: String,
    dirty: bool,
}

impl SiiUnit {
    /// Creates a new dirty unit from structured header and body lines.
    pub fn new(unit_type: String, unit_id: String, body_lines: Vec<String>) -> Self {
        let header_raw = format!("{unit_type} : {unit_id} {{");
        Self {
            unit_type,
            unit_id,
            header_raw,
            closing_raw: "}".to_owned(),
            body_lines,
            raw_block: String::new(),
            dirty: true,
        }
    }

    /// Reconstructs a unit from its raw serialized block string.
    pub fn from_raw_block(raw_block: &str) -> Result<Self, SiiError> {
        let mut lines = raw_block.split('\n').map(|l| l.trim_end_matches('\r'));
        let header = lines
            .next()
            .ok_or_else(|| SiiError::InvalidData("empty SII unit block".to_owned()))?;
        let (unit_type, unit_id) = parse_unit_header(header)
            .ok_or_else(|| SiiError::InvalidData(format!("invalid SII unit header: {header}")))?;
        let rest: Vec<&str> = lines.collect();
        if rest.is_empty() {
            return Err(SiiError::InvalidData(format!(
                "unterminated SII unit {unit_type} : {unit_id}"
            )));
        }
        let closing_raw = rest[rest.len() - 1].to_owned();
        let body_lines = rest[..rest.len() - 1]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        Ok(Self {
            unit_type,
            unit_id,
            header_raw: header.to_owned(),
            closing_raw,
            body_lines,
            raw_block: raw_block.to_owned(),
            dirty: false,
        })
    }

    /// Serializes this unit using the exact line ending.
    /// Untouched units return their original `raw_block` verbatim.
    pub fn serialize(&self, line_ending: &str) -> String {
        if !self.dirty && !self.raw_block.is_empty() {
            return self.raw_block.clone();
        }
        let mut out = String::new();
        out.push_str(&self.header_raw);
        for line in &self.body_lines {
            out.push_str(line_ending);
            out.push_str(line);
        }
        out.push_str(line_ending);
        out.push_str(&self.closing_raw);
        out
    }

    /// Updates `unit_id` and rewrites the header line.
    pub fn set_unit_id(&mut self, new_id: String) {
        self.unit_id = new_id;
        self.header_raw = format!("{} : {} {{", self.unit_type, self.unit_id);
        self.dirty = true;
    }

    /// Iterates over parsed field lines (skipping comments and blank lines).
    pub fn fields(&self) -> Vec<UnitField> {
        self.body_lines
            .iter()
            .filter_map(|line| UnitField::from_raw_line(line))
            .collect()
    }

    /// Returns the raw value of the first scalar field matching `key`.
    pub fn get_scalar(&self, key: &str) -> Option<String> {
        self.body_lines.iter().find_map(|line| {
            let f = UnitField::from_raw_line(line)?;
            if f.index.is_none() && f.key == key {
                Some(f.value)
            } else {
                None
            }
        })
    }

    /// Returns the unquoted string value of a scalar field matching `key`.
    pub fn get_string(&self, key: &str) -> Option<String> {
        self.get_scalar(key).map(|v| unquote_sii_value(&v))
    }

    /// Returns array entries as `(index, raw_value)` preserving file order.
    pub fn get_array_ordered(&self, key: &str) -> Vec<(usize, String)> {
        self.body_lines
            .iter()
            .filter_map(|line| {
                let f = UnitField::from_raw_line(line)?;
                if f.key == key {
                    f.index.map(|i| (i, f.value))
                } else {
                    None
                }
            })
            .collect()
    }

    /// Returns the declared scalar count for an array field (e.g. `accessories: 23`).
    pub fn get_array_declared_count(&self, key: &str) -> Option<usize> {
        self.get_scalar(key)?.parse::<usize>().ok()
    }

    /// Sets or appends a scalar field, preserving field position when updating.
    pub fn set_scalar(&mut self, key: &str, value: &str) {
        let mut indent = " ".to_owned();
        for line in &mut self.body_lines {
            if let Some(f) = UnitField::from_raw_line(line) {
                indent = f.indent.clone();
                if f.index.is_none() && f.key == key {
                    *line = UnitField::format_line(&f.indent, key, None, value);
                    self.dirty = true;
                    return;
                }
            }
        }
        self.body_lines
            .push(UnitField::format_line(&indent, key, None, value));
        self.dirty = true;
    }

    /// Removes all scalar occurrences of `key`. Returns true if anything was removed.
    pub fn remove_scalar(&mut self, key: &str) -> bool {
        let before = self.body_lines.len();
        self.body_lines.retain(|line| match UnitField::from_raw_line(line) {
            Some(f) => !(f.index.is_none() && f.key == key),
            None => true,
        });
        if self.body_lines.len() != before {
            self.dirty = true;
            true
        } else {
            false
        }
    }

    /// Replaces an array field (count line + indexed lines) in-place at its first occurrence.
    pub fn set_array(&mut self, key: &str, values: &[String]) {
        let mut first_pos: Option<usize> = None;
        let mut indent = " ".to_owned();
        let mut new_lines = Vec::with_capacity(self.body_lines.len() + values.len() + 1);

        for line in self.body_lines.drain(..) {
            if let Some(f) = UnitField::from_raw_line(&line) {
                indent = f.indent.clone();
                if f.key == key {
                    if first_pos.is_none() {
                        first_pos = Some(new_lines.len());
                    }
                    continue;
                }
            }
            new_lines.push(line);
        }

        let insert_at = first_pos.unwrap_or(new_lines.len());
        let mut replacement = Vec::with_capacity(values.len() + 1);
        replacement.push(UnitField::format_line(
            &indent,
            key,
            None,
            &values.len().to_string(),
        ));
        for (i, val) in values.iter().enumerate() {
            replacement.push(UnitField::format_line(&indent, key, Some(i), val));
        }

        new_lines.splice(insert_at..insert_at, replacement);
        self.body_lines = new_lines;
        self.dirty = true;
    }

    /// Replaces `slot_name` and `slot_hookup` arrays together, keeping indices aligned.
    pub fn set_slot_hookups(&mut self, pairs: &[SlotHookupPair]) {
        let names: Vec<String> = pairs.iter().map(|p| format_sii_token(&p.slot_name)).collect();
        let hookups: Vec<String> = pairs
            .iter()
            .map(|p| format_sii_quoted(&p.slot_hookup))
            .collect();
        self.set_array("slot_name", &names);
        self.set_array("slot_hookup", &hookups);
    }

    /// Reads the raw serialized block text (reflecting any pending mutations).
    pub fn to_raw_block(&self, line_ending: &str) -> String {
        self.serialize(line_ending)
    }

    /// Returns true if the unit was modified or created since parse.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }
}

#[derive(Debug, Clone)]
enum DocEntry {
    Raw(String),
    Unit(SiiUnit),
}

/// Lossless AST representation of a full ETS2 `game.sii` document.
#[derive(Debug, Clone)]
pub struct SiiDocument {
    line_ending: String,
    source_format: SiiFormat,
    entries: Vec<DocEntry>,
    unit_index: HashMap<String, usize>,
    /// Unit IDs created during the current editing session (checked strictly for orphans).
    created_unit_ids: HashSet<String>,
}

/// One paired `slot_name[i] <-> slot_hookup[i]` entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotHookupPair {
    pub index: usize,
    pub slot_name: String,
    pub slot_hookup: String,
}

/// Extracted metadata for a single vehicle or trailer accessory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessorySummary {
    pub accessory_index: usize,
    pub unit_id: String,
    pub unit_type: String,
    pub slot_category: String,
    pub data_path: String,
    pub is_interior: bool,
    pub stack_index: usize,
    pub stack_count: usize,
    pub paint_color: Option<[f32; 3]>,
    pub paint_color_raw: Option<String>,
    pub refund: Option<i64>,
    pub slots: Vec<SlotHookupPair>,
    pub base_color: Option<[f32; 3]>,
    pub flip_color: Option<[f32; 3]>,
    pub flake_color: Option<[f32; 3]>,
    pub mask_r_color: Option<[f32; 3]>,
    pub mask_g_color: Option<[f32; 3]>,
    pub mask_b_color: Option<[f32; 3]>,
    pub offset: Option<i32>,
}

/// Extracted truck or trailer summary from the `player` unit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VehicleSummary {
    pub unit_id: String,
    pub unit_type: String,
    pub is_trailer: bool,
    pub is_assigned: bool,
    pub is_player_vehicle: bool,
    pub brand: Option<String>,
    pub model: Option<String>,
    pub license_plate: Option<String>,
    pub odometer: Option<i64>,
    pub accessories: Vec<AccessorySummary>,
}

/// Overview of player vehicles and trailers extracted from `game.sii`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveGarageData {
    pub source_format: String,
    pub player_unit_id: Option<String>,
    pub assigned_truck_id: Option<String>,
    pub my_truck_id: Option<String>,
    pub my_trailer_id: Option<String>,
    pub trucks: Vec<VehicleSummary>,
    pub trailers: Vec<VehicleSummary>,
    pub total_units: usize,
}

/// Result of importing one or more community SII snippet blocks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnippetImportResult {
    pub vehicle_id: String,
    pub imported_unit_ids: Vec<String>,
    pub old_to_new_ids: Vec<(String, String)>,
    pub slot_categories: Vec<String>,
    pub stacked_slots: Vec<String>,
}

/// Parameters for adding a new accessory block to a vehicle or trailer.
#[derive(Debug, Clone)]
pub struct AddAccessoryRequest {
    pub vehicle_id: String,
    pub unit_type: String,
    pub data_path: String,
    pub paint_color: Option<[f32; 3]>,
    pub paint_color_raw: Option<String>,
    pub refund: Option<i64>,
    pub hookups: Vec<SlotHookupPair>,
}

/// Parameters for updating an existing accessory block.
#[derive(Debug, Clone)]
pub struct UpdateAccessoryRequest {
    pub vehicle_id: String,
    pub accessory_id: String,
    pub data_path: Option<String>,
    pub paint_color: Option<[f32; 3]>,
    pub clear_paint_color: bool,
    pub refund: Option<i64>,
    pub clear_refund: bool,
    pub hookups: Option<Vec<SlotHookupPair>>,
}

/// Parameters for updating colors on a `vehicle_paint_job_accessory` block.
#[derive(Debug, Clone, Default)]
pub struct UpdatePaintJobRequest {
    pub vehicle_id: String,
    pub data_path: Option<String>,
    pub base_color: Option<[f32; 3]>,
    pub flip_color: Option<[f32; 3]>,
    pub flake_color: Option<[f32; 3]>,
    pub mask_r_color: Option<[f32; 3]>,
    pub mask_g_color: Option<[f32; 3]>,
    pub mask_b_color: Option<[f32; 3]>,
}

/// Result of validating save reference integrity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrityReport {
    pub ok: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub vehicles_checked: usize,
    pub trailers_checked: usize,
    pub accessories_checked: usize,
}

/// Compact undo/redo snapshot capturing only the modified vehicle and its accessory units.
#[derive(Debug, Clone)]
pub struct VehicleSnapshot {
    pub vehicle_id: String,
    pub vehicle_raw: String,
    /// `(unit_id, raw_block)` for every accessory currently referenced by the vehicle.
    pub accessory_raws: Vec<(String, String)>,
}

impl SiiDocument {
    /// Reads, decrypts/decodes (`ScsC`, `3nK`, `BSII`, or plain text), and parses a `game.sii` file.
    pub fn open_file(path: impl AsRef<Path>) -> Result<Self, SiiError> {
        let bytes = fs::read(path.as_ref())
            .map_err(|e| SiiError::InvalidData(format!("failed to read save file: {e}")))?;
        let (text, format) = decode_sii_with_format(&bytes)?;
        let mut doc = Self::parse_text(&text)?;
        doc.source_format = format;
        Ok(doc)
    }

    /// Parses textual `SiiNunit` content into a lossless AST preserving untouched units verbatim.
    pub fn parse_text(text: &str) -> Result<Self, SiiError> {
        let line_ending = if text.contains("\r\n") { "\r\n" } else { "\n" }.to_owned();
        let trimmed_bom = text.strip_prefix('\u{FEFF}').unwrap_or(text);

        let mut entries: Vec<DocEntry> = Vec::new();
        let mut unit_index: HashMap<String, usize> = HashMap::new();
        let mut raw_accum = String::new();

        let bytes = trimmed_bom.as_bytes();
        let mut pos = 0usize;
        let len = bytes.len();

        while pos < len {
            let line_start = pos;
            while pos < len && bytes[pos] != b'\n' {
                pos += 1;
            }
            let line_end_no_nl = if pos > line_start && bytes[pos - 1] == b'\r' {
                pos - 1
            } else {
                pos
            };
            let line = &trimmed_bom[line_start..line_end_no_nl];
            let next_pos = if pos < len { pos + 1 } else { pos };

            if let Some((unit_type, unit_id)) = parse_unit_header(line) {
                if !raw_accum.is_empty() {
                    entries.push(DocEntry::Raw(std::mem::take(&mut raw_accum)));
                }
                let unit_start = line_start;
                let mut cursor = next_pos;
                let mut found_end = None;
                let mut body_lines = Vec::new();
                let mut closing_raw = String::new();
                while cursor < len {
                    let bl_start = cursor;
                    while cursor < len && bytes[cursor] != b'\n' {
                        cursor += 1;
                    }
                    let bl_end_no_nl = if cursor > bl_start && bytes[cursor - 1] == b'\r' {
                        cursor - 1
                    } else {
                        cursor
                    };
                    let bl = &trimmed_bom[bl_start..bl_end_no_nl];
                    let bl_next = if cursor < len { cursor + 1 } else { cursor };
                    if is_unit_close_line(bl) {
                        closing_raw = bl.to_owned();
                        found_end = Some((bl_end_no_nl, bl_next));
                        break;
                    }
                    body_lines.push(bl.to_owned());
                    cursor = bl_next;
                }
                let (block_end, after_block) = found_end.ok_or_else(|| {
                    SiiError::InvalidData(format!(
                        "unterminated SII unit block: {unit_type} : {unit_id}"
                    ))
                })?;

                let raw_block = trimmed_bom[unit_start..block_end].to_owned();
                let idx = entries.len();
                unit_index.entry(unit_id.clone()).or_insert(idx);
                entries.push(DocEntry::Unit(SiiUnit {
                    unit_type,
                    unit_id,
                    header_raw: line.to_owned(),
                    closing_raw,
                    body_lines,
                    raw_block,
                    dirty: false,
                }));
                if after_block > block_end {
                    raw_accum.push_str(&trimmed_bom[block_end..after_block]);
                }
                pos = after_block;
            } else {
                raw_accum.push_str(&trimmed_bom[line_start..next_pos]);
                pos = next_pos;
            }
        }

        if !raw_accum.is_empty() {
            entries.push(DocEntry::Raw(raw_accum));
        }

        if unit_index.is_empty() && !trimmed_bom.contains("SiiNunit") {
            return Err(SiiError::InvalidData(
                "input does not contain SiiNunit header or valid unit blocks".to_owned(),
            ));
        }

        Ok(Self {
            line_ending,
            source_format: SiiFormat::Text,
            entries,
            unit_index,
            created_unit_ids: HashSet::new(),
        })
    }

    /// Returns the outermost format detected when loading this document.
    pub fn source_format(&self) -> SiiFormat {
        self.source_format
    }

    /// Returns the line ending detected from the source text (`\r\n` or `\n`).
    pub fn line_ending(&self) -> &str {
        &self.line_ending
    }

    /// Returns total number of parsed unit blocks.
    pub fn unit_count(&self) -> usize {
        self.unit_index.len()
    }

    /// Serializes the full document back to SII text, keeping untouched units byte-identical.
    pub fn serialize(&self) -> String {
        let mut out = String::with_capacity(self.entries.len().saturating_mul(128));
        let mut prev_was_unit = false;
        for entry in &self.entries {
            match entry {
                DocEntry::Raw(raw) => {
                    if prev_was_unit && !raw.starts_with('\n') && !raw.starts_with("\r\n") {
                        out.push_str(&self.line_ending);
                    }
                    out.push_str(raw);
                    prev_was_unit = false;
                }
                DocEntry::Unit(unit) => {
                    if prev_was_unit {
                        out.push_str(&self.line_ending);
                        out.push_str(&self.line_ending);
                    }
                    out.push_str(&unit.serialize(&self.line_ending));
                    prev_was_unit = true;
                }
            }
        }
        if prev_was_unit {
            out.push_str(&self.line_ending);
        }
        out
    }

    /// Looks up a unit by exact ID.
    pub fn get_unit(&self, unit_id: &str) -> Option<&SiiUnit> {
        let idx = *self.unit_index.get(unit_id)?;
        match self.entries.get(idx)? {
            DocEntry::Unit(u) => Some(u),
            DocEntry::Raw(_) => None,
        }
    }

    /// Looks up a mutable unit by exact ID.
    pub fn get_unit_mut(&mut self, unit_id: &str) -> Option<&mut SiiUnit> {
        let idx = *self.unit_index.get(unit_id)?;
        match self.entries.get_mut(idx)? {
            DocEntry::Unit(u) => Some(u),
            DocEntry::Raw(_) => None,
        }
    }

    /// Returns the first unit matching `unit_type`.
    pub fn find_first_unit_by_type(&self, unit_type: &str) -> Option<&SiiUnit> {
        self.entries.iter().find_map(|e| match e {
            DocEntry::Unit(u) if u.unit_type == unit_type => Some(u),
            _ => None,
        })
    }

    /// Generates a collision-free 3-part `_nameless.XXX.XXXX.XXXX` ID unique across the document.
    pub fn generate_nameless_id(&self, reserved: &HashSet<String>) -> String {
        let mut high = 0x2a0u32;
        let mut mid = 0x1000u32;
        let mut low = 0x0010u32;

        // Seed from existing 3-part IDs so generated IDs blend cleanly with ETS2 conventions.
        for id in self.unit_index.keys() {
            if let Some((h, m, l)) = parse_three_part_nameless(id) {
                if (h, m, l) >= (high, mid, low) {
                    high = h;
                    mid = m;
                    low = l.saturating_add(0x10);
                }
            }
        }

        loop {
            if low > 0xFFFF {
                low = 0x0010;
                mid = mid.saturating_add(1);
            }
            if mid > 0xFFFF {
                mid = 0x0001;
                high = high.saturating_add(1);
            }
            let candidate = format!("_nameless.{high:x}.{mid:04x}.{low:04x}");
            if !self.unit_index.contains_key(&candidate) && !reserved.contains(&candidate) {
                return candidate;
            }
            low += 0x10;
        }
    }

    /// Extracts player trucks, trailers, active assignments (legacy & ETS2 1.62+),
    /// and all connected accessories with stacked counts and sparse hookup pairs.
    pub fn extract_garage(&self) -> Result<SaveGarageData, SiiError> {
        let player = self.find_first_unit_by_type("player").ok_or_else(|| {
            SiiError::InvalidData("missing 'player' unit in game.sii".to_owned())
        })?;

        let mut assigned_truck_id = non_null_ref(player.get_scalar("assigned_truck"));
        let mut my_truck_id = non_null_ref(player.get_scalar("my_truck"));
        let mut my_trailer_id = non_null_ref(player.get_scalar("my_trailer"));
        let mut assigned_trailer_id = non_null_ref(player.get_scalar("assigned_trailer"));

        // ETS2 1.62+ stores active vehicle/trailer wrappers in `assigned_vehicles` and `my_vehicles[]`.
        if let Some(wrapper_id) = non_null_ref(player.get_scalar("assigned_vehicles")) {
            if let Some(wrapper) = self.get_unit(&wrapper_id) {
                if assigned_truck_id.is_none() {
                    assigned_truck_id = non_null_ref(wrapper.get_scalar("vehicle"));
                }
                if assigned_trailer_id.is_none() {
                    assigned_trailer_id = non_null_ref(wrapper.get_scalar("trailer"));
                }
            }
        }
        for (_, raw_wrapper_id) in player.get_array_ordered("my_vehicles") {
            if let Some(wrapper_id) = non_null_ref(Some(raw_wrapper_id)) {
                if let Some(wrapper) = self.get_unit(&wrapper_id) {
                    if my_truck_id.is_none() {
                        if let Some(v_id) = non_null_ref(wrapper.get_scalar("vehicle")) {
                            if self.get_unit(&v_id).is_some()
                                && player
                                    .get_array_ordered("trucks")
                                    .iter()
                                    .any(|(_, t)| t.trim() == v_id)
                            {
                                my_truck_id = Some(v_id);
                            }
                        }
                    }
                    if my_trailer_id.is_none() {
                        my_trailer_id = non_null_ref(wrapper.get_scalar("trailer"));
                    }
                }
            }
        }

        let truck_ids: Vec<String> = player
            .get_array_ordered("trucks")
            .into_iter()
            .filter_map(|(_, v)| non_null_ref(Some(v)))
            .collect();
        let trailer_ids: Vec<String> = player
            .get_array_ordered("trailers")
            .into_iter()
            .filter_map(|(_, v)| non_null_ref(Some(v)))
            .collect();

        let mut trucks = Vec::with_capacity(truck_ids.len());
        for tid in &truck_ids {
            if let Some(summary) = self.extract_vehicle(
                tid,
                false,
                assigned_truck_id.as_deref() == Some(tid.as_str()),
                my_truck_id.as_deref() == Some(tid.as_str()),
            ) {
                trucks.push(summary);
            }
        }

        let mut trailers = Vec::with_capacity(trailer_ids.len());
        for tr_id in &trailer_ids {
            let is_assigned = assigned_trailer_id.as_deref() == Some(tr_id.as_str());
            let is_my = my_trailer_id.as_deref() == Some(tr_id.as_str());
            if let Some(summary) = self.extract_vehicle(tr_id, true, is_assigned, is_my) {
                trailers.push(summary);
            }
        }

        Ok(SaveGarageData {
            source_format: format_label(self.source_format).to_owned(),
            player_unit_id: Some(player.unit_id.clone()),
            assigned_truck_id,
            my_truck_id,
            my_trailer_id,
            trucks,
            trailers,
            total_units: self.unit_index.len(),
        })
    }

    /// Extracts one truck or trailer unit with all of its linked accessories.
    pub fn extract_vehicle(
        &self,
        vehicle_id: &str,
        is_trailer: bool,
        is_assigned: bool,
        is_player_vehicle: bool,
    ) -> Option<VehicleSummary> {
        let unit = self.get_unit(vehicle_id)?;
        let acc_refs = unit.get_array_ordered("accessories");

        // Pre-pass to compute stacked counts per slot category.
        let mut slot_totals: HashMap<String, usize> = HashMap::new();
        let mut raw_acc: Vec<(usize, String, &SiiUnit, String, String)> =
            Vec::with_capacity(acc_refs.len());

        for (arr_idx, raw_ref) in acc_refs {
            let Some(acc_id) = non_null_ref(Some(raw_ref)) else {
                continue;
            };
            let Some(acc_unit) = self.get_unit(&acc_id) else {
                continue;
            };
            let data_path = acc_unit.get_string("data_path").unwrap_or_default();
            let slot_cat = derive_slot_category(&acc_unit.unit_type, &data_path);
            if acc_unit.unit_type == "vehicle_addon_accessory" {
                *slot_totals.entry(slot_cat.clone()).or_insert(0) += 1;
            }
            raw_acc.push((arr_idx, acc_id, acc_unit, data_path, slot_cat));
        }

        let mut slot_seen: HashMap<String, usize> = HashMap::new();
        let mut accessories = Vec::with_capacity(raw_acc.len());
        let mut brand: Option<String> = None;
        let mut model: Option<String> = None;

        for (arr_idx, acc_id, acc_unit, data_path, slot_cat) in raw_acc {
            if brand.is_none() {
                if let Some((b, m)) = parse_brand_model_from_data_path(&data_path) {
                    brand = Some(b);
                    model = Some(m);
                }
            }
            let (stack_index, stack_count) = if acc_unit.unit_type == "vehicle_addon_accessory" {
                let idx = *slot_seen.get(&slot_cat).unwrap_or(&0);
                slot_seen.insert(slot_cat.clone(), idx + 1);
                let total = *slot_totals.get(&slot_cat).unwrap_or(&1);
                (idx, total)
            } else {
                (0, 1)
            };

            let paint_color_raw = acc_unit.get_scalar("paint_color");
            let paint_color = paint_color_raw
                .as_deref()
                .and_then(|v| parse_sii_rgb(v).ok());
            let refund = acc_unit
                .get_scalar("refund")
                .and_then(|v| v.parse::<i64>().ok());
            let offset = acc_unit
                .get_scalar("offset")
                .and_then(|v| v.parse::<i32>().ok());
            let slots = extract_slot_hookup_pairs(acc_unit);
            let is_interior = is_interior_slot(&slot_cat, &data_path);

            accessories.push(AccessorySummary {
                accessory_index: arr_idx,
                unit_id: acc_id,
                unit_type: acc_unit.unit_type.clone(),
                slot_category: slot_cat,
                data_path,
                is_interior,
                stack_index,
                stack_count,
                paint_color,
                paint_color_raw,
                refund,
                slots,
                base_color: acc_unit
                    .get_scalar("base_color")
                    .and_then(|v| parse_sii_rgb(&v).ok()),
                flip_color: acc_unit
                    .get_scalar("flip_color")
                    .and_then(|v| parse_sii_rgb(&v).ok()),
                flake_color: acc_unit
                    .get_scalar("flake_color")
                    .and_then(|v| parse_sii_rgb(&v).ok()),
                mask_r_color: acc_unit
                    .get_scalar("mask_r_color")
                    .and_then(|v| parse_sii_rgb(&v).ok()),
                mask_g_color: acc_unit
                    .get_scalar("mask_g_color")
                    .and_then(|v| parse_sii_rgb(&v).ok()),
                mask_b_color: acc_unit
                    .get_scalar("mask_b_color")
                    .and_then(|v| parse_sii_rgb(&v).ok()),
                offset,
            });
        }

        Some(VehicleSummary {
            unit_id: unit.unit_id.clone(),
            unit_type: unit.unit_type.clone(),
            is_trailer,
            is_assigned,
            is_player_vehicle,
            brand,
            model,
            license_plate: unit.get_string("license_plate"),
            odometer: unit
                .get_scalar("odometer")
                .and_then(|v| v.parse::<i64>().ok()),
            accessories,
        })
    }

    /// Captures a compact snapshot of a single vehicle and its accessory units for Undo/Redo.
    pub fn capture_vehicle_snapshot(&self, vehicle_id: &str) -> Result<VehicleSnapshot, SiiError> {
        let vehicle = self
            .get_unit(vehicle_id)
            .ok_or_else(|| SiiError::InvalidData(format!("vehicle not found: {vehicle_id}")))?;
        let vehicle_raw = vehicle.to_raw_block(&self.line_ending);
        let mut accessory_raws = Vec::new();
        for (_, raw_ref) in vehicle.get_array_ordered("accessories") {
            if let Some(acc_id) = non_null_ref(Some(raw_ref)) {
                if let Some(acc_unit) = self.get_unit(&acc_id) {
                    accessory_raws.push((acc_id, acc_unit.to_raw_block(&self.line_ending)));
                }
            }
        }
        Ok(VehicleSnapshot {
            vehicle_id: vehicle_id.to_owned(),
            vehicle_raw,
            accessory_raws,
        })
    }

    /// Restores a previously captured vehicle snapshot (used by Undo/Redo).
    pub fn apply_vehicle_snapshot(&mut self, snapshot: &VehicleSnapshot) -> Result<(), SiiError> {
        // Remove any accessory units currently on the vehicle that are not in the snapshot.
        let keep_ids: HashSet<&str> = snapshot
            .accessory_raws
            .iter()
            .map(|(id, _)| id.as_str())
            .collect();
        let current_ids: Vec<String> = self
            .get_unit(&snapshot.vehicle_id)
            .ok_or_else(|| {
                SiiError::InvalidData(format!("vehicle not found: {}", snapshot.vehicle_id))
            })?
            .get_array_ordered("accessories")
            .into_iter()
            .filter_map(|(_, v)| non_null_ref(Some(v)))
            .collect();

        for id in current_ids {
            if !keep_ids.contains(id.as_str()) && self.created_unit_ids.contains(&id) {
                self.remove_unit_by_id(&id);
                self.created_unit_ids.remove(&id);
            }
        }

        // Restore or re-insert vehicle unit.
        let restored_vehicle = SiiUnit::from_raw_block(&snapshot.vehicle_raw)?;
        if let Some(idx) = self.unit_index.get(&snapshot.vehicle_id).copied() {
            self.entries[idx] = DocEntry::Unit(restored_vehicle);
        } else {
            return Err(SiiError::InvalidData(format!(
                "vehicle missing during snapshot restore: {}",
                snapshot.vehicle_id
            )));
        }

        // Restore or re-insert every accessory unit in the snapshot.
        let insert_anchor = self.find_accessory_insert_index(&snapshot.vehicle_id);
        let mut inserted_offset = 0usize;
        for (acc_id, raw) in &snapshot.accessory_raws {
            let restored = SiiUnit::from_raw_block(raw)?;
            if let Some(idx) = self.unit_index.get(acc_id).copied() {
                self.entries[idx] = DocEntry::Unit(restored);
            } else {
                let target = insert_anchor + inserted_offset;
                self.insert_unit_at(target, restored);
                inserted_offset += 1;
            }
        }
        Ok(())
    }

    /// Adds a new accessory block to `vehicle_id` (supports stacking duplicate slots).
    pub fn add_accessory(&mut self, req: AddAccessoryRequest) -> Result<String, SiiError> {
        if !ACCESSORY_UNIT_TYPES.contains(&req.unit_type.as_str()) {
            return Err(SiiError::InvalidData(format!(
                "unsupported accessory unit type: {}",
                req.unit_type
            )));
        }
        if self.get_unit(&req.vehicle_id).is_none() {
            return Err(SiiError::InvalidData(format!(
                "vehicle not found: {}",
                req.vehicle_id
            )));
        }
        if req.data_path.trim().is_empty() {
            return Err(SiiError::InvalidData(
                "accessory data_path must not be empty".to_owned(),
            ));
        }

        let new_id = self.generate_nameless_id(&HashSet::new());
        let mut body_lines = Vec::new();
        if req.unit_type == "vehicle_addon_accessory" {
            let names: Vec<String> = req
                .hookups
                .iter()
                .map(|p| format_sii_token(&p.slot_name))
                .collect();
            let hookups: Vec<String> = req
                .hookups
                .iter()
                .map(|p| format_sii_quoted(&p.slot_hookup))
                .collect();
            body_lines.push(format!(" slot_name: {}", names.len()));
            for (i, n) in names.iter().enumerate() {
                body_lines.push(format!(" slot_name[{i}]: {n}"));
            }
            body_lines.push(format!(" slot_hookup: {}", hookups.len()));
            for (i, h) in hookups.iter().enumerate() {
                body_lines.push(format!(" slot_hookup[{i}]: {h}"));
            }
        } else if req.unit_type == "vehicle_wheel_accessory" {
            body_lines.push(" offset: 0".to_owned());
        }

        if let Some(raw) = &req.paint_color_raw {
            body_lines.push(format!(" paint_color: {raw}"));
        } else if let Some(rgb) = req.paint_color {
            body_lines.push(format!(" paint_color: {}", format_sii_rgb(rgb)));
        }

        body_lines.push(format!(
            " data_path: {}",
            format_sii_quoted(req.data_path.trim())
        ));
        if let Some(refund) = req.refund {
            body_lines.push(format!(" refund: {refund}"));
        }

        let unit = SiiUnit::new(req.unit_type, new_id.clone(), body_lines);
        let insert_idx = self.find_accessory_insert_index(&req.vehicle_id);
        self.insert_unit_at(insert_idx, unit);
        self.created_unit_ids.insert(new_id.clone());

        self.append_vehicle_accessory_ref(&req.vehicle_id, &new_id)?;
        Ok(new_id)
    }

    /// Updates fields on an existing accessory belonging to `vehicle_id`.
    pub fn update_accessory(&mut self, req: UpdateAccessoryRequest) -> Result<(), SiiError> {
        let vehicle = self
            .get_unit(&req.vehicle_id)
            .ok_or_else(|| SiiError::InvalidData(format!("vehicle not found: {}", req.vehicle_id)))?;
        let owns = vehicle
            .get_array_ordered("accessories")
            .iter()
            .any(|(_, v)| v.trim() == req.accessory_id);
        if !owns {
            return Err(SiiError::InvalidData(format!(
                "accessory {} is not attached to vehicle {}",
                req.accessory_id, req.vehicle_id
            )));
        }

        let unit = self.get_unit_mut(&req.accessory_id).ok_or_else(|| {
            SiiError::InvalidData(format!("accessory unit not found: {}", req.accessory_id))
        })?;

        if let Some(path) = req.data_path {
            if path.trim().is_empty() {
                return Err(SiiError::InvalidData(
                    "accessory data_path must not be empty".to_owned(),
                ));
            }
            unit.set_scalar("data_path", &format_sii_quoted(path.trim()));
        }
        if req.clear_paint_color {
            unit.remove_scalar("paint_color");
        } else if let Some(rgb) = req.paint_color {
            unit.set_scalar("paint_color", &format_sii_rgb(rgb));
        }
        if req.clear_refund {
            unit.remove_scalar("refund");
        } else if let Some(refund) = req.refund {
            unit.set_scalar("refund", &refund.to_string());
        }
        if let Some(hookups) = req.hookups {
            unit.set_slot_hookups(&hookups);
        }
        Ok(())
    }

    /// Removes an accessory reference from `vehicle_id` and deletes its unit block
    /// if no other vehicle or trailer references it.
    pub fn remove_accessory(&mut self, vehicle_id: &str, accessory_id: &str) -> Result<(), SiiError> {
        let vehicle = self
            .get_unit_mut(vehicle_id)
            .ok_or_else(|| SiiError::InvalidData(format!("vehicle not found: {vehicle_id}")))?;
        let mut refs: Vec<String> = vehicle
            .get_array_ordered("accessories")
            .into_iter()
            .map(|(_, v)| v)
            .collect();
        let before = refs.len();
        refs.retain(|v| v.trim() != accessory_id);
        if refs.len() == before {
            return Err(SiiError::InvalidData(format!(
                "accessory {accessory_id} not found on vehicle {vehicle_id}"
            )));
        }
        vehicle.set_array("accessories", &refs);

        if !self.is_unit_referenced_by_any_vehicle(accessory_id) {
            self.remove_unit_by_id(accessory_id);
            self.created_unit_ids.remove(accessory_id);
        }
        Ok(())
    }

    /// Updates paint job path and optional color channels on a vehicle's `vehicle_paint_job_accessory`.
    pub fn update_paint_job(&mut self, req: UpdatePaintJobRequest) -> Result<String, SiiError> {
        let paint_id = self
            .get_unit(&req.vehicle_id)
            .ok_or_else(|| SiiError::InvalidData(format!("vehicle not found: {}", req.vehicle_id)))?
            .get_array_ordered("accessories")
            .into_iter()
            .filter_map(|(_, v)| non_null_ref(Some(v)))
            .find(|id| {
                self.get_unit(id)
                    .is_some_and(|u| u.unit_type == "vehicle_paint_job_accessory")
            });

        let target_id = if let Some(id) = paint_id {
            id
        } else {
            let new_path = req.data_path.clone().ok_or_else(|| {
                SiiError::InvalidData(
                    "vehicle has no paint job accessory and no data_path was provided".to_owned(),
                )
            })?;
            self.add_accessory(AddAccessoryRequest {
                vehicle_id: req.vehicle_id.clone(),
                unit_type: "vehicle_paint_job_accessory".to_owned(),
                data_path: new_path,
                paint_color: None,
                paint_color_raw: None,
                refund: Some(0),
                hookups: Vec::new(),
            })?
        };

        let unit = self.get_unit_mut(&target_id).ok_or_else(|| {
            SiiError::InvalidData(format!("paint job unit missing: {target_id}"))
        })?;
        if let Some(path) = req.data_path {
            if !path.trim().is_empty() {
                unit.set_scalar("data_path", &format_sii_quoted(path.trim()));
            }
        }
        if let Some(c) = req.base_color {
            unit.set_scalar("base_color", &format_sii_rgb(c));
        }
        if let Some(c) = req.flip_color {
            unit.set_scalar("flip_color", &format_sii_rgb(c));
        }
        if let Some(c) = req.flake_color {
            unit.set_scalar("flake_color", &format_sii_rgb(c));
        }
        if let Some(c) = req.mask_r_color {
            unit.set_scalar("mask_r_color", &format_sii_rgb(c));
        }
        if let Some(c) = req.mask_g_color {
            unit.set_scalar("mask_g_color", &format_sii_rgb(c));
        }
        if let Some(c) = req.mask_b_color {
            unit.set_scalar("mask_b_color", &format_sii_rgb(c));
        }
        Ok(target_id)
    }

    /// Parses pasted SII accessory snippets, assigns fresh collision-free 3-part
    /// `_nameless.XXX.XXXX.XXXX` IDs, attaches them to `vehicle_id` (allowing stacked slots),
    /// and preserves hex floats, sparse hookups, and optional fields verbatim.
    pub fn import_snippet(
        &mut self,
        vehicle_id: &str,
        snippet_text: &str,
    ) -> Result<SnippetImportResult, SiiError> {
        if self.get_unit(vehicle_id).is_none() {
            return Err(SiiError::InvalidData(format!(
                "vehicle not found: {vehicle_id}"
            )));
        }

        let parsed_units = parse_snippet_units(snippet_text)?;
        if parsed_units.is_empty() {
            return Err(SiiError::InvalidData(
                "snippet contains no vehicle accessory unit blocks".to_owned(),
            ));
        }

        let mut existing_slot_counts: HashMap<String, usize> = HashMap::new();
        if let Some(summary) = self.extract_vehicle(vehicle_id, false, false, false) {
            for acc in summary.accessories {
                if acc.unit_type == "vehicle_addon_accessory" {
                    *existing_slot_counts.entry(acc.slot_category).or_insert(0) += 1;
                }
            }
        }

        let mut reserved = HashSet::new();
        let mut imported_unit_ids = Vec::with_capacity(parsed_units.len());
        let mut old_to_new_ids = Vec::with_capacity(parsed_units.len());
        let mut slot_categories = Vec::with_capacity(parsed_units.len());
        let mut stacked_set = HashSet::new();

        let mut insert_idx = self.find_accessory_insert_index(vehicle_id);
        for mut unit in parsed_units {
            if !ACCESSORY_UNIT_TYPES.contains(&unit.unit_type.as_str()) {
                return Err(SiiError::InvalidData(format!(
                    "unsupported snippet unit type: {}",
                    unit.unit_type
                )));
            }
            let old_id = unit.unit_id.clone();
            let new_id = self.generate_nameless_id(&reserved);
            reserved.insert(new_id.clone());

            let data_path = unit.get_string("data_path").unwrap_or_default();
            let slot_cat = derive_slot_category(&unit.unit_type, &data_path);
            if unit.unit_type == "vehicle_addon_accessory" {
                let count = existing_slot_counts.entry(slot_cat.clone()).or_insert(0);
                *count += 1;
                if *count > 1 {
                    stacked_set.insert(slot_cat.clone());
                }
            }

            unit.set_unit_id(new_id.clone());
            self.insert_unit_at(insert_idx, unit);
            insert_idx += 1;
            self.created_unit_ids.insert(new_id.clone());
            self.append_vehicle_accessory_ref(vehicle_id, &new_id)?;

            imported_unit_ids.push(new_id.clone());
            old_to_new_ids.push((old_id, new_id));
            slot_categories.push(slot_cat);
        }

        let mut stacked_slots: Vec<String> = stacked_set.into_iter().collect();
        stacked_slots.sort();

        Ok(SnippetImportResult {
            vehicle_id: vehicle_id.to_owned(),
            imported_unit_ids,
            old_to_new_ids,
            slot_categories,
            stacked_slots,
        })
    }

    /// Exports selected accessories (or all `vehicle_addon_accessory` blocks when empty)
    /// as a clean standalone SII snippet preserving IEEE-754 hex floats and optional fields.
    pub fn export_snippet(
        &self,
        vehicle_id: &str,
        accessory_ids: &[String],
    ) -> Result<String, SiiError> {
        let vehicle = self
            .get_unit(vehicle_id)
            .ok_or_else(|| SiiError::InvalidData(format!("vehicle not found: {vehicle_id}")))?;

        let filter: Option<HashSet<&str>> = if accessory_ids.is_empty() {
            None
        } else {
            Some(accessory_ids.iter().map(String::as_str).collect())
        };

        let mut blocks = Vec::new();
        for (_, raw_ref) in vehicle.get_array_ordered("accessories") {
            let Some(acc_id) = non_null_ref(Some(raw_ref)) else {
                continue;
            };
            let Some(unit) = self.get_unit(&acc_id) else {
                continue;
            };
            let include = match &filter {
                Some(set) => set.contains(acc_id.as_str()),
                None => unit.unit_type == "vehicle_addon_accessory",
            };
            if include {
                blocks.push(format_clean_accessory_snippet(unit));
            }
        }

        if blocks.is_empty() {
            return Err(SiiError::InvalidData(
                "no matching accessories found to export".to_owned(),
            ));
        }

        Ok(blocks.join("\n\n"))
    }

    /// Validates duplicate unit IDs, `player` references, `accessories[]` counts/targets,
    /// and ensures no newly created accessory block is orphaned.
    pub fn verify_integrity(&self) -> IntegrityReport {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        let mut seen_ids: HashSet<&str> = HashSet::with_capacity(self.entries.len());
        let mut referenced_accessories: HashSet<String> = HashSet::new();

        for entry in &self.entries {
            if let DocEntry::Unit(unit) = entry {
                if !seen_ids.insert(unit.unit_id.as_str()) {
                    errors.push(format!("duplicate unit id: {}", unit.unit_id));
                }
            }
        }

        let mut vehicles_checked = 0usize;
        let mut trailers_checked = 0usize;
        let mut accessories_checked = 0usize;
        let mut owners_to_check: Vec<(String, bool)> = Vec::new();

        if let Some(player) = self.find_first_unit_by_type("player") {
            for array_key in ["trucks", "trailers"] {
                let declared = player.get_array_declared_count(array_key);
                let items = player.get_array_ordered(array_key);
                if let Some(count) = declared {
                    if count != items.len() {
                        errors.push(format!(
                            "player.{array_key} count mismatch (declared {count}, found {})",
                            items.len()
                        ));
                    }
                }
                for (expected_idx, (actual_idx, raw_ref)) in items.iter().enumerate() {
                    if *actual_idx != expected_idx {
                        errors.push(format!(
                            "player.{array_key}: non-contiguous index (expected {expected_idx}, found {actual_idx})"
                        ));
                    }
                    if let Some(target_id) = non_null_ref(Some(raw_ref.clone())) {
                        owners_to_check.push((target_id, array_key == "trailers"));
                    }
                }
            }
        } else {
            errors.push("missing 'player' unit".to_owned());
        }

        for (owner_id, is_trailer) in owners_to_check {
            let Some(owner) = self.get_unit(&owner_id) else {
                errors.push(format!("missing vehicle/trailer unit: {owner_id}"));
                continue;
            };
            if is_trailer {
                trailers_checked += 1;
            } else {
                vehicles_checked += 1;
            }

            let declared = owner.get_array_declared_count("accessories");
            let items = owner.get_array_ordered("accessories");
            if let Some(count) = declared {
                if count != items.len() {
                    errors.push(format!(
                        "{owner_id}: accessories count mismatch (declared {count}, found {})",
                        items.len()
                    ));
                }
            }
            for (expected_idx, (actual_idx, raw_ref)) in items.iter().enumerate() {
                if *actual_idx != expected_idx {
                    errors.push(format!(
                        "{owner_id}: non-contiguous accessories index (expected {expected_idx}, found {actual_idx})"
                    ));
                }
                if let Some(target_id) = non_null_ref(Some(raw_ref.clone())) {
                    accessories_checked += 1;
                    if self.get_unit(&target_id).is_none() {
                        errors.push(format!(
                            "{owner_id}: dangling accessory reference accessories[{actual_idx}] -> {target_id}"
                        ));
                    } else {
                        referenced_accessories.insert(target_id);
                    }
                }
            }
        }

        // Also mark references from buses/cars/AI vehicles so we don't falsely warn on them.
        for entry in &self.entries {
            if let DocEntry::Unit(unit) = entry {
                if unit.unit_type == "vehicle" || unit.unit_type == "trailer" {
                    for (_, raw_ref) in unit.get_array_ordered("accessories") {
                        if let Some(target_id) = non_null_ref(Some(raw_ref)) {
                            referenced_accessories.insert(target_id);
                        }
                    }
                }
            }
        }

        for created_id in &self.created_unit_ids {
            if !referenced_accessories.contains(created_id) {
                errors.push(format!("newly created orphan accessory unit: {created_id}"));
            }
        }

        let mut pre_existing_orphans = 0usize;
        for entry in &self.entries {
            if let DocEntry::Unit(unit) = entry {
                if ACCESSORY_UNIT_TYPES.contains(&unit.unit_type.as_str())
                    && !referenced_accessories.contains(&unit.unit_id)
                    && !self.created_unit_ids.contains(&unit.unit_id)
                {
                    pre_existing_orphans += 1;
                }
            }
        }
        if pre_existing_orphans > 0 {
            warnings.push(format!(
                "save already contains {pre_existing_orphans} unreferenced accessory unit(s)"
            ));
        }

        IntegrityReport {
            ok: errors.is_empty(),
            errors,
            warnings,
            vehicles_checked,
            trailers_checked,
            accessories_checked,
        }
    }

    /// Atomically writes the document: temp file -> sync -> re-parse -> verify integrity -> rename.
    pub fn save_atomic(&self, target_path: impl AsRef<Path>) -> Result<IntegrityReport, SiiError> {
        let target = target_path.as_ref();
        let parent = target.parent().ok_or_else(|| {
            SiiError::InvalidData("target save path has no parent directory".to_owned())
        })?;
        fs::create_dir_all(parent)
            .map_err(|e| SiiError::InvalidData(format!("failed to ensure save directory: {e}")))?;

        let file_name = target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("game.sii");
        let nonce = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp_path = parent.join(format!(".{file_name}.tmp.{}.{nonce}", std::process::id()));

        let payload = self.serialize();
        {
            let mut file = File::create(&tmp_path).map_err(|e| {
                SiiError::InvalidData(format!("failed to create temp save file: {e}"))
            })?;
            if let Err(e) = file.write_all(payload.as_bytes()).and_then(|_| file.sync_all()) {
                let _ = fs::remove_file(&tmp_path);
                return Err(SiiError::InvalidData(format!(
                    "failed to write temp save file: {e}"
                )));
            }
        }

        // Re-read and re-parse written temp file to guarantee disk round-trip integrity.
        let reread = match fs::read_to_string(&tmp_path) {
            Ok(text) => text,
            Err(e) => {
                let _ = fs::remove_file(&tmp_path);
                return Err(SiiError::InvalidData(format!(
                    "failed to re-read temp save file: {e}"
                )));
            }
        };
        let mut reparsed = match Self::parse_text(&reread) {
            Ok(doc) => doc,
            Err(e) => {
                let _ = fs::remove_file(&tmp_path);
                return Err(SiiError::InvalidData(format!(
                    "temp save re-parse failed: {e}"
                )));
            }
        };
        reparsed.created_unit_ids = self.created_unit_ids.clone();
        let report = reparsed.verify_integrity();
        if !report.ok {
            let _ = fs::remove_file(&tmp_path);
            return Err(SiiError::InvalidData(format!(
                "save integrity check failed: {}",
                report.errors.join("; ")
            )));
        }

        if let Err(e) = fs::rename(&tmp_path, target) {
            let _ = fs::remove_file(&tmp_path);
            return Err(SiiError::InvalidData(format!(
                "atomic rename failed: {e}"
            )));
        }

        Ok(report)
    }

    fn find_accessory_insert_index(&self, vehicle_id: &str) -> usize {
        let mut last_idx = self.unit_index.get(vehicle_id).copied();
        if let Some(vehicle) = self.get_unit(vehicle_id) {
            for (_, raw_ref) in vehicle.get_array_ordered("accessories") {
                if let Some(acc_id) = non_null_ref(Some(raw_ref)) {
                    if let Some(&idx) = self.unit_index.get(&acc_id) {
                        last_idx = Some(match last_idx {
                            Some(cur) => cur.max(idx),
                            None => idx,
                        });
                    }
                }
            }
        }
        match last_idx {
            Some(idx) => idx + 1,
            None => self.entries.len(),
        }
    }

    fn insert_unit_at(&mut self, index: usize, unit: SiiUnit) {
        let clamped = index.min(self.entries.len());
        let id = unit.unit_id.clone();
        self.entries.insert(clamped, DocEntry::Unit(unit));
        self.rebuild_unit_index_from(clamped, Some(&id));
    }

    fn remove_unit_by_id(&mut self, unit_id: &str) {
        if let Some(idx) = self.unit_index.remove(unit_id) {
            self.entries.remove(idx);
            self.rebuild_unit_index_from(idx, None);
        }
    }

    fn rebuild_unit_index_from(&mut self, start: usize, _added: Option<&str>) {
        // Re-index from `start` forward to keep `unit_index` exact with minimal work.
        self.unit_index.retain(|_, v| *v < start);
        for (idx, entry) in self.entries.iter().enumerate().skip(start) {
            if let DocEntry::Unit(u) = entry {
                self.unit_index.entry(u.unit_id.clone()).or_insert(idx);
            }
        }
    }

    fn append_vehicle_accessory_ref(
        &mut self,
        vehicle_id: &str,
        accessory_id: &str,
    ) -> Result<(), SiiError> {
        let vehicle = self
            .get_unit_mut(vehicle_id)
            .ok_or_else(|| SiiError::InvalidData(format!("vehicle not found: {vehicle_id}")))?;
        let mut refs: Vec<String> = vehicle
            .get_array_ordered("accessories")
            .into_iter()
            .map(|(_, v)| v)
            .collect();
        refs.push(accessory_id.to_owned());
        vehicle.set_array("accessories", &refs);
        Ok(())
    }

    fn is_unit_referenced_by_any_vehicle(&self, target_id: &str) -> bool {
        self.entries.iter().any(|entry| match entry {
            DocEntry::Unit(u) if u.unit_type == "vehicle" || u.unit_type == "trailer" => u
                .get_array_ordered("accessories")
                .iter()
                .any(|(_, v)| v.trim() == target_id),
            _ => false,
        })
    }
}

/// Parses standalone pasted SII snippet text (with comments and optional `SiiNunit` wrapper).
pub fn parse_snippet_units(snippet_text: &str) -> Result<Vec<SiiUnit>, SiiError> {
    let cleaned = strip_snippet_comments(snippet_text);
    let mut units = Vec::new();
    let lines: Vec<&str> = cleaned.lines().collect();
    let mut i = 0usize;

    while i < lines.len() {
        let line = lines[i].trim();
        if let Some((unit_type, unit_id)) = parse_unit_header(line) {
            let mut body_lines = Vec::new();
            let mut closed = false;
            i += 1;
            while i < lines.len() {
                let inner = lines[i];
                if is_unit_close_line(inner) {
                    closed = true;
                    i += 1;
                    break;
                }
                if !inner.trim().is_empty() {
                    body_lines.push(if inner.starts_with(' ') || inner.starts_with('\t') {
                        inner.trim_end().to_owned()
                    } else {
                        format!(" {}", inner.trim())
                    });
                }
                i += 1;
            }
            if !closed {
                return Err(SiiError::InvalidData(format!(
                    "unterminated snippet unit block: {unit_type} : {unit_id}"
                )));
            }
            units.push(SiiUnit::new(unit_type, unit_id, body_lines));
        } else {
            i += 1;
        }
    }

    Ok(units)
}

/// Extracts paired `slot_name[i] <-> slot_hookup[i]` entries from a unit,
/// properly handling unordered or sparse indices.
pub fn extract_slot_hookup_pairs(unit: &SiiUnit) -> Vec<SlotHookupPair> {
    let names_ordered = unit.get_array_ordered("slot_name");
    let hookups_map: BTreeMap<usize, String> = unit
        .get_array_ordered("slot_hookup")
        .into_iter()
        .map(|(i, v)| (i, unquote_sii_value(&v)))
        .collect();

    let mut pairs = Vec::with_capacity(names_ordered.len().max(hookups_map.len()));
    let mut seen_indices = HashSet::new();

    for (idx, raw_name) in names_ordered {
        seen_indices.insert(idx);
        let slot_name = unquote_sii_value(&raw_name);
        let slot_hookup = hookups_map.get(&idx).cloned().unwrap_or_default();
        pairs.push(SlotHookupPair {
            index: idx,
            slot_name,
            slot_hookup,
        });
    }

    for (idx, slot_hookup) in hookups_map {
        if !seen_indices.contains(&idx) {
            pairs.push(SlotHookupPair {
                index: idx,
                slot_name: format!("slot_{idx}"),
                slot_hookup,
            });
        }
    }

    pairs
}

fn format_clean_accessory_snippet(unit: &SiiUnit) -> String {
    let mut lines = Vec::new();
    lines.push(format!("{} : {} {{", unit.unit_type, unit.unit_id));

    if unit.unit_type == "vehicle_addon_accessory" {
        let pairs = extract_slot_hookup_pairs(unit);
        lines.push(format!(" slot_name: {}", pairs.len()));
        for (i, p) in pairs.iter().enumerate() {
            lines.push(format!(" slot_name[{i}]: {}", format_sii_token(&p.slot_name)));
        }
        lines.push(format!(" slot_hookup: {}", pairs.len()));
        for (i, p) in pairs.iter().enumerate() {
            lines.push(format!(
                " slot_hookup[{i}]: {}",
                format_sii_quoted(&p.slot_hookup)
            ));
        }
    } else if unit.unit_type == "vehicle_wheel_accessory" {
        if let Some(offset) = unit.get_scalar("offset") {
            lines.push(format!(" offset: {offset}"));
        }
    }

    if let Some(paint_raw) = unit.get_scalar("paint_color") {
        let formatted = if is_hex_rgb(&paint_raw) {
            paint_raw
        } else if let Ok(rgb) = parse_sii_rgb(&paint_raw) {
            format_sii_rgb(rgb)
        } else {
            paint_raw
        };
        lines.push(format!(" paint_color: {formatted}"));
    }

    if unit.unit_type == "vehicle_paint_job_accessory" {
        for key in [
            "mask_r_color",
            "mask_g_color",
            "mask_b_color",
            "flake_color",
            "flip_color",
            "base_color",
        ] {
            if let Some(val) = unit.get_scalar(key) {
                lines.push(format!(" {key}: {val}"));
            }
        }
    }

    if let Some(data_path) = unit.get_scalar("data_path") {
        lines.push(format!(" data_path: {data_path}"));
    }
    if let Some(refund) = unit.get_scalar("refund") {
        lines.push(format!(" refund: {refund}"));
    }

    lines.push("}".to_owned());
    lines.join("\n")
}

fn parse_unit_header(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("//")
        || trimmed.starts_with('#')
        || trimmed.starts_with("SiiNunit")
        || !trimmed.ends_with('{')
    {
        return None;
    }
    let without_brace = trimmed[..trimmed.len() - 1].trim();
    let colon = without_brace.find(':')?;
    let unit_type = without_brace[..colon].trim();
    let unit_id = without_brace[colon + 1..].trim();
    if unit_type.is_empty() || unit_id.is_empty() {
        return None;
    }
    if !unit_type
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return None;
    }
    Some((unit_type.to_owned(), unit_id.to_owned()))
}

fn is_unit_close_line(line: &str) -> bool {
    line.trim() == "}"
}

fn non_null_ref(raw: Option<String>) -> Option<String> {
    let val = raw?.trim().to_owned();
    if val.is_empty() || val == "null" {
        None
    } else {
        Some(val)
    }
}

fn unquote_sii_value(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        inner.replace("\\\"", "\"").replace("\\\\", "\\")
    } else {
        trimmed.to_owned()
    }
}

fn format_sii_quoted(val: &str) -> String {
    let escaped = val.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn format_sii_token(val: &str) -> String {
    let trimmed = val.trim();
    if !trimmed.is_empty()
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        trimmed.to_owned()
    } else {
        format_sii_quoted(trimmed)
    }
}

fn strip_snippet_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let mut in_quotes = false;
        let mut escaped = false;
        let bytes = line.as_bytes();
        let mut end = bytes.len();
        let mut i = 0usize;
        while i < bytes.len() {
            let b = bytes[i];
            if escaped {
                escaped = false;
                i += 1;
                continue;
            }
            if b == b'\\' && in_quotes {
                escaped = true;
                i += 1;
                continue;
            }
            if b == b'"' {
                in_quotes = !in_quotes;
                i += 1;
                continue;
            }
            if !in_quotes {
                if b == b'#' || (b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/') {
                    end = i;
                    break;
                }
            }
            i += 1;
        }
        out.push_str(&line[..end]);
        out.push('\n');
    }
    out
}

fn parse_three_part_nameless(id: &str) -> Option<(u32, u32, u32)> {
    let rest = id.strip_prefix("_nameless.")?;
    let mut parts = rest.split('.');
    let h = u32::from_str_radix(parts.next()?, 16).ok()?;
    let m = u32::from_str_radix(parts.next()?, 16).ok()?;
    let l = u32::from_str_radix(parts.next()?, 16).ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((h, m, l))
}

/// Extracts the logical slot category from an accessory unit type and `data_path`.
pub fn derive_slot_category(unit_type: &str, data_path: &str) -> String {
    let normalized = data_path.replace('\\', "/");
    if let Some(idx) = normalized.find("/accessory/") {
        let tail = &normalized[idx + "/accessory/".len()..];
        if let Some(slot) = tail.split('/').next() {
            if !slot.is_empty() {
                if let Some(stem) = slot.strip_suffix(".sii") {
                    return stem.to_owned();
                }
                return slot.to_owned();
            }
        }
    }
    if normalized.contains("/paint_job/")
        || normalized.contains("/company_paint_job/")
        || unit_type == "vehicle_paint_job_accessory"
    {
        return "paint_job".to_owned();
    }
    if normalized.contains("/f_wheel/")
        || normalized.contains("/r_wheel/")
        || normalized.contains("/t_wheel/")
        || normalized.contains("/trailer_wheel/")
        || unit_type == "vehicle_wheel_accessory"
    {
        return "wheel".to_owned();
    }
    for segment in ["chassis", "cabin", "body", "engine", "transmission", "interior"] {
        let needle = format!("/{segment}/");
        if normalized.contains(&needle) {
            return segment.to_owned();
        }
    }
    if normalized.ends_with("/data.sii") {
        return "data".to_owned();
    }
    if unit_type == "vehicle_accessory"
        && (normalized.ends_with("/chassis.sii") || normalized.contains("/def/vehicle/trailer/"))
    {
        return "chassis".to_owned();
    }
    unit_type.to_owned()
}

fn parse_brand_model_from_data_path(data_path: &str) -> Option<(String, String)> {
    let normalized = data_path.replace('\\', "/");
    for root in [
        "/def/vehicle/truck/",
        "/def/vehicle/trailer_owned/",
        "/def/vehicle/trailer/",
    ] {
        if let Some(idx) = normalized.find(root) {
            let tail = &normalized[idx + root.len()..];
            let full = tail.split('/').next()?;
            if full.is_empty() {
                return None;
            }
            if let Some((brand, model)) = full.split_once('.') {
                return Some((brand.to_owned(), model.to_owned()));
            }
            return Some((full.to_owned(), full.to_owned()));
        }
    }
    None
}

fn is_interior_slot(slot_category: &str, data_path: &str) -> bool {
    let slot_lower = slot_category.to_ascii_lowercase();
    let path_lower = data_path.to_ascii_lowercase();
    INTERIOR_SLOT_KEYWORDS
        .iter()
        .any(|kw| slot_lower.contains(kw) || path_lower.contains(&format!("/accessory/{kw}/")))
}

fn format_label(format: SiiFormat) -> &'static str {
    match format {
        SiiFormat::Text => "text",
        SiiFormat::EncryptedScsC => "scsc",
        SiiFormat::BinaryBsii => "bsii",
        SiiFormat::Encoded3nK => "3nk",
    }
}
