//! ETS2 profile & save slot scanner with hex UTF-8 name decoding and Steam Cloud detection.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::decrypt::decode_sii_to_text;
use crate::{SiiError, SiiFormat, detect_format};

/// Steam Cloud status and migration guidance for a discovered ETS2 profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SteamCloudStatus {
    pub is_cloud_profile: bool,
    pub detection_source: String,
    pub warning_message: Option<String>,
    pub local_switch_hint: Option<String>,
}

/// Discovered ETS2 profile (`profiles/` or `steam_profiles/`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileInfo {
    pub id: String,
    pub display_name: String,
    pub profile_path: PathBuf,
    pub is_steam_profile: bool,
    pub save_count: usize,
    pub steam_cloud: SteamCloudStatus,
}

/// Metadata for a single save slot inside `<profile>/save/<slot_id>/`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveSlotInfo {
    pub slot_id: String,
    pub display_name: String,
    pub slot_kind: String,
    pub save_dir: PathBuf,
    pub game_sii_path: PathBuf,
    pub game_sii_size_bytes: u64,
    pub game_sii_format: String,
    pub saved_at_unix_secs: Option<u64>,
    pub game_time_minutes: Option<u64>,
    pub money_account: Option<i64>,
    pub player_xp: Option<i64>,
    pub info_sii_present: bool,
}

/// Resolves the default Windows ETS2 Documents directory (`%USERPROFILE%\Documents\Euro Truck Simulator 2`).
pub fn default_ets2_documents_dir() -> Option<PathBuf> {
    let profile = std::env::var_os("USERPROFILE")?;
    Some(PathBuf::from(profile).join("Documents").join("Euro Truck Simulator 2"))
}

/// Decodes a hex-encoded ETS2 profile directory name as UTF-8.
///
/// Example: `2F4149524C494E45532F2F` -> `"/AIRLINES//"`.
/// Falls back to returning `hex_name` verbatim if it is not valid even-length hex UTF-8.
pub fn decode_hex_profile_name(hex_name: &str) -> String {
    let bytes_in = hex_name.as_bytes();
    if bytes_in.is_empty() || !bytes_in.len().is_multiple_of(2) {
        return hex_name.to_owned();
    }
    let mut decoded = Vec::with_capacity(bytes_in.len() / 2);
    for chunk in bytes_in.chunks_exact(2) {
        let Ok(s) = std::str::from_utf8(chunk) else {
            return hex_name.to_owned();
        };
        let Ok(val) = u8::from_str_radix(s, 16) else {
            return hex_name.to_owned();
        };
        decoded.push(val);
    }
    String::from_utf8(decoded).unwrap_or_else(|_| hex_name.to_owned())
}

/// Scans both `profiles/` and `steam_profiles/` inside `docs_dir` (skipping `*.bak` folders).
pub fn list_profiles(docs_dir: impl AsRef<Path>) -> Result<Vec<ProfileInfo>, SiiError> {
    let root = docs_dir.as_ref();
    if !root.exists() {
        return Err(SiiError::InvalidData(format!(
            "ETS2 documents directory does not exist: {}",
            root.display()
        )));
    }

    let global_cfg_cloud = check_config_steam_cloud(&root.join("config.cfg"));
    let mut profiles = Vec::new();

    for (subdir, is_steam) in [("profiles", false), ("steam_profiles", true)] {
        let container = root.join(subdir);
        if !container.is_dir() {
            continue;
        }
        let entries = fs::read_dir(&container).map_err(|e| {
            SiiError::InvalidData(format!(
                "failed to read profile folder {}: {e}",
                container.display()
            ))
        })?;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(id) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
                continue;
            };
            let display_name = decode_hex_profile_name(&id);
            let save_count = count_save_slots(&path);
            let steam_cloud = detect_steam_cloud_status(&path, is_steam, global_cfg_cloud);
            profiles.push(ProfileInfo {
                id,
                display_name,
                profile_path: path,
                is_steam_profile: is_steam,
                save_count,
                steam_cloud,
            });
        }
    }

    profiles.sort_by(|a, b| {
        a.is_steam_profile
            .cmp(&b.is_steam_profile)
            .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
    });

    Ok(profiles)
}

/// Lists all save slots under `<profile_path>/save/`, decoding `info.sii` metadata and
/// sniffing `game.sii` header bytes without loading full save bodies into RAM.
pub fn list_save_slots(profile_path: impl AsRef<Path>) -> Result<Vec<SaveSlotInfo>, SiiError> {
    let save_root = profile_path.as_ref().join("save");
    if !save_root.is_dir() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(&save_root).map_err(|e| {
        SiiError::InvalidData(format!(
            "failed to read save directory {}: {e}",
            save_root.display()
        ))
    })?;

    let mut slots = Vec::new();
    for entry in entries.flatten() {
        let save_dir = entry.path();
        if !save_dir.is_dir() {
            continue;
        }
        let game_sii_path = save_dir.join("game.sii");
        if !game_sii_path.is_file() {
            continue;
        }
        let Some(slot_id) = save_dir
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned)
        else {
            continue;
        };

        let meta = fs::metadata(&game_sii_path).ok();
        let game_sii_size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let fallback_mtime = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        let game_sii_format = sniff_file_format(&game_sii_path);

        let info_path = save_dir.join("info.sii");
        let info_sii_present = info_path.is_file();
        let parsed_info = if info_sii_present {
            parse_info_sii(&info_path)
        } else {
            InfoMetadata::default()
        };

        let display_name = parsed_info
            .name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| slot_id.clone());
        let slot_kind = classify_slot_kind(&slot_id);

        slots.push(SaveSlotInfo {
            slot_id,
            display_name,
            slot_kind,
            save_dir,
            game_sii_path,
            game_sii_size_bytes,
            game_sii_format,
            saved_at_unix_secs: parsed_info.file_time.or(fallback_mtime),
            game_time_minutes: parsed_info.game_time_minutes,
            money_account: parsed_info.money_account,
            player_xp: parsed_info.player_xp,
            info_sii_present,
        });
    }

    slots.sort_by(|a, b| {
        b.saved_at_unix_secs
            .unwrap_or(0)
            .cmp(&a.saved_at_unix_secs.unwrap_or(0))
            .then_with(|| a.slot_id.cmp(&b.slot_id))
    });

    Ok(slots)
}

/// Detects Steam Cloud usage from directory placement, `config.cfg`, and `profile.sii`.
pub fn detect_steam_cloud_status(
    profile_path: &Path,
    is_steam_dir: bool,
    global_cfg_cloud: bool,
) -> SteamCloudStatus {
    let hint = "ETS2 profil düzenleme ekranında 'Use Steam Cloud' seçeneğini kapatıp profili yerel 'profiles/' klasörüne taşıyın.";
    if is_steam_dir {
        return SteamCloudStatus {
            is_cloud_profile: true,
            detection_source: "steam_profiles_dir".to_owned(),
            warning_message: Some(
                "Bu profil Steam Cloud ('steam_profiles') üzerinde tutuluyor. Cloud senkronizasyonu yapılan save düzenlemelerini ezebilir."
                    .to_owned(),
            ),
            local_switch_hint: Some(hint.to_owned()),
        };
    }

    if check_config_steam_cloud(&profile_path.join("config.cfg")) {
        return SteamCloudStatus {
            is_cloud_profile: true,
            detection_source: "profile_config_cfg".to_owned(),
            warning_message: Some(
                "Profil config.cfg içinde Steam Cloud bayrağı etkin görünüyor. Düzenleme öncesi Cloud'u devre dışı bırakın."
                    .to_owned(),
            ),
            local_switch_hint: Some(hint.to_owned()),
        };
    }

    if check_profile_sii_steam_cloud(&profile_path.join("profile.sii")) {
        return SteamCloudStatus {
            is_cloud_profile: true,
            detection_source: "profile_sii".to_owned(),
            warning_message: Some(
                "profile.sii içinde Steam Cloud ilişkisi tespit edildi. Düzenleme öncesi yerel profile geçtiğinizden emin olun."
                    .to_owned(),
            ),
            local_switch_hint: Some(hint.to_owned()),
        };
    }

    if global_cfg_cloud {
        return SteamCloudStatus {
            is_cloud_profile: false,
            detection_source: "local_profile_global_cloud_hint".to_owned(),
            warning_message: Some(
                "Genel config.cfg içinde Steam Cloud ayarı etkin olabilir; bu profil yerel 'profiles/' klasöründedir."
                    .to_owned(),
            ),
            local_switch_hint: None,
        };
    }

    SteamCloudStatus {
        is_cloud_profile: false,
        detection_source: "local_profile".to_owned(),
        warning_message: None,
        local_switch_hint: None,
    }
}

fn count_save_slots(profile_path: &Path) -> usize {
    let save_root = profile_path.join("save");
    let Ok(entries) = fs::read_dir(save_root) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| e.path().is_dir() && e.path().join("game.sii").is_file())
        .count()
}

fn sniff_file_format(path: &Path) -> String {
    let Ok(mut file) = File::open(path) else {
        return "unknown".to_owned();
    };
    let mut header = [0u8; 16];
    let Ok(n) = file.read(&mut header) else {
        return "unknown".to_owned();
    };
    match detect_format(&header[..n]) {
        Some(SiiFormat::Text) => "text".to_owned(),
        Some(SiiFormat::EncryptedScsC) => "scsc".to_owned(),
        Some(SiiFormat::BinaryBsii) => "bsii".to_owned(),
        Some(SiiFormat::Encoded3nK) => "3nk".to_owned(),
        None => "unknown".to_owned(),
    }
}

#[derive(Default)]
struct InfoMetadata {
    name: Option<String>,
    file_time: Option<u64>,
    game_time_minutes: Option<u64>,
    money_account: Option<i64>,
    player_xp: Option<i64>,
}

fn parse_info_sii(path: &Path) -> InfoMetadata {
    let Ok(bytes) = fs::read(path) else {
        return InfoMetadata::default();
    };
    let Ok(text) = decode_sii_to_text(&bytes) else {
        return InfoMetadata::default();
    };

    let mut info = InfoMetadata::default();
    for line in text.lines() {
        let trimmed = line.trim();
        let Some((k, v)) = trimmed.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "name" => info.name = Some(val.trim_matches('"').to_owned()),
            "file_time" => info.file_time = val.parse::<u64>().ok(),
            "time" => info.game_time_minutes = val.parse::<u64>().ok(),
            "info_money_account" => info.money_account = val.parse::<i64>().ok(),
            "info_players_experience" => info.player_xp = val.parse::<i64>().ok(),
            _ => {}
        }
    }
    info
}

fn check_config_steam_cloud(path: &Path) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    for line in text.lines() {
        let lower = line.trim().to_ascii_lowercase();
        if (lower.contains("g_steam_cloud") || lower.contains("g_cloud_save"))
            && (lower.contains("\"1\"") || lower.ends_with(" 1"))
        {
            return true;
        }
    }
    false
}

fn check_profile_sii_steam_cloud(path: &Path) -> bool {
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    let Ok(text) = decode_sii_to_text(&bytes) else {
        return false;
    };
    for line in text.lines() {
        let lower = line.trim().to_ascii_lowercase();
        if let Some((k, v)) = lower.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            if (key == "steam_cloud" || key == "use_steam_cloud" || key == "cloud_enabled")
                && (val == "true" || val == "1")
            {
                return true;
            }
        }
    }
    false
}

fn classify_slot_kind(slot_id: &str) -> String {
    let lower = slot_id.to_ascii_lowercase();
    if lower == "quicksave" {
        "quicksave".to_owned()
    } else if lower.starts_with("autosave") {
        "autosave".to_owned()
    } else {
        "manual".to_owned()
    }
}
