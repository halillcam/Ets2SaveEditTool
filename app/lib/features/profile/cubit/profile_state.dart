import 'package:equatable/equatable.dart';

import '../data/profile_models.dart';

/// Lifecycle phase of profile scanning, save slot listing, and backups.
enum ProfileStatus {
  initial,
  loadingProfiles,
  loadingSlots,
  managingBackup,
  ready,
  error,
}

/// Immutable state owned by [ProfileCubit].
class ProfileState extends Equatable {
  const ProfileState({
    this.status = ProfileStatus.initial,
    this.docsDir,
    this.profiles = const [],
    this.selectedProfile,
    this.slots = const [],
    this.selectedSlot,
    this.backups = const [],
    this.lastRestore,
    this.errorMessage,
  });

  final ProfileStatus status;
  final String? docsDir;
  final List<ProfileInfo> profiles;
  final ProfileInfo? selectedProfile;
  final List<SaveSlotInfo> slots;
  final SaveSlotInfo? selectedSlot;
  final List<BackupEntry> backups;
  final RestoreResult? lastRestore;
  final String? errorMessage;

  bool get hasSteamCloudWarning =>
      selectedProfile?.steamCloud.isCloudProfile == true ||
      (selectedProfile?.steamCloud.warningMessage?.isNotEmpty ?? false);

  ProfileState copyWith({
    ProfileStatus? status,
    String? docsDir,
    bool clearDocsDir = false,
    List<ProfileInfo>? profiles,
    ProfileInfo? selectedProfile,
    bool clearSelectedProfile = false,
    List<SaveSlotInfo>? slots,
    SaveSlotInfo? selectedSlot,
    bool clearSelectedSlot = false,
    List<BackupEntry>? backups,
    RestoreResult? lastRestore,
    bool clearLastRestore = false,
    String? errorMessage,
    bool clearError = false,
  }) {
    return ProfileState(
      status: status ?? this.status,
      docsDir: clearDocsDir ? null : (docsDir ?? this.docsDir),
      profiles: profiles ?? this.profiles,
      selectedProfile: clearSelectedProfile
          ? null
          : (selectedProfile ?? this.selectedProfile),
      slots: slots ?? this.slots,
      selectedSlot:
          clearSelectedSlot ? null : (selectedSlot ?? this.selectedSlot),
      backups: backups ?? this.backups,
      lastRestore:
          clearLastRestore ? null : (lastRestore ?? this.lastRestore),
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }

  @override
  List<Object?> get props => [
        status,
        docsDir,
        profiles,
        selectedProfile,
        slots,
        selectedSlot,
        backups,
        lastRestore,
        errorMessage,
      ];
}
