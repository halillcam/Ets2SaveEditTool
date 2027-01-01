import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';
import '../../cubit/setup_state.dart';

/// Right-hand card reporting SQLite catalog status, breakdown, progress, and CTAs.
class SetupCacheStatusCard extends StatelessWidget {
  const SetupCacheStatusCard({
    super.key,
    required this.state,
    required this.onStartIndexing,
    required this.onRebuildIndex,
    required this.onCancelIndexing,
    required this.onContinue,
  });

  final SetupState state;
  final VoidCallback onStartIndexing;
  final VoidCallback onRebuildIndex;
  final VoidCallback onCancelIndexing;
  final VoidCallback onContinue;

  @override
  Widget build(BuildContext context) {
    final install = state.installation;
    final stats = state.stats;
    final cache = state.cacheStatus;
    final progress = state.progress;
    final isIndexing = state.status == SetupStatus.indexing;
    final isReady = state.status == SetupStatus.completed || stats != null;
    final canIndex = install != null && install.isValid && !isIndexing;

    final archiveCount = stats?.archivesIndexed ?? install?.archives.length ?? 0;
    final dlcCount = stats?.dlcCount ?? install?.dlcCount ?? 0;
    final totalItems = stats?.totalItems ?? cache?.totalItems ?? 0;
    final dbSizeBytes = stats?.dbSizeBytes ?? cache?.dbSizeBytes ?? 0;
    final fraction = isIndexing
        ? (progress?.fraction ?? 0.0)
        : (isReady ? 1.0 : 0.0);

    final statusBadgeLabel = isIndexing
        ? AppStrings.setupIndexing
        : (cache?.isValid == true || isReady)
            ? AppStrings.setupCacheHit
            : AppStrings.setupCacheMissing;
    final statusTone = isIndexing
        ? CadBadgeTone.cyan
        : (cache?.isValid == true || isReady)
            ? CadBadgeTone.success
            : CadBadgeTone.warning;

    return CadCard(
      padding: AppPadding.xl,
      radius: AppSizes.radiusMd,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      AppStrings.setupCacheEyebrow,
                      style: AppTypography.monoSm.copyWith(
                        color: AppColors.tertiary,
                      ),
                    ),
                    const SizedBox(height: AppSpacing.xs),
                    const Text(
                      AppStrings.setupCacheTitle,
                      style: AppTypography.headlineMd,
                    ),
                  ],
                ),
              ),
              CadBadge(
                label: statusBadgeLabel,
                tone: statusTone,
                monospace: true,
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.lg),
          Row(
            children: [
              Expanded(
                child: _MetricTile(
                  label: AppStrings.setupMetricArchives,
                  value: AppStrings.formatCount(archiveCount),
                  detail: '$dlcCount DLCs + Base',
                  valueColor: AppColors.onSurface,
                ),
              ),
              const SizedBox(width: AppSpacing.md),
              Expanded(
                child: _MetricTile(
                  label: AppStrings.setupMetricCatalog,
                  value: AppStrings.formatCount(totalItems),
                  detail: dbSizeBytes > 0
                      ? 'SQLite v3 · ${AppStrings.formatBytes(dbSizeBytes)}'
                      : AppStrings.setupNoInstall,
                  valueColor: AppColors.primaryContainer,
                ),
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.lg),
          const Divider(),
          const SizedBox(height: AppSpacing.md),
          _BreakdownRow(
            label: AppStrings.setupBreakdownTrucks,
            count: stats?.truckParts ?? 0,
          ),
          const SizedBox(height: AppSpacing.sm),
          _BreakdownRow(
            label: AppStrings.setupBreakdownTrailers,
            count: (stats?.trailerParts ?? 0) + (stats?.wheelParts ?? 0),
          ),
          const SizedBox(height: AppSpacing.sm),
          _BreakdownRow(
            label: AppStrings.setupBreakdownPaints,
            count: (stats?.paintJobs ?? 0) + (stats?.companyPaintJobs ?? 0),
          ),
          const SizedBox(height: AppSpacing.lg),
          const Divider(),
          const SizedBox(height: AppSpacing.md),
          Row(
            children: [
              const Expanded(
                child: Text(
                  AppStrings.setupVerificationLabel,
                  style: AppTypography.labelSm,
                ),
              ),
              Text(
                isIndexing && progress != null
                    ? '${(fraction * 100).round()}% · ${progress.archivesDone}/${progress.archivesTotal} · ${AppStrings.formatCount(progress.itemsIndexed)}'
                    : isReady
                        ? '100% · ${AppStrings.formatCount(totalItems)}'
                        : '0%',
                style: AppTypography.monoSm.copyWith(
                  color: isReady ? AppColors.success : AppColors.onSurfaceVariant,
                ),
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.sm),
          ClipRRect(
            borderRadius: BorderRadius.circular(AppSizes.radiusFull),
            child: LinearProgressIndicator(
              value: isIndexing && (progress?.archivesTotal ?? 0) == 0
                  ? null
                  : fraction,
              minHeight: AppSizes.progressBarHeight,
              backgroundColor: AppColors.surfaceContainerLowest,
              color: isIndexing
                  ? AppColors.tertiaryContainer
                  : AppColors.success,
            ),
          ),
          if (isIndexing && progress != null && progress.currentArchive.isNotEmpty) ...[
            const SizedBox(height: AppSpacing.xs),
            Text(
              '${progress.stage}: ${progress.currentArchive}',
              style: AppTypography.monoSm,
              overflow: TextOverflow.ellipsis,
            ),
          ],
          const SizedBox(height: AppSpacing.lg),
          Row(
            children: [
              if (isIndexing)
                CadSecondaryButton(
                  label: AppStrings.setupCancelIndex,
                  icon: Icons.close,
                  danger: true,
                  onPressed: onCancelIndexing,
                )
              else
                CadSecondaryButton(
                  label: isReady
                      ? AppStrings.setupRebuildIndex
                      : AppStrings.setupBuildIndex,
                  icon: Icons.refresh,
                  onPressed: canIndex
                      ? (isReady ? onRebuildIndex : onStartIndexing)
                      : null,
                ),
              const SizedBox(width: AppSpacing.md),
              Expanded(
                child: CadPrimaryButton(
                  label: AppStrings.setupContinueProfiles,
                  trailingIcon: Icons.arrow_forward,
                  expanded: true,
                  onPressed: onContinue,
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _MetricTile extends StatelessWidget {
  const _MetricTile({
    required this.label,
    required this.value,
    required this.detail,
    required this.valueColor,
  });

  final String label;
  final String value;
  final String detail;
  final Color valueColor;

  @override
  Widget build(BuildContext context) {
    return CadCard(
      padding: AppPadding.md,
      color: AppColors.surfaceContainerLow,
      radius: AppSizes.radiusSm,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(label, style: AppTypography.bodySm),
          const SizedBox(height: AppSpacing.xs),
          Text(
            value,
            style: AppTypography.displayMd.copyWith(
              color: valueColor,
              fontFamily: AppTypography.monoFamily,
              fontFamilyFallback: AppTypography.monoFallback,
              fontFeatures: AppTypography.tabular,
            ),
          ),
          const SizedBox(height: AppSpacing.xs),
          Text(
            detail,
            style: AppTypography.monoSm,
            overflow: TextOverflow.ellipsis,
          ),
        ],
      ),
    );
  }
}

class _BreakdownRow extends StatelessWidget {
  const _BreakdownRow({
    required this.label,
    required this.count,
  });

  final String label;
  final int count;

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        Expanded(child: Text(label, style: AppTypography.bodySm)),
        Text(AppStrings.formatCount(count), style: AppTypography.monoMd),
      ],
    );
  }
}
