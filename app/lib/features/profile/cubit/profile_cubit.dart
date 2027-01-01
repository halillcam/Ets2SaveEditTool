import 'package:flutter_bloc/flutter_bloc.dart';

import '../data/profile_models.dart';
import '../data/profile_repository.dart';
import 'profile_state.dart';

/// Coordinates ETS2 profile discovery, Steam Cloud detection awareness,
/// save slot listing, and backup/restore history.
class ProfileCubit extends Cubit<ProfileState> {
  ProfileCubit({required this._repository}) : super(const ProfileState());

  final ProfileRepository _repository;

  /// Scans `profiles/` and `steam_profiles/` in the default or user-chosen Documents folder.
  Future<void> loadProfiles({String? docsDir}) async {
    final normalizedDocs =
        docsDir?.trim().isEmpty ?? true ? null : docsDir!.trim();
    emit(
      state.copyWith(
        status: ProfileStatus.loadingProfiles,
        docsDir: normalizedDocs,
        clearDocsDir: normalizedDocs == null,
        clearError: true,
        clearLastRestore: true,
      ),
    );

    try {
      final profiles = await _repository.listProfiles(docsDir: normalizedDocs);
      if (isClosed) {
        return;
      }
      final preferred = profiles.isEmpty
          ? null
          : profiles.firstWhere(
              (p) => !p.steamCloud.isCloudProfile,
              orElse: () => profiles.first,
            );
      emit(
        state.copyWith(
          status: ProfileStatus.ready,
          profiles: profiles,
          selectedProfile: preferred,
          clearSelectedProfile: preferred == null,
          slots: const [],
          clearSelectedSlot: true,
          backups: const [],
        ),
      );
      if (preferred != null) {
        await selectProfile(preferred);
      }
    } catch (error) {
      if (!isClosed) {
        emit(
          state.copyWith(
            status: ProfileStatus.error,
            errorMessage: error.toString(),
          ),
        );
      }
    }
  }

  /// Selects a profile and lists its save slots.
  Future<void> selectProfile(ProfileInfo profile) async {
    emit(
      state.copyWith(
        status: ProfileStatus.loadingSlots,
        selectedProfile: profile,
        clearSelectedSlot: true,
        backups: const [],
        clearError: true,
        clearLastRestore: true,
      ),
    );

    try {
      final slots = await _repository.listSaveSlots(
        profilePath: profile.profilePath,
      );
      if (isClosed) {
        return;
      }
      emit(
        state.copyWith(
          status: ProfileStatus.ready,
          slots: slots,
        ),
      );
    } catch (error) {
      if (!isClosed) {
        emit(
          state.copyWith(
            status: ProfileStatus.error,
            errorMessage: error.toString(),
          ),
        );
      }
    }
  }

  /// Selects a save slot and loads its timestamped backup history.
  Future<void> selectSlot(SaveSlotInfo slot, {String? backupRoot}) async {
    emit(
      state.copyWith(
        selectedSlot: slot,
        clearError: true,
        clearLastRestore: true,
      ),
    );
    await refreshBackups(backupRoot: backupRoot);
  }

  /// Refreshes backup history for the currently selected profile and save slot.
  Future<void> refreshBackups({String? backupRoot}) async {
    final profile = state.selectedProfile;
    final slot = state.selectedSlot;
    if (profile == null || slot == null) {
      return;
    }

    try {
      final backups = await _repository.listBackups(
        backupRoot: backupRoot,
        profileId: profile.id,
        saveId: slot.slotId,
      );
      if (!isClosed) {
        emit(state.copyWith(status: ProfileStatus.ready, backups: backups));
      }
    } catch (error) {
      if (!isClosed) {
        emit(
          state.copyWith(
            status: ProfileStatus.error,
            errorMessage: error.toString(),
          ),
        );
      }
    }
  }

  /// Takes a manual timestamped backup of the selected save slot.
  Future<void> createManualBackup({
    String? backupRoot,
    String reason = 'manual_backup',
  }) async {
    final profile = state.selectedProfile;
    final slot = state.selectedSlot;
    if (profile == null || slot == null) {
      emit(
        state.copyWith(
          status: ProfileStatus.error,
          errorMessage: 'Select a profile and save slot before backing up',
        ),
      );
      return;
    }

    emit(state.copyWith(status: ProfileStatus.managingBackup, clearError: true));
    try {
      await _repository.createBackup(
        saveDir: slot.saveDir,
        backupRoot: backupRoot,
        profileId: profile.id,
        saveId: slot.slotId,
        reason: reason,
      );
      await refreshBackups(backupRoot: backupRoot);
    } catch (error) {
      if (!isClosed) {
        emit(
          state.copyWith(
            status: ProfileStatus.error,
            errorMessage: error.toString(),
          ),
        );
      }
    }
  }

  /// Restores a selected backup over the active save slot (auto-takes a safety backup first).
  Future<void> restoreBackup(
    BackupEntry backup, {
    String? backupRoot,
  }) async {
    final profile = state.selectedProfile;
    final slot = state.selectedSlot;
    if (profile == null || slot == null) {
      emit(
        state.copyWith(
          status: ProfileStatus.error,
          errorMessage: 'Select a profile and save slot before restoring',
        ),
      );
      return;
    }

    emit(
      state.copyWith(
        status: ProfileStatus.managingBackup,
        clearError: true,
        clearLastRestore: true,
      ),
    );
    try {
      final result = await _repository.restoreBackup(
        backupDir: backup.backupDir,
        targetSaveDir: slot.saveDir,
        backupRoot: backupRoot,
        profileId: profile.id,
        saveId: slot.slotId,
      );
      final backups = await _repository.listBackups(
        backupRoot: backupRoot,
        profileId: profile.id,
        saveId: slot.slotId,
      );
      if (!isClosed) {
        emit(
          state.copyWith(
            status: ProfileStatus.ready,
            backups: backups,
            lastRestore: result,
          ),
        );
      }
    } catch (error) {
      if (!isClosed) {
        emit(
          state.copyWith(
            status: ProfileStatus.error,
            errorMessage: error.toString(),
          ),
        );
      }
    }
  }
}
