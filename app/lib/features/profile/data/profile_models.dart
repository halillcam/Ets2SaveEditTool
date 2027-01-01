import 'package:equatable/equatable.dart';

/// Steam Cloud detection info for an ETS2 profile.
class SteamCloudStatus extends Equatable {
  const SteamCloudStatus({
    required this.isCloudProfile,
    required this.detectionSource,
    this.warningMessage,
    this.localSwitchHint,
  });

  final bool isCloudProfile;
  final String detectionSource;
  final String? warningMessage;
  final String? localSwitchHint;

  @override
  List<Object?> get props => [
        isCloudProfile,
        detectionSource,
        warningMessage,
        localSwitchHint,
      ];
}

/// Discovered local or Steam Cloud ETS2 profile.
class ProfileInfo extends Equatable {
  const ProfileInfo({
    required this.id,
    required this.displayName,
    required this.profilePath,
    required this.isSteamProfile,
    required this.saveCount,
    required this.steamCloud,
  });

  final String id;
  final String displayName;
  final String profilePath;
  final bool isSteamProfile;
  final int saveCount;
  final SteamCloudStatus steamCloud;

  @override
  List<Object?> get props => [
        id,
        displayName,
        profilePath,
        isSteamProfile,
        saveCount,
        steamCloud,
      ];
}

/// Metadata for a single save slot inside a profile.
class SaveSlotInfo extends Equatable {
  const SaveSlotInfo({
    required this.slotId,
    required this.displayName,
    required this.slotKind,
    required this.saveDir,
    required this.gameSiiPath,
    required this.gameSiiSizeBytes,
    required this.gameSiiFormat,
    this.savedAtUnixSecs,
    this.gameTimeMinutes,
    this.moneyAccount,
    this.playerXp,
    required this.infoSiiPresent,
  });

  final String slotId;
  final String displayName;
  final String slotKind;
  final String saveDir;
  final String gameSiiPath;
  final int gameSiiSizeBytes;
  final String gameSiiFormat;
  final int? savedAtUnixSecs;
  final int? gameTimeMinutes;
  final int? moneyAccount;
  final int? playerXp;
  final bool infoSiiPresent;

  @override
  List<Object?> get props => [
        slotId,
        displayName,
        slotKind,
        saveDir,
        gameSiiPath,
        gameSiiSizeBytes,
        gameSiiFormat,
        savedAtUnixSecs,
        gameTimeMinutes,
        moneyAccount,
        playerXp,
        infoSiiPresent,
      ];
}

/// Metadata for a timestamped slot backup directory.
class BackupEntry extends Equatable {
  const BackupEntry({
    required this.backupId,
    required this.profileId,
    required this.saveId,
    required this.backupDir,
    required this.createdAtUnixSecs,
    required this.createdAtMs,
    required this.reason,
    required this.files,
    required this.totalBytes,
    required this.gameSiiSizeBytes,
  });

  final String backupId;
  final String profileId;
  final String saveId;
  final String backupDir;
  final int createdAtUnixSecs;
  final int createdAtMs;
  final String reason;
  final List<String> files;
  final int totalBytes;
  final int gameSiiSizeBytes;

  @override
  List<Object?> get props => [
        backupId,
        profileId,
        saveId,
        backupDir,
        createdAtUnixSecs,
        createdAtMs,
        reason,
        files,
        totalBytes,
        gameSiiSizeBytes,
      ];
}

/// Outcome of restoring a backup over a save slot directory.
class RestoreResult extends Equatable {
  const RestoreResult({
    required this.restoredBackupId,
    required this.safetyBackup,
    required this.filesRestored,
  });

  final String restoredBackupId;
  final BackupEntry safetyBackup;
  final List<String> filesRestored;

  @override
  List<Object?> get props => [restoredBackupId, safetyBackup, filesRestored];
}
