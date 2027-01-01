//! Automatic timestamped save-slot backups and one-click restore with safety snapshots.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::SiiError;
use crate::ast::{IntegrityReport, SiiDocument};
use crate::decrypt::decode_sii_to_text;

const META_FILE_NAME: &str = "backup_meta.json";

/// Metadata stored alongside every slot backup folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupEntry {
    pub backup_id: String,
    pub profile_id: String,
    pub save_id: String,
    pub backup_dir: PathBuf,
    pub created_at_unix_secs: u64,
    pub created_at_ms: u32,
    pub reason: String,
    pub files: Vec<String>,
    pub total_bytes: u64,
    pub game_sii_size_bytes: u64,
}

/// Outcome of restoring a backup over a save slot directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreResult {
    pub restored_backup_id: String,
    pub safety_backup: BackupEntry,
    pub files_restored: Vec<String>,
}

/// Outcome of backing up a save slot and atomically saving an edited document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveCommitResult {
    pub backup: BackupEntry,
    pub integrity: IntegrityReport,
    pub target_game_sii: PathBuf,
}

/// Default Windows backup root: `%LOCALAPPDATA%\Ets2SaveEditTool\backups`.
pub fn default_backup_root() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        PathBuf::from(local).join("Ets2SaveEditTool").join("backups")
    } else {
        std::env::temp_dir().join("Ets2SaveEditTool").join("backups")
    }
}

/// Copies every non-temporary file inside `save_dir` into
/// `<backup_root>/<profile_id>/<save_id>/<timestamp>/` and writes `backup_meta.json`.
pub fn create_backup(
    save_dir: impl AsRef<Path>,
    backup_root: impl AsRef<Path>,
    profile_id: &str,
    save_id: &str,
    reason: &str,
) -> Result<BackupEntry, SiiError> {
    let src = save_dir.as_ref();
    if !src.is_dir() {
        return Err(SiiError::InvalidData(format!(
            "save slot directory does not exist: {}",
            src.display()
        )));
    }

    let safe_profile = sanitize_path_segment(profile_id);
    let safe_save = sanitize_path_segment(save_id);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| SiiError::InvalidData(format!("system clock error: {e}")))?;
    let secs = now.as_secs();
    let millis = now.subsec_millis();
    let base_id = format_utc_timestamp(secs, millis);

    let slot_backup_root = backup_root.as_ref().join(&safe_profile).join(&safe_save);
    fs::create_dir_all(&slot_backup_root).map_err(|e| {
        SiiError::InvalidData(format!("failed to create backup directory: {e}"))
    })?;

    let mut backup_id = base_id.clone();
    let mut backup_dir = slot_backup_root.join(&backup_id);
    let mut suffix = 1u32;
    while backup_dir.exists() {
        backup_id = format!("{base_id}_{suffix}");
        backup_dir = slot_backup_root.join(&backup_id);
        suffix += 1;
    }

    fs::create_dir_all(&backup_dir).map_err(|e| {
        SiiError::InvalidData(format!("failed to create timestamped backup dir: {e}"))
    })?;

    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    let mut game_sii_size_bytes = 0u64;

    let entries = fs::read_dir(src)
        .map_err(|e| SiiError::InvalidData(format!("failed to list save slot files: {e}")))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        if name.contains(".tmp.") || name == META_FILE_NAME {
            continue;
        }
        let dest = backup_dir.join(&name);
        let copied = fs::copy(&path, &dest).map_err(|e| {
            SiiError::InvalidData(format!("failed to copy {name} to backup: {e}"))
        })?;
        total_bytes += copied;
        if name.eq_ignore_ascii_case("game.sii") {
            game_sii_size_bytes = copied;
        }
        files.push(name);
    }

    files.sort();
    let meta = BackupEntry {
        backup_id,
        profile_id: safe_profile,
        save_id: safe_save,
        backup_dir: backup_dir.clone(),
        created_at_unix_secs: secs,
        created_at_ms: millis,
        reason: reason.to_owned(),
        files,
        total_bytes,
        game_sii_size_bytes,
    };

    let meta_json = serde_json::to_string_pretty(&meta)
        .map_err(|e| SiiError::InvalidData(format!("failed to serialize backup meta: {e}")))?;
    fs::write(backup_dir.join(META_FILE_NAME), meta_json)
        .map_err(|e| SiiError::InvalidData(format!("failed to write backup metadata: {e}")))?;

    Ok(meta)
}

/// Lists all backups for a given `(profile_id, save_id)` sorted newest-first.
pub fn list_backups(
    backup_root: impl AsRef<Path>,
    profile_id: &str,
    save_id: &str,
) -> Result<Vec<BackupEntry>, SiiError> {
    let dir = backup_root
        .as_ref()
        .join(sanitize_path_segment(profile_id))
        .join(sanitize_path_segment(save_id));
    if !dir.is_dir() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(&dir)
        .map_err(|e| SiiError::InvalidData(format!("failed to list backups: {e}")))?;
    let mut results = Vec::new();
    for entry in entries.flatten() {
        let bdir = entry.path();
        if !bdir.is_dir() {
            continue;
        }
        let meta_path = bdir.join(META_FILE_NAME);
        if meta_path.is_file() {
            if let Ok(raw) = fs::read_to_string(&meta_path) {
                if let Ok(mut meta) = serde_json::from_str::<BackupEntry>(&raw) {
                    meta.backup_dir = bdir;
                    results.push(meta);
                    continue;
                }
            }
        }
        // Fallback if metadata JSON was manually removed.
        let Some(id) = bdir.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        let mut files = Vec::new();
        let mut total_bytes = 0u64;
        let mut game_sii_size = 0u64;
        if let Ok(sub) = fs::read_dir(&bdir) {
            for f in sub.flatten() {
                if f.path().is_file() {
                    if let Some(name) = f.file_name().to_str().map(str::to_owned) {
                        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
                        total_bytes += len;
                        if name.eq_ignore_ascii_case("game.sii") {
                            game_sii_size = len;
                        }
                        files.push(name);
                    }
                }
            }
        }
        files.sort();
        let mtime = fs::metadata(&bdir)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        results.push(BackupEntry {
            backup_id: id,
            profile_id: sanitize_path_segment(profile_id),
            save_id: sanitize_path_segment(save_id),
            backup_dir: bdir,
            created_at_unix_secs: mtime,
            created_at_ms: 0,
            reason: "unknown".to_owned(),
            files,
            total_bytes,
            game_sii_size_bytes: game_sii_size,
        });
    }

    results.sort_by(|a, b| {
        b.created_at_unix_secs
            .cmp(&a.created_at_unix_secs)
            .then_with(|| b.created_at_ms.cmp(&a.created_at_ms))
            .then_with(|| b.backup_id.cmp(&a.backup_id))
    });

    Ok(results)
}

/// Restores a backup directory over `target_save_dir`, taking a pre-restore safety backup first
/// and validating the backup's `game.sii` before overwriting.
pub fn restore_backup(
    backup_dir: impl AsRef<Path>,
    target_save_dir: impl AsRef<Path>,
    backup_root: impl AsRef<Path>,
    profile_id: &str,
    save_id: &str,
) -> Result<RestoreResult, SiiError> {
    let bdir = backup_dir.as_ref();
    let target = target_save_dir.as_ref();

    if !bdir.is_dir() {
        return Err(SiiError::InvalidData(format!(
            "backup directory does not exist: {}",
            bdir.display()
        )));
    }
    let backup_game_sii = bdir.join("game.sii");
    if !backup_game_sii.is_file() {
        return Err(SiiError::InvalidData(
            "selected backup is missing game.sii".to_owned(),
        ));
    }

    // Validate that the backed-up game.sii decodes cleanly before touching target.
    let bytes = fs::read(&backup_game_sii).map_err(|e| {
        SiiError::InvalidData(format!("failed to read backup game.sii: {e}"))
    })?;
    let _ = decode_sii_to_text(&bytes)?;

    let safety_backup = create_backup(
        target,
        backup_root,
        profile_id,
        save_id,
        "pre_restore_safety",
    )?;

    let mut files_restored = Vec::new();
    let entries = fs::read_dir(bdir)
        .map_err(|e| SiiError::InvalidData(format!("failed to list backup files: {e}")))?;

    for entry in entries.flatten() {
        let src_path = entry.path();
        if !src_path.is_file() {
            continue;
        }
        let Some(name) = src_path
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned)
        else {
            continue;
        };
        if name == META_FILE_NAME {
            continue;
        }
        let tmp_dest = target.join(format!(".{name}.tmp.restore.{}", std::process::id()));
        let final_dest = target.join(&name);
        if let Err(e) = fs::copy(&src_path, &tmp_dest) {
            let _ = fs::remove_file(&tmp_dest);
            return Err(SiiError::InvalidData(format!(
                "failed to stage restored file {name}: {e}"
            )));
        }
        if let Err(e) = fs::rename(&tmp_dest, &final_dest) {
            let _ = fs::remove_file(&tmp_dest);
            return Err(SiiError::InvalidData(format!(
                "failed to replace {name} during restore: {e}"
            )));
        }
        files_restored.push(name);
    }

    files_restored.sort();
    let restored_backup_id = bdir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_owned();

    Ok(RestoreResult {
        restored_backup_id,
        safety_backup,
        files_restored,
    })
}

/// Backs up the entire save slot directory first, then saves `doc` atomically to `game.sii`.
pub fn backup_and_save(
    doc: &SiiDocument,
    save_dir: impl AsRef<Path>,
    backup_root: impl AsRef<Path>,
    profile_id: &str,
    save_id: &str,
    reason: &str,
) -> Result<SaveCommitResult, SiiError> {
    let dir = save_dir.as_ref();
    let backup = create_backup(dir, backup_root, profile_id, save_id, reason)?;
    let target_game_sii = dir.join("game.sii");
    let integrity = doc.save_atomic(&target_game_sii)?;
    Ok(SaveCommitResult {
        backup,
        integrity,
        target_game_sii,
    })
}

fn sanitize_path_segment(segment: &str) -> String {
    let sanitized: String = segment
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if sanitized.is_empty() || sanitized == "." || sanitized == ".." {
        "default".to_owned()
    } else {
        sanitized
    }
}

/// Formats UTC seconds + millis into `YYYYMMDD_HHMMSS_mmm` using Howard Hinnant's civil calendar conversion.
fn format_utc_timestamp(unix_secs: u64, millis: u32) -> String {
    let days = (unix_secs / 86_400) as i64;
    let secs_of_day = unix_secs % 86_400;
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }

    format!("{year:04}{month:02}{day:02}_{hour:02}{minute:02}{second:02}_{millis:03}")
}
