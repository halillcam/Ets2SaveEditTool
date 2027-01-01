import '../../../bridge/api/save.dart' as frb;
import 'profile_models.dart';
import 'profile_repository.dart';

/// Production [ProfileRepository] backed by `flutter_rust_bridge` v2 and `sii_codec`.
class BridgeProfileRepository implements ProfileRepository {
  const BridgeProfileRepository();

  @override
  Future<List<ProfileInfo>> listProfiles({String? docsDir}) async {
    final dtos = await frb.listProfilesApi(docsDir: docsDir);
    return dtos
        .map(
          (d) => ProfileInfo(
            id: d.id,
            displayName: d.displayName,
            profilePath: d.profilePath,
            isSteamProfile: d.isSteamProfile,
            saveCount: d.saveCount,
            steamCloud: SteamCloudStatus(
              isCloudProfile: d.steamCloud.isCloudProfile,
              detectionSource: d.steamCloud.detectionSource,
              warningMessage: d.steamCloud.warningMessage,
              localSwitchHint: d.steamCloud.localSwitchHint,
            ),
          ),
        )
        .toList(growable: false);
  }

  @override
  Future<List<SaveSlotInfo>> listSaveSlots({
    required String profilePath,
  }) async {
    final dtos = await frb.listSaveSlotsApi(profilePath: profilePath);
    return dtos
        .map(
          (d) => SaveSlotInfo(
            slotId: d.slotId,
            displayName: d.displayName,
            slotKind: d.slotKind,
            saveDir: d.saveDir,
            gameSiiPath: d.gameSiiPath,
            gameSiiSizeBytes: d.gameSiiSizeBytes.toInt(),
            gameSiiFormat: d.gameSiiFormat,
            savedAtUnixSecs: d.savedAtUnixSecs?.toInt(),
            gameTimeMinutes: d.gameTimeMinutes?.toInt(),
            moneyAccount: d.moneyAccount?.toInt(),
            playerXp: d.playerXp?.toInt(),
            infoSiiPresent: d.infoSiiPresent,
          ),
        )
        .toList(growable: false);
  }

  @override
  Future<List<BackupEntry>> listBackups({
    String? backupRoot,
    required String profileId,
    required String saveId,
  }) async {
    final dtos = await frb.listBackupsApi(
      backupRoot: backupRoot,
      profileId: profileId,
      saveId: saveId,
    );
    return dtos.map(mapBackupEntryDto).toList(growable: false);
  }

  @override
  Future<BackupEntry> createBackup({
    required String saveDir,
    String? backupRoot,
    required String profileId,
    required String saveId,
    String reason = 'manual_backup',
  }) async {
    final dto = await frb.createBackupApi(
      saveDir: saveDir,
      backupRoot: backupRoot,
      profileId: profileId,
      saveId: saveId,
      reason: reason,
    );
    return mapBackupEntryDto(dto);
  }

  @override
  Future<RestoreResult> restoreBackup({
    required String backupDir,
    required String targetSaveDir,
    String? backupRoot,
    required String profileId,
    required String saveId,
  }) async {
    final dto = await frb.restoreBackupApi(
      backupDir: backupDir,
      targetSaveDir: targetSaveDir,
      backupRoot: backupRoot,
      profileId: profileId,
      saveId: saveId,
    );
    return RestoreResult(
      restoredBackupId: dto.restoredBackupId,
      safetyBackup: mapBackupEntryDto(dto.safetyBackup),
      filesRestored: dto.filesRestored,
    );
  }
}

/// Shared mapper converting FRB [frb.BackupEntryDto] to [BackupEntry].
BackupEntry mapBackupEntryDto(frb.BackupEntryDto d) {
  return BackupEntry(
    backupId: d.backupId,
    profileId: d.profileId,
    saveId: d.saveId,
    backupDir: d.backupDir,
    createdAtUnixSecs: d.createdAtUnixSecs.toInt(),
    createdAtMs: d.createdAtMs,
    reason: d.reason,
    files: d.files,
    totalBytes: d.totalBytes.toInt(),
    gameSiiSizeBytes: d.gameSiiSizeBytes.toInt(),
  );
}
