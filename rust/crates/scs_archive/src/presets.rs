//! Extensible JSON preset schema and loader for save-edit / TruckersMP hybrid combinations.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::ArchiveError;

/// Current preset JSON schema version.
pub const PRESET_SCHEMA_VERSION: u32 = 1;

/// Envelope representing one JSON file containing one or more hybrid presets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetCollection {
    pub schema_version: u32,
    pub presets: Vec<HybridPreset>,
}

/// Optional paint override attached to a hybrid preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetPaint {
    pub data_path: String,
    #[serde(default)]
    pub base_color: Option<[f32; 3]>,
    #[serde(default)]
    pub flip_color: Option<[f32; 3]>,
    #[serde(default)]
    pub flake_color: Option<[f32; 3]>,
}

/// Single cross-brand or standard part entry inside a hybrid preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetPart {
    pub slot: String,
    pub data_path: String,
    #[serde(default)]
    pub source_brand: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// Declarative definition of a reusable save-edit / hybrid truck or trailer build.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HybridPreset {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub category: String,
    pub vehicle_kind: String,
    pub target_brand: String,
    #[serde(default)]
    pub target_cabin: Option<String>,
    #[serde(default)]
    pub truckersmp_compatible: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    pub parts: Vec<PresetPart>,
    #[serde(default)]
    pub paint: Option<PresetPaint>,
}

/// Returns the default user presets directory (`%LOCALAPPDATA%\Ets2SaveEditTool\presets`).
pub fn default_presets_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local_app_data)
                .join("Ets2SaveEditTool")
                .join("presets");
        }
    }
    std::env::temp_dir()
        .join("Ets2SaveEditTool")
        .join("presets")
}

/// Validates schema version and mandatory fields of a preset collection.
pub fn validate_collection(collection: &PresetCollection) -> Result<(), ArchiveError> {
    if collection.schema_version != PRESET_SCHEMA_VERSION {
        return Err(ArchiveError::InvalidPreset(format!(
            "unsupported schema_version {}, expected {PRESET_SCHEMA_VERSION}",
            collection.schema_version
        )));
    }
    for preset in &collection.presets {
        validate_preset(preset)?;
    }
    Ok(())
}

/// Validates a single [`HybridPreset`].
pub fn validate_preset(preset: &HybridPreset) -> Result<(), ArchiveError> {
    if preset.id.trim().is_empty() {
        return Err(ArchiveError::InvalidPreset("preset id must not be empty".to_owned()));
    }
    if preset.name.trim().is_empty() {
        return Err(ArchiveError::InvalidPreset(format!(
            "preset '{}' name must not be empty",
            preset.id
        )));
    }
    if preset.target_brand.trim().is_empty() {
        return Err(ArchiveError::InvalidPreset(format!(
            "preset '{}' target_brand must not be empty",
            preset.id
        )));
    }
    for part in &preset.parts {
        if part.slot.trim().is_empty() || !part.data_path.starts_with('/') {
            return Err(ArchiveError::InvalidPreset(format!(
                "preset '{}' has invalid part slot='{}' data_path='{}' (data_path must start with '/')",
                preset.id, part.slot, part.data_path
            )));
        }
    }
    if let Some(ref paint) = preset.paint
        && !paint.data_path.starts_with('/')
    {
        return Err(ArchiveError::InvalidPreset(format!(
            "preset '{}' paint data_path must start with '/'",
            preset.id
        )));
    }
    Ok(())
}

/// Parses and validates a `PresetCollection` JSON string.
pub fn parse_preset_collection_json(json_text: &str) -> Result<Vec<HybridPreset>, ArchiveError> {
    let collection: PresetCollection = serde_json::from_str(json_text)?;
    validate_collection(&collection)?;
    Ok(collection.presets)
}

/// Loads and validates a preset collection from a JSON file.
pub fn load_presets_from_file(path: impl AsRef<Path>) -> Result<Vec<HybridPreset>, ArchiveError> {
    let path = path.as_ref();
    let raw = fs::read_to_string(path).map_err(|source| ArchiveError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    parse_preset_collection_json(&raw)
}

/// Loads all `*.json` preset files from `dir` (returns empty vec if directory does not exist).
pub fn load_presets_from_dir(dir: impl AsRef<Path>) -> Result<Vec<HybridPreset>, ArchiveError> {
    let dir = dir.as_ref();
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|source| ArchiveError::Io {
            path: dir.to_path_buf(),
            source,
        })?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("json"))
                    .unwrap_or(false)
        })
        .collect();
    paths.sort();

    let mut all = Vec::new();
    for path in paths {
        all.extend(load_presets_from_file(path)?);
    }
    Ok(all)
}

/// Serializes a preset collection to a pretty-printed JSON file.
pub fn save_presets_to_file(
    path: impl AsRef<Path>,
    presets: Vec<HybridPreset>,
) -> Result<(), ArchiveError> {
    let collection = PresetCollection {
        schema_version: PRESET_SCHEMA_VERSION,
        presets,
    };
    validate_collection(&collection)?;
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(&collection)?;
    fs::write(path, json).map_err(|source| ArchiveError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_loads_and_validates_preset_collection() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sample_presets.json");

        let preset = HybridPreset {
            id: "example_hybrid".to_owned(),
            name: "Example Hybrid Build".to_owned(),
            description: "Synthetic schema test preset.".to_owned(),
            category: "hybrid".to_owned(),
            vehicle_kind: "truck".to_owned(),
            target_brand: "example.brand_a".to_owned(),
            target_cabin: Some("cab_a".to_owned()),
            truckersmp_compatible: true,
            tags: vec!["tmp".to_owned(), "example".to_owned()],
            parts: vec![PresetPart {
                slot: "b_grill".to_owned(),
                data_path: "/def/vehicle/truck/example.brand_b/accessory/b_grill/shape1.sii"
                    .to_owned(),
                source_brand: Some("example.brand_b".to_owned()),
                note: Some("Cross-brand sample".to_owned()),
            }],
            paint: Some(PresetPaint {
                data_path: "/def/vehicle/truck/example.brand_a/paint_job/color1.sii".to_owned(),
                base_color: Some([0.1, 0.2, 0.8]),
                flip_color: None,
                flake_color: None,
            }),
        };

        save_presets_to_file(&file, vec![preset.clone()]).unwrap();
        let loaded = load_presets_from_dir(dir.path()).unwrap();
        assert_eq!(loaded, vec![preset]);
    }

    #[test]
    fn rejects_invalid_preset_path_or_schema() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("bad.json");
        fs::write(
            &bad,
            r#"{"schema_version":99,"presets":[]}"#,
        )
        .unwrap();
        assert!(matches!(
            load_presets_from_file(&bad),
            Err(ArchiveError::InvalidPreset(_))
        ));

        let bad_part = HybridPreset {
            id: "bad".to_owned(),
            name: "Bad".to_owned(),
            description: String::new(),
            category: String::new(),
            vehicle_kind: "truck".to_owned(),
            target_brand: "brand".to_owned(),
            target_cabin: None,
            truckersmp_compatible: false,
            tags: vec![],
            parts: vec![PresetPart {
                slot: "b_grill".to_owned(),
                data_path: "relative/path.sii".to_owned(),
                source_brand: None,
                note: None,
            }],
            paint: None,
        };
        assert!(matches!(
            validate_preset(&bad_part),
            Err(ArchiveError::InvalidPreset(_))
        ));
    }
}
