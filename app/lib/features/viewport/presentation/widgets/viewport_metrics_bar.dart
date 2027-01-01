import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../data/viewport_repository.dart';

/// Compact telemetry strip shown at the top of the technical PoC viewport.
class ViewportMetricsBar extends StatelessWidget {
  const ViewportMetricsBar({
    super.key,
    required this.textureId,
    required this.metrics,
    this.sceneStats,
    required this.onResetCamera,
  });

  final int? textureId;
  final ViewportMetrics? metrics;
  final ViewportSceneStats? sceneStats;
  final VoidCallback onResetCamera;

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;

    return Container(
      padding: AppPadding.hudBar,
      decoration: BoxDecoration(
        color: AppColors.surfaceOverlay,
        borderRadius: BorderRadius.circular(AppSizes.radiusMd),
        border: Border.all(
          color: AppColors.border,
          width: AppSizes.borderWidth,
        ),
      ),
      child: Wrap(
        spacing: AppSpacing.md,
        runSpacing: AppSpacing.xs,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          _MetricTag(
            label: AppStrings.viewportBadge,
            color: AppColors.accent,
            textTheme: textTheme,
          ),
          if (textureId != null)
            _MetricTag(
              label: AppStrings.formatTextureId(textureId!),
              color: AppColors.textSecondary,
              textTheme: textTheme,
            ),
          if (metrics != null) ...[
            _MetricTag(
              label: AppStrings.formatFps(metrics!.fps),
              color: AppColors.success,
              textTheme: textTheme,
            ),
            _MetricTag(
              label: AppStrings.formatFrameTime(metrics!.frameTimeMs),
              color: AppColors.textSecondary,
              textTheme: textTheme,
            ),
            _MetricTag(
              label: AppStrings.formatResolution(
                metrics!.width,
                metrics!.height,
              ),
              color: AppColors.textSecondary,
              textTheme: textTheme,
            ),
            _MetricTag(
              label: metrics!.adapterName,
              color: AppColors.textMuted,
              textTheme: textTheme,
            ),
          ],
          if (sceneStats != null) ...[
            _MetricTag(
              label: AppStrings.formatSceneCounts(
                sceneStats!.partCount,
                sceneStats!.drawCallCount,
                sceneStats!.locatorCount,
              ),
              color: AppColors.textPrimary,
              textTheme: textTheme,
            ),
            _MetricTag(
              label: AppStrings.formatCacheMemory(
                sceneStats!.totalGpuBytes,
                sceneStats!.cpuCacheBytes,
              ),
              color: AppColors.textSecondary,
              textTheme: textTheme,
            ),
          ],
          TextButton.icon(
            onPressed: onResetCamera,
            style: TextButton.styleFrom(
              foregroundColor: AppColors.textPrimary,
              padding: AppPadding.chip,
              minimumSize: Size.zero,
              tapTargetSize: MaterialTapTargetSize.shrinkWrap,
            ),
            icon: const Icon(
              Icons.center_focus_strong,
              size: AppSizes.iconSm,
            ),
            label: const Text(AppStrings.actionResetCamera),
          ),
        ],
      ),
    );
  }
}

class _MetricTag extends StatelessWidget {
  const _MetricTag({
    required this.label,
    required this.color,
    required this.textTheme,
  });

  final String label;
  final Color color;
  final TextTheme textTheme;

  @override
  Widget build(BuildContext context) {
    return Text(
      label,
      style: textTheme.labelMedium?.copyWith(color: color),
    );
  }
}
