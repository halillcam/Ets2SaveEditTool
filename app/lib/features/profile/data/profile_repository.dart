import 'profile_models.dart';

/// Abstract gateway between [ProfileCubit] and the Rust profile/backup backend.
abstract class ProfileRepository {
  /// Scans `profiles/` and `steam_profiles/` in the default or selected Documents folder.
  Future<List<ProfileInfo>> listProfiles({String? docsDir});

  /// Lists all save slots under `<profilePath>/save/`.
  Future<List<SaveSlotInfo>> listSaveSlots({required String profilePath});

  /// Lists backup history entries for `(profileId, saveId)` newest-first.
  Future<List<BackupEntry>> listBackups({
    String? backupRoot,
    required String profileId,
    required String saveId,
  });

  /// Creates a manual timestamped backup of a save slot folder.
  Future<BackupEntry> createBackup({
    required String saveDir,
    String? backupRoot,
    required String profileId,
    required String saveId,
    String reason = 'manual_backup',
  });

  /// Restores a backup over `targetSaveDir` after taking a pre-restore safety backup.
  Future<RestoreResult> restoreBackup({
    required String backupDir,
    required String targetSaveDir,
    String? backupRoot,
    required String profileId,
    required String saveId,
  });
}
