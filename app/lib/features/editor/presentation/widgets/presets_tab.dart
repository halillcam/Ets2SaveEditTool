import 'package:flutter/material.dart';

import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../catalog/data/catalog_models.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';

/// Presets tab listing reusable JSON hybrid / OEM combinations plus Export/Import.
class PresetsTab extends StatelessWidget {
  const PresetsTab({
    super.key,
    required this.presets,
    required this.canExport,
    required this.onApplyPreset,
    required this.onExportCombo,
    required this.onImportCombo,
  });

  final List<HybridPreset> presets;
  final bool canExport;
  final ValueChanged<HybridPreset> onApplyPreset;
  final VoidCallback onExportCombo;
  final VoidCallback onImportCombo;

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        Padding(
          padding: AppPadding.md,
          child: Row(
            children: [
              Expanded(
                child: CadSecondaryButton(
                  label: AppStrings.editorPresetExport,
                  icon: Icons.upload_file,
                  padding: AppPadding.buttonCompact,
                  onPressed: canExport ? onExportCombo : null,
                ),
              ),
              const SizedBox(width: AppSpacing.xs),
              Expanded(
                child: CadPrimaryButton(
                  label: AppStrings.editorPresetImport,
                  icon: Icons.download,
                  padding: AppPadding.buttonCompact,
                  onPressed: canExport ? onImportCombo : null,
                ),
              ),
            ],
          ),
        ),
        const Divider(),
        Expanded(
          child: presets.isEmpty
              ? const Center(
                  child: Padding(
                    padding: AppPadding.lg,
                    child: Text(
                      AppStrings.editorNoPresets,
                      style: AppTypography.bodySm,
                      textAlign: TextAlign.center,
                    ),
                  ),
                )
              : ListView.separated(
                  padding: AppPadding.md,
                  itemCount: presets.length,
                  separatorBuilder: (_, _) =>
                      const SizedBox(height: AppSpacing.sm),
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
                            '${preset.parts.length} parts · ${AppStrings.formatBrandBadge(preset.targetBrand)}',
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
                ),
        ),
      ],
    );
  }
}
