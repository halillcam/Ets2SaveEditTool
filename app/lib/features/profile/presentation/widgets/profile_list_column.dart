import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';
import '../../data/profile_models.dart';

/// Left column showing discovered local/Steam Cloud profiles and the Cloud warning banner.
class ProfileListColumn extends StatelessWidget {
  const ProfileListColumn({
    super.key,
    required this.profiles,
    required this.selectedProfile,
    required this.hasCloudWarning,
    required this.isLoading,
    required this.onSelectProfile,
    required this.onRefresh,
  });

  final List<ProfileInfo> profiles;
  final ProfileInfo? selectedProfile;
  final bool hasCloudWarning;
  final bool isLoading;
  final ValueChanged<ProfileInfo> onSelectProfile;
  final VoidCallback onRefresh;

  void _showCloudGuideDialog(BuildContext context) {
    showDialog<void>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: const Row(
          children: [
            Icon(Icons.cloud_off, color: AppColors.warning),
            SizedBox(width: AppSpacing.sm),
            Expanded(
              child: Text(
                AppStrings.profilesCloudGuideTitle,
                style: AppTypography.headlineMd,
              ),
            ),
          ],
        ),
        content: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: AppSizes.statusMaxWidth),
          child: const Text(
            AppStrings.profilesCloudGuideBody,
            style: AppTypography.bodyMd,
          ),
        ),
        actions: [
          CadPrimaryButton(
            label: AppStrings.actionClose,
            onPressed: () => Navigator.of(dialogContext).pop(),
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final anyCloudProfile = profiles.any((p) => p.steamCloud.isCloudProfile);
    final showBanner = hasCloudWarning || anyCloudProfile;

    return Container(
      width: AppSizes.profileLeftColumnWidth,
      padding: AppPadding.lg,
      decoration: const BoxDecoration(
        color: AppColors.surfaceContainerLow,
        border: Border(
          right: BorderSide(
            color: AppColors.outlineVariant,
            width: AppSizes.borderWidth,
          ),
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              const Expanded(
                child: Text(
                  AppStrings.profilesHeading,
                  style: AppTypography.headlineMd,
                ),
              ),
              Text(
                AppStrings.formatFoundCount(profiles.length),
                style: AppTypography.monoSm,
              ),
              const SizedBox(width: AppSpacing.xs),
              CadIconButton(
                icon: Icons.refresh,
                tooltip: AppStrings.actionRefresh,
                onPressed: isLoading ? null : onRefresh,
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.md),
          Expanded(
            child: isLoading && profiles.isEmpty
                ? const Center(
                    child: CircularProgressIndicator(
                      strokeWidth: AppSizes.loadingStrokeWidth,
                      color: AppColors.primaryContainer,
                    ),
                  )
                : profiles.isEmpty
                    ? const Center(
                        child: Text(
                          AppStrings.profilesEmpty,
                          style: AppTypography.bodySm,
                          textAlign: TextAlign.center,
                        ),
                      )
                    : ListView.separated(
                        itemCount: profiles.length,
                        separatorBuilder: (_, _) =>
                            const SizedBox(height: AppSpacing.sm),
                        itemBuilder: (context, index) {
                          final profile = profiles[index];
                          return _ProfileTile(
                            profile: profile,
                            selected: selectedProfile?.id == profile.id,
                            onTap: () => onSelectProfile(profile),
                          );
                        },
                      ),
          ),
          if (showBanner) ...[
            const SizedBox(height: AppSpacing.md),
            _SteamCloudWarningBanner(
              selectedWarning: selectedProfile?.steamCloud.warningMessage,
              onShowGuide: () => _showCloudGuideDialog(context),
            ),
          ],
        ],
      ),
    );
  }
}

class _ProfileTile extends StatelessWidget {
  const _ProfileTile({
    required this.profile,
    required this.selected,
    required this.onTap,
  });

  final ProfileInfo profile;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final isCloud = profile.steamCloud.isCloudProfile;
    final borderColor = selected
        ? AppColors.primaryContainer
        : isCloud
            ? AppColors.warning
            : AppColors.outlineVariant;
    final shortId = profile.id.length > 12
        ? profile.id.substring(0, 12)
        : profile.id;

    return Material(
      color: selected
          ? AppColors.surfaceContainerHigh
          : AppColors.surfaceContainer,
      borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
        hoverColor: AppColors.surfaceContainerHighest,
        child: Container(
          padding: AppPadding.md,
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
            border: Border.all(
              color: borderColor,
              width: AppSizes.borderWidth,
            ),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(
                      profile.displayName,
                      style: AppTypography.titleSm,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  const SizedBox(width: AppSpacing.xs),
                  CadBadge(
                    label: isCloud
                        ? AppStrings.profilesCloudBadge
                        : AppStrings.profilesLocalBadge,
                    tone: isCloud ? CadBadgeTone.warning : CadBadgeTone.success,
                    padding: AppPadding.chipTight,
                  ),
                ],
              ),
              const SizedBox(height: AppSpacing.xs),
              Text(
                isCloud
                    ? 'Remote synced · Read-only risk'
                    : 'ID: $shortId · ${AppStrings.formatSaveSlotCount(profile.saveCount)}',
                style: AppTypography.monoSm,
                overflow: TextOverflow.ellipsis,
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _SteamCloudWarningBanner extends StatelessWidget {
  const _SteamCloudWarningBanner({
    this.selectedWarning,
    required this.onShowGuide,
  });

  final String? selectedWarning;
  final VoidCallback onShowGuide;

  @override
  Widget build(BuildContext context) {
    return CadCard(
      padding: AppPadding.md,
      color: AppColors.warningContainer,
      borderColor: AppColors.warning,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              const Icon(
                Icons.cloud_outlined,
                size: AppSizes.iconMd,
                color: AppColors.onWarningContainer,
              ),
              const SizedBox(width: AppSpacing.sm),
              Expanded(
                child: Text(
                  AppStrings.profilesCloudTitle,
                  style: AppTypography.titleSm.copyWith(
                    color: AppColors.onWarningContainer,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.sm),
          Text(
            selectedWarning ?? AppStrings.profilesCloudBody,
            style: AppTypography.bodySm.copyWith(
              color: AppColors.onWarningContainer,
            ),
          ),
          const SizedBox(height: AppSpacing.sm),
          Material(
            color: AppColors.surfaceContainerLowest,
            borderRadius: BorderRadius.circular(AppSizes.radiusSm),
            child: InkWell(
              onTap: onShowGuide,
              borderRadius: BorderRadius.circular(AppSizes.radiusSm),
              child: Padding(
                padding: AppPadding.chip,
                child: Text(
                  AppStrings.profilesCloudAction,
                  style: AppTypography.labelSm.copyWith(
                    color: AppColors.warning,
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
