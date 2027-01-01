//! `flutter_rust_bridge` v2 APIs for ETS2 profile/save scanning, Steam Cloud detection,
//! lossless SII editing, community snippet import/export, Undo/Redo, and backups.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use anyhow::{Context, Result, anyhow};
use sii_codec::{
    AccessorySummary, AddAccessoryRequest, BackupEntry, IntegrityReport, ProfileInfo, RestoreResult,
    SaveCommitResult, SaveGarageData, SaveSlotInfo, SiiDocument, SlotHookupPair,
    SnippetImportResult, SteamCloudStatus, UpdateAccessoryRequest, UpdatePaintJobRequest,
    VehicleSnapshot, VehicleSummary, backup_and_save, create_backup, default_backup_root,
    default_ets2_documents_dir, list_backups, list_profiles, list_save_slots, restore_backup,
};

static SESSION_COUNTER: AtomicU64 = AtomicU64::new(1);

struct EditHistoryEntry {
    label: String,
    before: VehicleSnapshot,
    after: VehicleSnapshot,
}

struct SaveSession {
    doc: SiiDocument,
    game_sii_path: PathBuf,
    dirty: bool,
    undo_stack: Vec<EditHistoryEntry>,
    redo_stack: Vec<EditHistoryEntry>,
}

fn sessions() -> &'static Mutex<HashMap<String, SaveSession>> {
    static STORE: OnceLock<Mutex<HashMap<String, SaveSession>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Steam Cloud detection info exposed to Flutter.
#[derive(Debug, Clone)]
pub struct SteamCloudStatusDto {
    pub is_cloud_profile: bool,
    pub detection_source: String,
    pub warning_message: Option<String>,
    pub local_switch_hint: Option<String>,
}

impl From<SteamCloudStatus> for SteamCloudStatusDto {
    fn from(v: SteamCloudStatus) -> Self {
        Self {
            is_cloud_profile: v.is_cloud_profile,
            detection_source: v.detection_source,
            warning_message: v.warning_message,
            local_switch_hint: v.local_switch_hint,
        }
    }
}

/// Discovered ETS2 profile metadata.
#[derive(Debug, Clone)]
pub struct ProfileInfoDto {
    pub id: String,
    pub display_name: String,
    pub profile_path: String,
    pub is_steam_profile: bool,
    pub save_count: u32,
    pub steam_cloud: SteamCloudStatusDto,
}

impl From<ProfileInfo> for ProfileInfoDto {
    fn from(v: ProfileInfo) -> Self {
        Self {
            id: v.id,
            display_name: v.display_name,
            profile_path: v.profile_path.to_string_lossy().into_owned(),
            is_steam_profile: v.is_steam_profile,
            save_count: v.save_count as u32,
            steam_cloud: v.steam_cloud.into(),
        }
    }
}

/// Metadata for one save slot inside a profile.
#[derive(Debug, Clone)]
pub struct SaveSlotInfoDto {
    pub slot_id: String,
    pub display_name: String,
    pub slot_kind: String,
    pub save_dir: String,
    pub game_sii_path: String,
    pub game_sii_size_bytes: u64,
    pub game_sii_format: String,
    pub saved_at_unix_secs: Option<u64>,
    pub game_time_minutes: Option<u64>,
    pub money_account: Option<i64>,
    pub player_xp: Option<i64>,
    pub info_sii_present: bool,
}

impl From<SaveSlotInfo> for SaveSlotInfoDto {
    fn from(v: SaveSlotInfo) -> Self {
        Self {
            slot_id: v.slot_id,
            display_name: v.display_name,
            slot_kind: v.slot_kind,
            save_dir: v.save_dir.to_string_lossy().into_owned(),
            game_sii_path: v.game_sii_path.to_string_lossy().into_owned(),
            game_sii_size_bytes: v.game_sii_size_bytes,
            game_sii_format: v.game_sii_format,
            saved_at_unix_secs: v.saved_at_unix_secs,
            game_time_minutes: v.game_time_minutes,
            money_account: v.money_account,
            player_xp: v.player_xp,
            info_sii_present: v.info_sii_present,
        }
    }
}

/// One RGB float triplet DTO.
#[derive(Debug, Clone)]
pub struct RgbColorDto {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl From<[f32; 3]> for RgbColorDto {
    fn from(v: [f32; 3]) -> Self {
        Self {
            r: v[0],
            g: v[1],
            b: v[2],
        }
    }
}

impl From<RgbColorDto> for [f32; 3] {
    fn from(v: RgbColorDto) -> Self {
        [v.r, v.g, v.b]
    }
}

/// One `slot_name[i] <-> slot_hookup[i]` entry.
#[derive(Debug, Clone)]
pub struct SlotHookupPairDto {
    pub index: u32,
    pub slot_name: String,
    pub slot_hookup: String,
}

impl From<SlotHookupPair> for SlotHookupPairDto {
    fn from(v: SlotHookupPair) -> Self {
        Self {
            index: v.index as u32,
            slot_name: v.slot_name,
            slot_hookup: v.slot_hookup,
        }
    }
}

impl From<SlotHookupPairDto> for SlotHookupPair {
    fn from(v: SlotHookupPairDto) -> Self {
        Self {
            index: v.index as usize,
            slot_name: v.slot_name,
            slot_hookup: v.slot_hookup,
        }
    }
}

/// Extracted metadata for a single vehicle or trailer accessory.
#[derive(Debug, Clone)]
pub struct AccessorySummaryDto {
    pub accessory_index: u32,
    pub unit_id: String,
    pub unit_type: String,
    pub slot_category: String,
    pub data_path: String,
    pub is_interior: bool,
    pub stack_index: u32,
    pub stack_count: u32,
    pub paint_color: Option<RgbColorDto>,
    pub paint_color_raw: Option<String>,
    pub refund: Option<i64>,
    pub slots: Vec<SlotHookupPairDto>,
    pub base_color: Option<RgbColorDto>,
    pub flip_color: Option<RgbColorDto>,
    pub flake_color: Option<RgbColorDto>,
    pub mask_r_color: Option<RgbColorDto>,
    pub mask_g_color: Option<RgbColorDto>,
    pub mask_b_color: Option<RgbColorDto>,
    pub offset: Option<i32>,
}

impl From<AccessorySummary> for AccessorySummaryDto {
    fn from(v: AccessorySummary) -> Self {
        Self {
            accessory_index: v.accessory_index as u32,
            unit_id: v.unit_id,
            unit_type: v.unit_type,
            slot_category: v.slot_category,
            data_path: v.data_path,
            is_interior: v.is_interior,
            stack_index: v.stack_index as u32,
            stack_count: v.stack_count as u32,
            paint_color: v.paint_color.map(Into::into),
            paint_color_raw: v.paint_color_raw,
            refund: v.refund,
            slots: v.slots.into_iter().map(Into::into).collect(),
            base_color: v.base_color.map(Into::into),
            flip_color: v.flip_color.map(Into::into),
            flake_color: v.flake_color.map(Into::into),
            mask_r_color: v.mask_r_color.map(Into::into),
            mask_g_color: v.mask_g_color.map(Into::into),
            mask_b_color: v.mask_b_color.map(Into::into),
            offset: v.offset,
        }
    }
}

/// Summary for one truck or trailer extracted from `player`.
#[derive(Debug, Clone)]
pub struct VehicleSummaryDto {
    pub unit_id: String,
    pub unit_type: String,
    pub is_trailer: bool,
    pub is_assigned: bool,
    pub is_player_vehicle: bool,
    pub brand: Option<String>,
    pub model: Option<String>,
    pub license_plate: Option<String>,
    pub odometer: Option<i64>,
    pub accessories: Vec<AccessorySummaryDto>,
}

impl From<VehicleSummary> for VehicleSummaryDto {
    fn from(v: VehicleSummary) -> Self {
        Self {
            unit_id: v.unit_id,
            unit_type: v.unit_type,
            is_trailer: v.is_trailer,
            is_assigned: v.is_assigned,
            is_player_vehicle: v.is_player_vehicle,
            brand: v.brand,
            model: v.model,
            license_plate: v.license_plate,
            odometer: v.odometer,
            accessories: v.accessories.into_iter().map(Into::into).collect(),
        }
    }
}

/// Save integrity verification result.
#[derive(Debug, Clone)]
pub struct IntegrityReportDto {
    pub ok: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub vehicles_checked: u32,
    pub trailers_checked: u32,
    pub accessories_checked: u32,
}

impl From<IntegrityReport> for IntegrityReportDto {
    fn from(v: IntegrityReport) -> Self {
        Self {
            ok: v.ok,
            errors: v.errors,
            warnings: v.warnings,
            vehicles_checked: v.vehicles_checked as u32,
            trailers_checked: v.trailers_checked as u32,
            accessories_checked: v.accessories_checked as u32,
        }
    }
}

/// Opened save session state returned when opening `game.sii`.
#[derive(Debug, Clone)]
pub struct SaveSessionDto {
    pub session_id: String,
    pub game_sii_path: String,
    pub source_format: String,
    pub player_unit_id: Option<String>,
    pub assigned_truck_id: Option<String>,
    pub my_truck_id: Option<String>,
    pub my_trailer_id: Option<String>,
    pub trucks: Vec<VehicleSummaryDto>,
    pub trailers: Vec<VehicleSummaryDto>,
    pub total_units: u32,
    pub integrity: IntegrityReportDto,
}

/// Result of any mutating editor operation (with updated vehicle and Undo/Redo state).
#[derive(Debug, Clone)]
pub struct SaveMutationDto {
    pub vehicle: VehicleSummaryDto,
    pub created_unit_id: Option<String>,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_count: u32,
    pub redo_count: u32,
    pub last_action_label: Option<String>,
}

/// Result of importing one or more community SII snippet blocks.
#[derive(Debug, Clone)]
pub struct SnippetImportResultDto {
    pub mutation: SaveMutationDto,
    pub imported_unit_ids: Vec<String>,
    pub old_ids: Vec<String>,
    pub slot_categories: Vec<String>,
    pub stacked_slots: Vec<String>,
}

/// Metadata for one timestamped backup folder.
#[derive(Debug, Clone)]
pub struct BackupEntryDto {
    pub backup_id: String,
    pub profile_id: String,
    pub save_id: String,
    pub backup_dir: String,
    pub created_at_unix_secs: u64,
    pub created_at_ms: u32,
    pub reason: String,
    pub files: Vec<String>,
    pub total_bytes: u64,
    pub game_sii_size_bytes: u64,
}

impl From<BackupEntry> for BackupEntryDto {
    fn from(v: BackupEntry) -> Self {
        Self {
            backup_id: v.backup_id,
            profile_id: v.profile_id,
            save_id: v.save_id,
            backup_dir: v.backup_dir.to_string_lossy().into_owned(),
            created_at_unix_secs: v.created_at_unix_secs,
            created_at_ms: v.created_at_ms,
            reason: v.reason,
            files: v.files,
            total_bytes: v.total_bytes,
            game_sii_size_bytes: v.game_sii_size_bytes,
        }
    }
}

/// Outcome of restoring a backup over a save slot directory.
#[derive(Debug, Clone)]
pub struct RestoreResultDto {
    pub restored_backup_id: String,
    pub safety_backup: BackupEntryDto,
    pub files_restored: Vec<String>,
}

impl From<RestoreResult> for RestoreResultDto {
    fn from(v: RestoreResult) -> Self {
        Self {
            restored_backup_id: v.restored_backup_id,
            safety_backup: v.safety_backup.into(),
            files_restored: v.files_restored,
        }
    }
}

/// Outcome of backing up a slot and saving `game.sii` atomically.
#[derive(Debug, Clone)]
pub struct SaveCommitResultDto {
    pub backup: BackupEntryDto,
    pub integrity: IntegrityReportDto,
    pub target_game_sii: String,
}

impl From<SaveCommitResult> for SaveCommitResultDto {
    fn from(v: SaveCommitResult) -> Self {
        Self {
            backup: v.backup.into(),
            integrity: v.integrity.into(),
            target_game_sii: v.target_game_sii.to_string_lossy().into_owned(),
        }
    }
}

fn resolve_docs_dir(docs_dir: Option<String>) -> Result<PathBuf> {
    if let Some(dir) = docs_dir.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    default_ets2_documents_dir()
        .ok_or_else(|| anyhow!("could not determine default ETS2 Documents directory"))
}

fn resolve_backup_root(backup_root: Option<String>) -> PathBuf {
    backup_root
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(default_backup_root)
}

fn build_mutation_dto(
    session: &SaveSession,
    vehicle_id: &str,
    created_unit_id: Option<String>,
) -> Result<SaveMutationDto> {
    let garage = session.doc.extract_garage()?;
    let vehicle = garage
        .trucks
        .into_iter()
        .chain(garage.trailers)
        .find(|v| v.unit_id == vehicle_id)
        .or_else(|| session.doc.extract_vehicle(vehicle_id, false, false, false))
        .ok_or_else(|| anyhow!("vehicle not found after mutation: {vehicle_id}"))?;
    Ok(SaveMutationDto {
        vehicle: vehicle.into(),
        created_unit_id,
        dirty: session.dirty,
        can_undo: !session.undo_stack.is_empty(),
        can_redo: !session.redo_stack.is_empty(),
        undo_count: session.undo_stack.len() as u32,
        redo_count: session.redo_stack.len() as u32,
        last_action_label: session.undo_stack.last().map(|e| e.label.clone()),
    })
}

/// Scans `profiles/` and `steam_profiles/` in the default or user-selected ETS2 Documents folder.
pub fn list_profiles_api(docs_dir: Option<String>) -> Result<Vec<ProfileInfoDto>> {
    let root = resolve_docs_dir(docs_dir)?;
    Ok(list_profiles(root)?.into_iter().map(Into::into).collect())
}

/// Lists all save slots under `<profile_path>/save/`.
pub fn list_save_slots_api(profile_path: String) -> Result<Vec<SaveSlotInfoDto>> {
    Ok(list_save_slots(profile_path)?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Opens and decodes `game.sii` into an in-memory editing session and returns garage metadata.
pub fn open_save_api(game_sii_path: String) -> Result<SaveSessionDto> {
    let path = PathBuf::from(&game_sii_path);
    let doc = SiiDocument::open_file(&path)?;
    let garage: SaveGarageData = doc.extract_garage()?;
    let integrity = doc.verify_integrity();

    let session_id = format!("save_{}", SESSION_COUNTER.fetch_add(1, Ordering::Relaxed));
    let mut guard = sessions()
        .lock()
        .map_err(|_| anyhow!("save session registry lock poisoned"))?;
    guard.insert(
        session_id.clone(),
        SaveSession {
            doc,
            game_sii_path: path,
            dirty: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        },
    );

    Ok(SaveSessionDto {
        session_id,
        game_sii_path,
        source_format: garage.source_format,
        player_unit_id: garage.player_unit_id,
        assigned_truck_id: garage.assigned_truck_id,
        my_truck_id: garage.my_truck_id,
        my_trailer_id: garage.my_trailer_id,
        trucks: garage.trucks.into_iter().map(Into::into).collect(),
        trailers: garage.trailers.into_iter().map(Into::into).collect(),
        total_units: garage.total_units as u32,
        integrity: integrity.into(),
    })
}

/// Releases an open in-memory save session to free RAM.
pub fn close_save_session_api(session_id: String) -> Result<()> {
    let mut guard = sessions()
        .lock()
        .map_err(|_| anyhow!("save session registry lock poisoned"))?;
    guard.remove(&session_id);
    Ok(())
}

/// Adds a new accessory block to a truck or trailer (allows stacking duplicate slots).
pub fn add_accessory_api(
    session_id: String,
    vehicle_id: String,
    unit_type: String,
    data_path: String,
    paint_color: Option<RgbColorDto>,
    paint_color_raw: Option<String>,
    refund: Option<i64>,
    hookups: Vec<SlotHookupPairDto>,
) -> Result<SaveMutationDto> {
    let mut guard = sessions()
        .lock()
        .map_err(|_| anyhow!("save session registry lock poisoned"))?;
    let session = guard
        .get_mut(&session_id)
        .ok_or_else(|| anyhow!("unknown save session: {session_id}"))?;

    let before = session.doc.capture_vehicle_snapshot(&vehicle_id)?;
    let created_id = session.doc.add_accessory(AddAccessoryRequest {
        vehicle_id: vehicle_id.clone(),
        unit_type,
        data_path,
        paint_color: paint_color.map(Into::into),
        paint_color_raw,
        refund,
        hookups: hookups.into_iter().map(Into::into).collect(),
    })?;
    let after = session.doc.capture_vehicle_snapshot(&vehicle_id)?;
    session.undo_stack.push(EditHistoryEntry {
        label: "add_accessory".to_owned(),
        before,
        after,
    });
    session.redo_stack.clear();
    session.dirty = true;

    build_mutation_dto(session, &vehicle_id, Some(created_id))
}

/// Updates an existing accessory's path, optional paint color, refund, or hookup list.
#[allow(clippy::too_many_arguments)]
pub fn update_accessory_api(
    session_id: String,
    vehicle_id: String,
    accessory_id: String,
    data_path: Option<String>,
    paint_color: Option<RgbColorDto>,
    clear_paint_color: bool,
    refund: Option<i64>,
    clear_refund: bool,
    hookups: Option<Vec<SlotHookupPairDto>>,
) -> Result<SaveMutationDto> {
    let mut guard = sessions()
        .lock()
        .map_err(|_| anyhow!("save session registry lock poisoned"))?;
    let session = guard
        .get_mut(&session_id)
        .ok_or_else(|| anyhow!("unknown save session: {session_id}"))?;

    let before = session.doc.capture_vehicle_snapshot(&vehicle_id)?;
    session.doc.update_accessory(UpdateAccessoryRequest {
        vehicle_id: vehicle_id.clone(),
        accessory_id,
        data_path,
        paint_color: paint_color.map(Into::into),
        clear_paint_color,
        refund,
        clear_refund,
        hookups: hookups.map(|list| list.into_iter().map(Into::into).collect()),
    })?;
    let after = session.doc.capture_vehicle_snapshot(&vehicle_id)?;
    session.undo_stack.push(EditHistoryEntry {
        label: "update_accessory".to_owned(),
        before,
        after,
    });
    session.redo_stack.clear();
    session.dirty = true;

    build_mutation_dto(session, &vehicle_id, None)
}

/// Removes an accessory from a vehicle or trailer (and deletes its block if unreferenced).
pub fn remove_accessory_api(
    session_id: String,
    vehicle_id: String,
    accessory_id: String,
) -> Result<SaveMutationDto> {
    let mut guard = sessions()
        .lock()
        .map_err(|_| anyhow!("save session registry lock poisoned"))?;
    let session = guard
        .get_mut(&session_id)
        .ok_or_else(|| anyhow!("unknown save session: {session_id}"))?;

    let before = session.doc.capture_vehicle_snapshot(&vehicle_id)?;
    session.doc.remove_accessory(&vehicle_id, &accessory_id)?;
    let after = session.doc.capture_vehicle_snapshot(&vehicle_id)?;
    session.undo_stack.push(EditHistoryEntry {
        label: "remove_accessory".to_owned(),
        before,
        after,
    });
    session.redo_stack.clear();
    session.dirty = true;

    build_mutation_dto(session, &vehicle_id, None)
}

/// Updates paint job path and/or color channels on a vehicle or trailer.
#[allow(clippy::too_many_arguments)]
pub fn update_paint_job_api(
    session_id: String,
    vehicle_id: String,
    data_path: Option<String>,
    base_color: Option<RgbColorDto>,
    flip_color: Option<RgbColorDto>,
    flake_color: Option<RgbColorDto>,
    mask_r_color: Option<RgbColorDto>,
    mask_g_color: Option<RgbColorDto>,
    mask_b_color: Option<RgbColorDto>,
) -> Result<SaveMutationDto> {
    let mut guard = sessions()
        .lock()
        .map_err(|_| anyhow!("save session registry lock poisoned"))?;
    let session = guard
        .get_mut(&session_id)
        .ok_or_else(|| anyhow!("unknown save session: {session_id}"))?;

    let before = session.doc.capture_vehicle_snapshot(&vehicle_id)?;
    let paint_id = session.doc.update_paint_job(UpdatePaintJobRequest {
        vehicle_id: vehicle_id.clone(),
        data_path,
        base_color: base_color.map(Into::into),
        flip_color: flip_color.map(Into::into),
        flake_color: flake_color.map(Into::into),
        mask_r_color: mask_r_color.map(Into::into),
        mask_g_color: mask_g_color.map(Into::into),
        mask_b_color: mask_b_color.map(Into::into),
    })?;
    let after = session.doc.capture_vehicle_snapshot(&vehicle_id)?;
    session.undo_stack.push(EditHistoryEntry {
        label: "update_paint_job".to_owned(),
        before,
        after,
    });
    session.redo_stack.clear();
    session.dirty = true;

    build_mutation_dto(session, &vehicle_id, Some(paint_id))
}

/// Imports pasted SII accessory snippet blocks onto a vehicle or trailer.
pub fn import_snippet_api(
    session_id: String,
    vehicle_id: String,
    snippet_text: String,
) -> Result<SnippetImportResultDto> {
    let mut guard = sessions()
        .lock()
        .map_err(|_| anyhow!("save session registry lock poisoned"))?;
    let session = guard
        .get_mut(&session_id)
        .ok_or_else(|| anyhow!("unknown save session: {session_id}"))?;

    let before = session.doc.capture_vehicle_snapshot(&vehicle_id)?;
    let res: SnippetImportResult = session.doc.import_snippet(&vehicle_id, &snippet_text)?;
    let after = session.doc.capture_vehicle_snapshot(&vehicle_id)?;
    session.undo_stack.push(EditHistoryEntry {
        label: "import_snippet".to_owned(),
        before,
        after,
    });
    session.redo_stack.clear();
    session.dirty = true;

    let mutation = build_mutation_dto(session, &vehicle_id, None)?;
    let old_ids = res.old_to_new_ids.into_iter().map(|(old, _)| old).collect();
    Ok(SnippetImportResultDto {
        mutation,
        imported_unit_ids: res.imported_unit_ids,
        old_ids,
        slot_categories: res.slot_categories,
        stacked_slots: res.stacked_slots,
    })
}

/// Exports selected accessory blocks (or all `vehicle_addon_accessory` blocks when empty) as SII text.
pub fn export_snippet_api(
    session_id: String,
    vehicle_id: String,
    accessory_ids: Vec<String>,
) -> Result<String> {
    let guard = sessions()
        .lock()
        .map_err(|_| anyhow!("save session registry lock poisoned"))?;
    let session = guard
        .get(&session_id)
        .ok_or_else(|| anyhow!("unknown save session: {session_id}"))?;
    Ok(session.doc.export_snippet(&vehicle_id, &accessory_ids)?)
}

/// Undoes the most recent edit on the active save session.
pub fn undo_save_edit_api(session_id: String) -> Result<SaveMutationDto> {
    let mut guard = sessions()
        .lock()
        .map_err(|_| anyhow!("save session registry lock poisoned"))?;
    let session = guard
        .get_mut(&session_id)
        .ok_or_else(|| anyhow!("unknown save session: {session_id}"))?;
    let entry = session
        .undo_stack
        .pop()
        .ok_or_else(|| anyhow!("nothing to undo"))?;
    let vehicle_id = entry.before.vehicle_id.clone();
    session.doc.apply_vehicle_snapshot(&entry.before)?;
    session.redo_stack.push(entry);
    session.dirty = !session.undo_stack.is_empty();
    build_mutation_dto(session, &vehicle_id, None)
}

/// Redoes the most recently undone edit on the active save session.
pub fn redo_save_edit_api(session_id: String) -> Result<SaveMutationDto> {
    let mut guard = sessions()
        .lock()
        .map_err(|_| anyhow!("save session registry lock poisoned"))?;
    let session = guard
        .get_mut(&session_id)
        .ok_or_else(|| anyhow!("unknown save session: {session_id}"))?;
    let entry = session
        .redo_stack
        .pop()
        .ok_or_else(|| anyhow!("nothing to redo"))?;
    let vehicle_id = entry.after.vehicle_id.clone();
    session.doc.apply_vehicle_snapshot(&entry.after)?;
    session.undo_stack.push(entry);
    session.dirty = true;
    build_mutation_dto(session, &vehicle_id, None)
}

/// Validates save reference integrity for the currently open session.
pub fn verify_save_integrity_api(session_id: String) -> Result<IntegrityReportDto> {
    let guard = sessions()
        .lock()
        .map_err(|_| anyhow!("save session registry lock poisoned"))?;
    let session = guard
        .get(&session_id)
        .ok_or_else(|| anyhow!("unknown save session: {session_id}"))?;
    Ok(session.doc.verify_integrity().into())
}

/// Creates a full slot backup first, then atomically writes and re-validates `game.sii`.
pub fn backup_and_save_api(
    session_id: String,
    backup_root: Option<String>,
    profile_id: String,
    save_id: String,
    reason: String,
) -> Result<SaveCommitResultDto> {
    let mut guard = sessions()
        .lock()
        .map_err(|_| anyhow!("save session registry lock poisoned"))?;
    let session = guard
        .get_mut(&session_id)
        .ok_or_else(|| anyhow!("unknown save session: {session_id}"))?;
    let save_dir = session
        .game_sii_path
        .parent()
        .context("save file path has no parent directory")?
        .to_path_buf();
    let root = resolve_backup_root(backup_root);
    let result = backup_and_save(&session.doc, &save_dir, root, &profile_id, &save_id, &reason)?;
    session.dirty = false;
    Ok(result.into())
}

/// Lists all backups for a given `(profile_id, save_id)` newest-first.
pub fn list_backups_api(
    backup_root: Option<String>,
    profile_id: String,
    save_id: String,
) -> Result<Vec<BackupEntryDto>> {
    let root = resolve_backup_root(backup_root);
    Ok(list_backups(root, &profile_id, &save_id)?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Creates a manual timestamped backup of a save slot folder.
pub fn create_backup_api(
    save_dir: String,
    backup_root: Option<String>,
    profile_id: String,
    save_id: String,
    reason: String,
) -> Result<BackupEntryDto> {
    let root = resolve_backup_root(backup_root);
    Ok(create_backup(save_dir, root, &profile_id, &save_id, &reason)?.into())
}

/// Restores a backup over `target_save_dir`, taking a pre-restore safety backup first.
pub fn restore_backup_api(
    backup_dir: String,
    target_save_dir: String,
    backup_root: Option<String>,
    profile_id: String,
    save_id: String,
) -> Result<RestoreResultDto> {
    let root = resolve_backup_root(backup_root);
    Ok(restore_backup(backup_dir, target_save_dir, root, &profile_id, &save_id)?.into())
}
