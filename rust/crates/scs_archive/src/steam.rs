//! Steam/ETS2 installation discovery, VDF parsing, and archive signature tracking.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::error::ArchiveError;

/// Steam App ID for Euro Truck Simulator 2.
pub const ETS2_APP_ID: &str = "227300";

/// Expected Steam `common` folder name for Euro Truck Simulator 2.
pub const ETS2_DEFAULT_INSTALL_DIR_NAME: &str = "Euro Truck Simulator 2";

/// Classification of an archive file discovered inside an ETS2 installation or mod folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArchiveRole {
    Base,
    BaseShare,
    BaseVehicle,
    Def,
    Locale,
    Dlc,
    Mod,
    Other,
}

/// Lightweight fingerprint for an archive file used to skip re-indexing unchanged installs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveDescriptor {
    pub name: String,
    pub path: PathBuf,
    pub role: ArchiveRole,
    pub size: u64,
    pub mtime_unix_secs: u64,
    pub is_dlc: bool,
    pub is_mod: bool,
}

/// Result of locating or validating an ETS2 installation directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ets2Installation {
    pub install_dir: PathBuf,
    pub mods_dir: Option<PathBuf>,
    pub detected_via: String,
    pub is_valid: bool,
    pub archives: Vec<ArchiveDescriptor>,
    pub dlc_count: usize,
    pub mod_count: usize,
}

impl Ets2Installation {
    /// Returns only the archives mounted for definition/catalog indexing in SCS override order.
    ///
    /// Order: `base.scs` < `base_share.scs` < `base_vehicle.scs` < `def.scs` < `dlc_*.scs` (sorted) < mods (sorted).
    pub fn index_archives(&self) -> Vec<&ArchiveDescriptor> {
        let mut selected: Vec<&ArchiveDescriptor> = self
            .archives
            .iter()
            .filter(|a| {
                matches!(
                    a.role,
                    ArchiveRole::Base
                        | ArchiveRole::BaseShare
                        | ArchiveRole::BaseVehicle
                        | ArchiveRole::Def
                        | ArchiveRole::Dlc
                        | ArchiveRole::Mod
                )
            })
            .collect();

        selected.sort_by(|a, b| {
            let prio = |role: ArchiveRole| match role {
                ArchiveRole::Base => 0u8,
                ArchiveRole::BaseShare => 1,
                ArchiveRole::BaseVehicle => 2,
                ArchiveRole::Def => 3,
                ArchiveRole::Dlc => 4,
                ArchiveRole::Mod => 5,
                _ => 6,
            };
            prio(a.role)
                .cmp(&prio(b.role))
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        selected
    }

    /// Computes a deterministic signature list covering indexed archives (name, size, mtime).
    pub fn signature_json(&self) -> Result<String, ArchiveError> {
        let sigs: Vec<(&str, u64, u64, bool)> = self
            .index_archives()
            .into_iter()
            .map(|a| (a.name.as_str(), a.size, a.mtime_unix_secs, a.is_mod))
            .collect();
        Ok(serde_json::to_string(&sigs)?)
    }
}

/// Automatically locates the local ETS2 installation via Steam Windows Registry and `libraryfolders.vdf`.
pub fn detect_ets2_installation() -> Result<Ets2Installation, ArchiveError> {
    let mut steam_roots = find_steam_roots_from_registry();
    for fallback in default_steam_roots() {
        if !steam_roots.iter().any(|p| paths_equal_icase(p, &fallback)) {
            steam_roots.push(fallback);
        }
    }

    for steam_root in &steam_roots {
        let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
        let mut library_paths = vec![steam_root.clone()];
        if let Ok(contents) = fs::read_to_string(&vdf_path) {
            for lib in parse_library_folders_vdf(&contents) {
                if !library_paths.iter().any(|p| paths_equal_icase(p, &lib)) {
                    library_paths.push(lib);
                }
            }
        }

        for lib in library_paths {
            if let Some(install_dir) = resolve_ets2_in_library(&lib)
                && let Ok(install) = validate_ets2_directory(&install_dir, None, "steam_library")
                && install.is_valid
            {
                return Ok(install);
            }
        }
    }

    Err(ArchiveError::InstallNotFound(
        "could not locate Euro Truck Simulator 2 via Steam registry or default paths".to_owned(),
    ))
}

/// Validates a user-provided ETS2 installation folder and optional mods folder.
pub fn validate_ets2_directory(
    install_dir: &Path,
    mods_dir: Option<&Path>,
    detected_via: &str,
) -> Result<Ets2Installation, ArchiveError> {
    if !install_dir.is_dir() {
        return Err(ArchiveError::InstallNotFound(format!(
            "directory does not exist: {}",
            install_dir.display()
        )));
    }

    let mut archives = Vec::new();
    let entries = fs::read_dir(install_dir).map_err(|source| ArchiveError::Io {
        path: install_dir.to_path_buf(),
        source,
    })?;

    let mut has_def = false;
    let mut has_base = false;
    let mut dlc_count = 0usize;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name_os) = path.file_name() else {
            continue;
        };
        let name = name_os.to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".scs") {
            continue;
        }

        let role = classify_archive(&lower);
        if role == ArchiveRole::Def {
            has_def = true;
        } else if role == ArchiveRole::Base {
            has_base = true;
        } else if role == ArchiveRole::Dlc {
            dlc_count += 1;
        }

        if let Some(desc) = describe_file(&path, name, role) {
            archives.push(desc);
        }
    }

    let mut mod_count = 0usize;
    let resolved_mods = mods_dir
        .map(Path::to_path_buf)
        .filter(|p| p.is_dir());

    if let Some(ref mods_path) = resolved_mods {
        let mod_entries = fs::read_dir(mods_path).map_err(|source| ArchiveError::Io {
            path: mods_path.clone(),
            source,
        })?;
        for entry in mod_entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name_os) = path.file_name() else {
                continue;
            };
            let name = name_os.to_string_lossy().into_owned();
            let lower = name.to_ascii_lowercase();
            if !(lower.ends_with(".scs") || lower.ends_with(".zip")) {
                continue;
            }
            if let Some(desc) = describe_file(&path, name, ArchiveRole::Mod) {
                mod_count += 1;
                archives.push(desc);
            }
        }
    }

    archives.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));

    Ok(Ets2Installation {
        install_dir: install_dir.to_path_buf(),
        mods_dir: resolved_mods,
        detected_via: detected_via.to_owned(),
        is_valid: has_def && has_base,
        archives,
        dlc_count,
        mod_count,
    })
}

/// Returns the default local cache path (`%LOCALAPPDATA%\Ets2SaveEditTool\cache\catalog.sqlite`).
pub fn default_cache_db_path() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local_app_data)
                .join("Ets2SaveEditTool")
                .join("cache")
                .join("catalog.sqlite");
        }
    }
    std::env::temp_dir()
        .join("Ets2SaveEditTool")
        .join("cache")
        .join("catalog.sqlite")
}

/// Parses Steam `libraryfolders.vdf` (both modern `"path"` blocks and legacy numbered entries).
pub fn parse_library_folders_vdf(content: &str) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();
    for line in content.lines() {
        let tokens = parse_vdf_line_tokens(line);
        if tokens.len() < 2 {
            continue;
        }
        let key = tokens[0].to_ascii_lowercase();
        let val = &tokens[1];
        if key == "path" {
            let unescaped = val.replace("\\\\", "\\");
            let candidate = PathBuf::from(unescaped);
            if !paths.iter().any(|p| paths_equal_icase(p, &candidate)) {
                paths.push(candidate);
            }
        } else if key.chars().all(|c| c.is_ascii_digit()) && (val.contains('\\') || val.contains('/'))
        {
            let unescaped = val.replace("\\\\", "\\");
            let candidate = PathBuf::from(unescaped);
            if !paths.iter().any(|p| paths_equal_icase(p, &candidate)) {
                paths.push(candidate);
            }
        }
    }
    paths
}

/// Extracts the `installdir` field from a Steam `appmanifest_<appid>.acf` file.
pub fn parse_appmanifest_installdir(content: &str) -> Option<String> {
    for line in content.lines() {
        let tokens = parse_vdf_line_tokens(line);
        if tokens.len() >= 2 && tokens[0].eq_ignore_ascii_case("installdir") {
            return Some(tokens[1].clone());
        }
    }
    None
}

fn resolve_ets2_in_library(library_root: &Path) -> Option<PathBuf> {
    let steamapps = library_root.join("steamapps");
    let manifest = steamapps.join(format!("appmanifest_{ETS2_APP_ID}.acf"));
    if let Ok(content) = fs::read_to_string(&manifest)
        && let Some(install_dir_name) = parse_appmanifest_installdir(&content)
    {
        let candidate = steamapps.join("common").join(install_dir_name);
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    let fallback = steamapps.join("common").join(ETS2_DEFAULT_INSTALL_DIR_NAME);
    fallback.is_dir().then_some(fallback)
}

fn parse_vdf_line_tokens(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            let mut token = String::new();
            while let Some(tc) = chars.next() {
                if tc == '\\' {
                    if let Some(escaped) = chars.next() {
                        match escaped {
                            '\\' => token.push('\\'),
                            '"' => token.push('"'),
                            'n' => token.push('\n'),
                            't' => token.push('\t'),
                            other => {
                                token.push('\\');
                                token.push(other);
                            }
                        }
                    }
                } else if tc == '"' {
                    break;
                } else {
                    token.push(tc);
                }
            }
            tokens.push(token);
        } else if c == '/' && chars.peek() == Some(&'/') {
            break;
        }
    }
    tokens
}

fn classify_archive(lower_name: &str) -> ArchiveRole {
    match lower_name {
        "base.scs" => ArchiveRole::Base,
        "base_share.scs" => ArchiveRole::BaseShare,
        "base_vehicle.scs" => ArchiveRole::BaseVehicle,
        "def.scs" => ArchiveRole::Def,
        "locale.scs" => ArchiveRole::Locale,
        n if n.starts_with("dlc_") && n.ends_with(".scs") => ArchiveRole::Dlc,
        _ => ArchiveRole::Other,
    }
}

fn describe_file(path: &Path, name: String, role: ArchiveRole) -> Option<ArchiveDescriptor> {
    let meta = fs::metadata(path).ok()?;
    let mtime_unix_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some(ArchiveDescriptor {
        name,
        path: path.to_path_buf(),
        role,
        size: meta.len(),
        mtime_unix_secs,
        is_dlc: role == ArchiveRole::Dlc,
        is_mod: role == ArchiveRole::Mod,
    })
}

fn paths_equal_icase(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .eq_ignore_ascii_case(
            b.to_string_lossy()
                .replace('/', "\\")
                .trim_end_matches('\\'),
        )
}

fn default_steam_roots() -> Vec<PathBuf> {
    vec![
        PathBuf::from(r"C:\Program Files (x86)\Steam"),
        PathBuf::from(r"C:\Program Files\Steam"),
    ]
}

#[cfg(windows)]
fn find_steam_roots_from_registry() -> Vec<PathBuf> {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
    };
    use windows::core::PCWSTR;

    fn read_reg_string(root: HKEY, subkey: &str, value_name: &str) -> Option<String> {
        let subkey_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
        let value_w: Vec<u16> = value_name
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut size_bytes: u32 = 0;
        let query_status = unsafe {
            RegGetValueW(
                root,
                PCWSTR(subkey_w.as_ptr()),
                PCWSTR(value_w.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut size_bytes),
            )
        };
        if query_status.is_err() || size_bytes < 2 {
            return None;
        }
        let mut buf: Vec<u16> = vec![0u16; (size_bytes as usize).div_ceil(2)];
        let read_status = unsafe {
            RegGetValueW(
                root,
                PCWSTR(subkey_w.as_ptr()),
                PCWSTR(value_w.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size_bytes),
            )
        };
        if read_status.is_err() {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }

    let queries = [
        (HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Valve\Steam",
            "InstallPath",
        ),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"),
    ];

    let mut roots: Vec<PathBuf> = Vec::new();
    for (root, subkey, val) in queries {
        if let Some(raw) = read_reg_string(root, subkey, val) {
            let p = PathBuf::from(raw.replace('/', "\\"));
            if !roots.iter().any(|existing| paths_equal_icase(existing, &p)) {
                roots.push(p);
            }
        }
    }
    roots
}

#[cfg(not(windows))]
fn find_steam_roots_from_registry() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modern_and_legacy_vdf() {
        let modern = r#"
"libraryfolders"
{
    "0"
    {
        "path"		"C:\\Program Files (x86)\\Steam"
        "apps"
        {
            "227300"		"42427644369"
        }
    }
    "1"
    {
        "path"		"D:\\Games\\SteamLibrary"
    }
}
"#;
        let libs = parse_library_folders_vdf(modern);
        assert_eq!(libs.len(), 2);
        assert_eq!(libs[0], PathBuf::from(r"C:\Program Files (x86)\Steam"));
        assert_eq!(libs[1], PathBuf::from(r"D:\Games\SteamLibrary"));

        let legacy = r#"
"LibraryFolders"
{
    "1"		"E:\\Steam"
}
"#;
        let legacy_libs = parse_library_folders_vdf(legacy);
        assert_eq!(legacy_libs, vec![PathBuf::from(r"E:\Steam")]);
    }

    #[test]
    fn parses_appmanifest_installdir() {
        let acf = r#"
"AppState"
{
    "appid"		"227300"
    "installdir"		"Euro Truck Simulator 2"
}
"#;
        assert_eq!(
            parse_appmanifest_installdir(acf).as_deref(),
            Some("Euro Truck Simulator 2")
        );
    }

    #[test]
    fn validates_manual_directory_and_orders_archives() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mods = tempfile::tempdir().expect("mods");
        fs::write(dir.path().join("base.scs"), b"b").unwrap();
        fs::write(dir.path().join("def.scs"), b"d").unwrap();
        fs::write(dir.path().join("base_vehicle.scs"), b"v").unwrap();
        fs::write(dir.path().join("dlc_krone.scs"), b"k").unwrap();
        fs::write(dir.path().join("dlc_actros_tuning.scs"), b"a").unwrap();
        fs::write(mods.path().join("my_mod.zip"), b"z").unwrap();

        let install = validate_ets2_directory(dir.path(), Some(mods.path()), "manual").unwrap();
        assert!(install.is_valid);
        assert_eq!(install.dlc_count, 2);
        assert_eq!(install.mod_count, 1);

        let names: Vec<&str> = install
            .index_archives()
            .into_iter()
            .map(|a| a.name.as_str())
            .collect();
        assert_eq!(
            names,
            vec![
                "base.scs",
                "base_vehicle.scs",
                "def.scs",
                "dlc_actros_tuning.scs",
                "dlc_krone.scs",
                "my_mod.zip",
            ]
        );
    }
}
