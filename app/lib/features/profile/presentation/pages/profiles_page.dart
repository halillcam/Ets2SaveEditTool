import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';

import '../../../../core/constants/app_strings.dart';
import '../../../setup/cubit/setup_cubit.dart';
import '../../../setup/cubit/setup_state.dart';
import '../../../shell/presentation/widgets/app_top_bar.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';
import '../../cubit/profile_cubit.dart';
import '../../cubit/profile_state.dart';
import '../../data/profile_models.dart';
import '../widgets/backup_history_column.dart';
import '../widgets/profile_list_column.dart';
import '../widgets/save_slots_column.dart';

/// Screen 2 — Profiles, Saves & Backup Manager.
class ProfilesPage extends StatelessWidget {
  const ProfilesPage({
    super.key,
    required this.onOpenSaveSlot,
  });

  final ValueChanged<SaveSlotInfo> onOpenSaveSlot;

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        AppTopBar(
          sectionTitle: AppStrings.screenProfilesTitle,
          trailing: BlocBuilder<SetupCubit, SetupState>(
            buildWhen: (prev, curr) =>
                prev.stats?.totalItems != curr.stats?.totalItems,
            builder: (_, setupState) {
              final count = setupState.stats?.totalItems ?? 0;
              return CadBadge(
                label: count > 0
                    ? '${AppStrings.formatCount(count)} catalog items · Ready'
                    : AppStrings.runtimeBadge,
                tone: count > 0 ? CadBadgeTone.neutral : CadBadgeTone.warning,
                monospace: true,
              );
            },
          ),
        ),
        Expanded(
          child: BlocConsumer<ProfileCubit, ProfileState>(
            listenWhen: (prev, curr) =>
                prev.lastRestore != curr.lastRestore ||
                (prev.errorMessage != curr.errorMessage &&
                    curr.errorMessage != null),
            listener: (context, state) {
              if (state.lastRestore != null) {
                ScaffoldMessenger.of(context).showSnackBar(
                  const SnackBar(
                    content: Text(AppStrings.backupsRestoredToast),
                  ),
                );
              } else if (state.errorMessage != null) {
                ScaffoldMessenger.of(context).showSnackBar(
                  SnackBar(content: Text(state.errorMessage!)),
                );
              }
            },
            builder: (context, state) {
              final cubit = context.read<ProfileCubit>();
              return Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  ProfileListColumn(
                    profiles: state.profiles,
                    selectedProfile: state.selectedProfile,
                    hasCloudWarning: state.hasSteamCloudWarning,
                    isLoading: state.status == ProfileStatus.loadingProfiles,
                    onSelectProfile: cubit.selectProfile,
                    onRefresh: () => cubit.loadProfiles(docsDir: state.docsDir),
                  ),
                  Expanded(
                    child: SaveSlotsColumn(
                      profile: state.selectedProfile,
                      slots: state.slots,
                      selectedSlot: state.selectedSlot,
                      isLoading: state.status == ProfileStatus.loadingSlots,
                      onSelectSlot: cubit.selectSlot,
                      onOpenSave: (slot) {
                        cubit.selectSlot(slot);
                        onOpenSaveSlot(slot);
                      },
                    ),
                  ),
                  BackupHistoryColumn(
                    selectedSlot: state.selectedSlot,
                    backups: state.backups,
                    isManaging: state.status == ProfileStatus.managingBackup,
                    onCreateBackup: () async {
                      await cubit.createManualBackup();
                      if (context.mounted && state.errorMessage == null) {
                        ScaffoldMessenger.of(context).showSnackBar(
                          const SnackBar(
                            content: Text(AppStrings.backupsCreatedToast),
                          ),
                        );
                      }
                    },
                    onRestoreBackup: cubit.restoreBackup,
                  ),
                ],
              );
            },
          ),
        ),
      ],
    );
  }
}
