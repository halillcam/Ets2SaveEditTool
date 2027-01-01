import 'package:bloc_test/bloc_test.dart';
import 'package:ets2_save_editor/features/profile/cubit/profile_cubit.dart';
import 'package:ets2_save_editor/features/profile/cubit/profile_state.dart';
import 'package:ets2_save_editor/features/profile/data/profile_models.dart';
import 'package:ets2_save_editor/features/profile/data/profile_repository.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

class _MockProfileRepository extends Mock implements ProfileRepository {}

void main() {
  late _MockProfileRepository repo;

  const steamProfile = ProfileInfo(
    id: '737465616D',
    displayName: 'steam',
    profilePath: r'C:\docs\steam_profiles\737465616D',
    isSteamProfile: true,
    saveCount: 1,
    steamCloud: SteamCloudStatus(
      isCloudProfile: true,
      detectionSource: 'steam_profiles_dir',
      warningMessage: 'Steam Cloud active',
      localSwitchHint: 'Disable cloud',
    ),
  );

  const localProfile = ProfileInfo(
    id: '2F4149524C494E45532F2F',
    displayName: '/AIRLINES//',
    profilePath: r'C:\docs\profiles\2F4149524C494E45532F2F',
    isSteamProfile: false,
    saveCount: 2,
    steamCloud: SteamCloudStatus(
      isCloudProfile: false,
      detectionSource: 'local_profile',
    ),
  );

  const quicksave = SaveSlotInfo(
    slotId: 'quicksave',
    displayName: 'Quicksave',
    slotKind: 'quicksave',
    saveDir: r'C:\docs\profiles\2F4149524C494E45532F2F\save\quicksave',
    gameSiiPath:
        r'C:\docs\profiles\2F4149524C494E45532F2F\save\quicksave\game.sii',
    gameSiiSizeBytes: 12525023,
    gameSiiFormat: 'text',
    savedAtUnixSecs: 1700000000,
    gameTimeMinutes: 12000,
    infoSiiPresent: true,
  );

  const backup = BackupEntry(
    backupId: '20270101_120000_000',
    profileId: '2F4149524C494E45532F2F',
    saveId: 'quicksave',
    backupDir: r'C:\backups\20270101_120000_000',
    createdAtUnixSecs: 1800000000,
    createdAtMs: 0,
    reason: 'editor_save',
    files: ['game.sii', 'info.sii'],
    totalBytes: 12526183,
    gameSiiSizeBytes: 12525023,
  );

  setUp(() {
    repo = _MockProfileRepository();
  });

  group('ProfileCubit', () {
    blocTest<ProfileCubit, ProfileState>(
      'prefers local profile and loads its save slots on loadProfiles',
      build: () {
        when(() => repo.listProfiles(docsDir: null))
            .thenAnswer((_) async => [steamProfile, localProfile]);
        when(() => repo.listSaveSlots(profilePath: localProfile.profilePath))
            .thenAnswer((_) async => [quicksave]);
        return ProfileCubit(repository: repo);
      },
      act: (cubit) => cubit.loadProfiles(),
      expect: () => [
        const ProfileState(status: ProfileStatus.loadingProfiles),
        const ProfileState(
          status: ProfileStatus.ready,
          profiles: [steamProfile, localProfile],
          selectedProfile: localProfile,
        ),
        const ProfileState(
          status: ProfileStatus.loadingSlots,
          profiles: [steamProfile, localProfile],
          selectedProfile: localProfile,
        ),
        const ProfileState(
          status: ProfileStatus.ready,
          profiles: [steamProfile, localProfile],
          selectedProfile: localProfile,
          slots: [quicksave],
        ),
      ],
    );

    blocTest<ProfileCubit, ProfileState>(
      'exposes hasSteamCloudWarning when a cloud profile is selected',
      build: () {
        when(() => repo.listSaveSlots(profilePath: steamProfile.profilePath))
            .thenAnswer((_) async => const []);
        return ProfileCubit(repository: repo);
      },
      act: (cubit) => cubit.selectProfile(steamProfile),
      verify: (cubit) {
        expect(cubit.state.hasSteamCloudWarning, isTrue);
        expect(cubit.state.selectedProfile?.id, steamProfile.id);
      },
    );

    blocTest<ProfileCubit, ProfileState>(
      'selects save slot and restores backup with safety snapshot',
      build: () {
        when(
          () => repo.listBackups(
            backupRoot: null,
            profileId: localProfile.id,
            saveId: quicksave.slotId,
          ),
        ).thenAnswer((_) async => [backup]);
        when(
          () => repo.restoreBackup(
            backupDir: backup.backupDir,
            targetSaveDir: quicksave.saveDir,
            backupRoot: null,
            profileId: localProfile.id,
            saveId: quicksave.slotId,
          ),
        ).thenAnswer(
          (_) async => const RestoreResult(
            restoredBackupId: '20270101_120000_000',
            safetyBackup: BackupEntry(
              backupId: '20270101_120500_000',
              profileId: '2F4149524C494E45532F2F',
              saveId: 'quicksave',
              backupDir: r'C:\backups\20270101_120500_000',
              createdAtUnixSecs: 1800000300,
              createdAtMs: 0,
              reason: 'pre_restore_safety',
              files: ['game.sii', 'info.sii'],
              totalBytes: 12526183,
              gameSiiSizeBytes: 12525023,
            ),
            filesRestored: ['game.sii', 'info.sii'],
          ),
        );
        return ProfileCubit(repository: repo);
      },
      seed: () => const ProfileState(
        status: ProfileStatus.ready,
        profiles: [localProfile],
        selectedProfile: localProfile,
        slots: [quicksave],
      ),
      act: (cubit) async {
        await cubit.selectSlot(quicksave);
        await cubit.restoreBackup(backup);
      },
      verify: (cubit) {
        expect(cubit.state.lastRestore?.safetyBackup.reason,
            'pre_restore_safety');
        expect(cubit.state.backups, [backup]);
        expect(cubit.state.status, ProfileStatus.ready);
      },
    );
  });
}
