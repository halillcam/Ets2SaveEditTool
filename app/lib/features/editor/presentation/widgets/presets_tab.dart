import 'package:flutter/material.dart';

import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../catalog/data/catalog_models.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';

/// Presets tab listing reusable JSON hybrid / OEM combinations.
class PresetsTab extends StatelessWidget {
  const PresetsTab({
    super.key,
    required this.presets,
    required this.onApplyPreset,
  });

  final List<HybridPreset> presets;
  final ValueChanged<HybridPreset> onApplyPreset;

  @override
  Widget build(BuildContext context) {
    if (presets.isEmpty) {
      return const Center(
        child: Padding(
          padding: AppPadding.lg,
          child: Text(
            AppStrings.editorNoPresets,
            style: AppTypography.bodySm,
            textAlign: TextAlign.center,
          ),
        ),
      );
    }

    return ListView.separated(
      padding: AppPadding.md,
      itemCount: presets.length,
      separatorBuilder: (_, _) => const SizedBox(height: AppSpacing.sm),
      itemBuilder: (context, index) {
        final preset = presets[index];
        return CadCard(
          padding: AppPadding.md,
          radius: AppSizes.radiusSm,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(
                      preset.name,
                      style: AppTypography.titleSm,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  const SizedBox(width: AppSpacing.xs),
                  CadBadge(
                    label: preset.truckersmpCompatible
                        ? AppStrings.editorPresetTmpSafe
                        : AppStrings.editorPresetHybrid,
                    tone: preset.truckersmpCompatible
                        ? CadBadgeTone.success
                        : CadBadgeTone.warning,
                    monospace: true,
                    padding: AppPadding.chipTight,
                  ),
                ],
              ),
              const SizedBox(height: AppSpacing.xs),
              Text(
                '${preset.parts.length} parts · ${preset.targetBrand}',
                style: AppTypography.monoSm,
              ),
              if (preset.description.isNotEmpty) ...[
                const SizedBox(height: AppSpacing.xs),
                Text(
                  preset.description,
                  style: AppTypography.bodySm,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                ),
              ],
              const SizedBox(height: AppSpacing.sm),
              CadSecondaryButton(
                label: AppStrings.editorApplyPreset,
                icon: Icons.play_arrow,
                padding: AppPadding.buttonCompact,
                onPressed: () => onApplyPreset(preset),
              ),
            ],
          ),
        );
      },
    );
  }
}
