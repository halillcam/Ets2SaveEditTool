import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';
import '../../data/profile_models.dart';

/// Right panel displaying timestamped backup snapshots, manual backup, and restore.
class BackupHistoryColumn extends StatelessWidget {
  const BackupHistoryColumn({
    super.key,
    required this.selectedSlot,
    required this.backups,
    required this.isManaging,
    required this.onCreateBackup,
    required this.onRestoreBackup,
  });

  final SaveSlotInfo? selectedSlot;
  final List<BackupEntry> backups;
  final bool isManaging;
  final VoidCallback onCreateBackup;
  final ValueChanged<BackupEntry> onRestoreBackup;

  Future<void> _confirmRestore(
    BuildContext context,
    BackupEntry entry,
  ) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: const Row(
          children: [
            Icon(Icons.history, color: AppColors.warning),
            SizedBox(width: AppSpacing.sm),
            Expanded(
              child: Text(
                AppStrings.backupsRestoreTitle,
                style: AppTypography.headlineMd,
              ),
            ),
          ],
        ),
        content: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: AppSizes.statusMaxWidth),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text(
                AppStrings.backupsRestoreWarning,
                style: AppTypography.bodyMd,
              ),
              const SizedBox(height: AppSpacing.md),
              CadCard(
                padding: AppPadding.sm,
                color: AppColors.surfaceContainerLowest,
                child: Text(
                  '${AppStrings.formatUnixTime(entry.createdAtUnixSecs)} · ${entry.reason} · ${AppStrings.formatBytes(entry.totalBytes)}',
                  style: AppTypography.monoSm,
                ),
              ),
            ],
          ),
        ),
        actions: [
          CadSecondaryButton(
            label: AppStrings.actionCancel,
            onPressed: () => Navigator.of(dialogContext).pop(false),
          ),
          CadPrimaryButton(
            label: AppStrings.backupsRestore,
            onPressed: () => Navigator.of(dialogContext).pop(true),
          ),
        ],
      ),
    );
    if (confirmed == true) {
      onRestoreBackup(entry);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Container(
      width: AppSizes.profileRightColumnWidth,
      padding: AppPadding.lg,
      color: AppColors.surfaceContainerLow,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Text(
                      AppStrings.backupsHeading,
                      style: AppTypography.headlineMd,
                    ),
                    const SizedBox(height: AppSpacing.xxs),
                    Text(
                      selectedSlot != null
                          ? 'Slot: ${selectedSlot!.displayName}'
                          : 'No slot selected',
                      style: AppTypography.monoSm,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ],
                ),
              ),
              const SizedBox(width: AppSpacing.sm),
              CadSecondaryButton(
                label: AppStrings.backupsCreate,
                icon: Icons.add_circle_outline,
                padding: AppPadding.buttonCompact,
                onPressed: selectedSlot != null && !isManaging
                    ? onCreateBackup
                    : null,
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.lg),
          Expanded(
            child: selectedSlot == null
                ? const Center(
                    child: Text(
                      AppStrings.backupsSelectSlot,
                      style: AppTypography.bodySm,
                      textAlign: TextAlign.center,
                    ),
                  )
                : isManaging && backups.isEmpty
                    ? const Center(
                        child: CircularProgressIndicator(
                          strokeWidth: AppSizes.loadingStrokeWidth,
                          color: AppColors.primaryContainer,
                        ),
                      )
                    : backups.isEmpty
                        ? const Center(
                            child: Text(
                              AppStrings.backupsEmpty,
                              style: AppTypography.bodySm,
                              textAlign: TextAlign.center,
                            ),
                          )
                        : ListView.separated(
                            itemCount: backups.length,
                            separatorBuilder: (_, _) =>
                                const SizedBox(height: AppSpacing.sm),
                            itemBuilder: (context, index) {
                              final entry = backups[index];
                              return _BackupItemCard(
                                entry: entry,
                                disabled: isManaging,
                                onRestore: () => _confirmRestore(context, entry),
                              );
                            },
                          ),
          ),
        ],
      ),
    );
  }
}

class _BackupItemCard extends StatelessWidget {
  const _BackupItemCard({
    required this.entry,
    required this.disabled,
    required this.onRestore,
  });

  final BackupEntry entry;
  final bool disabled;
  final VoidCallback onRestore;

  CadBadgeTone _reasonTone(String reason) {
    final lower = reason.toLowerCase();
    if (lower.contains('restore')) {
      return CadBadgeTone.warning;
    }
    if (lower.contains('auto') || lower.contains('save')) {
      return CadBadgeTone.cyan;
    }
    return CadBadgeTone.neutral;
  }

  @override
  Widget build(BuildContext context) {
    return CadCard(
      padding: AppPadding.md,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Text(
                  AppStrings.formatUnixTime(entry.createdAtUnixSecs),
                  style: AppTypography.monoMd,
                ),
              ),
              Text(
                AppStrings.formatBytes(entry.totalBytes),
                style: AppTypography.monoSm,
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.sm),
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Expanded(
                child: Align(
                  alignment: Alignment.centerLeft,
                  child: CadBadge(
                    label: entry.reason.replaceAll('_', ' '),
                    tone: _reasonTone(entry.reason),
                    monospace: true,
                    padding: AppPadding.chipTight,
                  ),
                ),
              ),
              const SizedBox(width: AppSpacing.sm),
              CadSecondaryButton(
                label: AppStrings.backupsRestore,
                icon: Icons.history,
                padding: AppPadding.chip,
                onPressed: disabled ? null : onRestore,
              ),
            ],
          ),
        ],
      ),
    );
  }
}
