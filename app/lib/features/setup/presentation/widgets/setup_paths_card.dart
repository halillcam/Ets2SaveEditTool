import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';
import '../../cubit/setup_state.dart';

/// Displays local ETS2 installation path discovery and optional mods directory controls.
class SetupPathsCard extends StatelessWidget {
  const SetupPathsCard({
    super.key,
    required this.state,
    required this.installController,
    required this.modsController,
    required this.onAutoDetect,
    required this.onApplyDirectory,
  });

  final SetupState state;
  final TextEditingController installController;
  final TextEditingController modsController;
  final VoidCallback onAutoDetect;
  final VoidCallback onApplyDirectory;

  @override
  Widget build(BuildContext context) {
    final install = state.installation;
    final isBusy =
        state.status == SetupStatus.detecting ||
        state.status == SetupStatus.indexing;

    return CadCard(
      padding: AppPadding.lg,
      radius: AppSizes.radiusMd,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              const Icon(
                Icons.storage,
                size: AppSizes.iconMd,
                color: AppColors.primaryContainer,
              ),
              const SizedBox(width: AppSpacing.sm),
              const Expanded(
                child: Text(
                  AppStrings.setupInstallTitle,
                  style: AppTypography.titleMd,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              const SizedBox(width: AppSpacing.sm),
              if (install != null && install.isValid)
                CadBadge(
                  label: install.detectedVia == 'manual'
                      ? 'Valid Directory'
                      : 'Auto-Detected',
                  tone: CadBadgeTone.success,
                )
              else if (state.status == SetupStatus.detecting)
                const CadBadge(
                  label: AppStrings.setupDetecting,
                  tone: CadBadgeTone.cyan,
                ),
            ],
          ),
          const SizedBox(height: AppSpacing.md),
          Row(
            children: [
              Expanded(
                child: TextField(
                  controller: installController,
                  style: AppTypography.monoMd,
                  enabled: !isBusy,
                  decoration: cadInputDecoration(
                    hintText: AppStrings.setupFolderHint,
                  ),
                  onSubmitted: (_) => onApplyDirectory(),
                ),
              ),
              const SizedBox(width: AppSpacing.sm),
              CadSecondaryButton(
                label: AppStrings.setupChangeFolder,
                icon: Icons.folder_open,
                onPressed: isBusy ? null : onApplyDirectory,
              ),
              const SizedBox(width: AppSpacing.xs),
              CadIconButton(
                icon: Icons.my_location,
                tooltip: AppStrings.setupAutoDetect,
                onPressed: isBusy ? null : onAutoDetect,
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.md),
          const Divider(),
          const SizedBox(height: AppSpacing.md),
          Row(
            children: [
              const Expanded(
                child: Text(
                  AppStrings.setupModsTitle,
                  style: AppTypography.titleSm,
                ),
              ),
              Text(
                install != null
                    ? '${install.modCount} mod packages'
                    : 'Optional',
                style: AppTypography.monoSm,
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.sm),
          Row(
            children: [
              Expanded(
                child: TextField(
                  controller: modsController,
                  style: AppTypography.monoMd.copyWith(
                    color: AppColors.onSurfaceVariant,
                  ),
                  enabled: !isBusy,
                  decoration: cadInputDecoration(
                    hintText: AppStrings.setupModsHint,
                  ),
                  onSubmitted: (_) => onApplyDirectory(),
                ),
              ),
              const SizedBox(width: AppSpacing.sm),
              CadSecondaryButton(
                label: AppStrings.setupModsApply,
                onPressed: isBusy ? null : onApplyDirectory,
              ),
            ],
          ),
          if (state.errorMessage != null) ...[
            const SizedBox(height: AppSpacing.md),
            CadCard(
              padding: AppPadding.sm,
              color: AppColors.errorContainer,
              borderColor: AppColors.error,
              child: Row(
                children: [
                  const Icon(
                    Icons.error_outline,
                    size: AppSizes.iconSm,
                    color: AppColors.onErrorContainer,
                  ),
                  const SizedBox(width: AppSpacing.sm),
                  Expanded(
                    child: Text(
                      state.errorMessage!,
                      style: AppTypography.bodySm.copyWith(
                        color: AppColors.onErrorContainer,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ],
        ],
      ),
    );
  }
}
