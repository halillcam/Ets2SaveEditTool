import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';
import '../../data/editor_models.dart';

/// Floating confirmation bar shown while a temporary 3D try-on preview is mounted.
class TryOnActionBar extends StatelessWidget {
  const TryOnActionBar({
    super.key,
    required this.preview,
    required this.onReplace,
    required this.onAddAsStackLayer,
    required this.onCancel,
  });

  final TryOnPreview preview;
  final VoidCallback onReplace;
  final VoidCallback onAddAsStackLayer;
  final VoidCallback onCancel;

  @override
  Widget build(BuildContext context) {
    final itemName = AppStrings.formatCatalogName(
      preview.item.name,
      fallbackUnitName: preview.item.unitName,
    );
    final brandBadge = AppStrings.formatBrandBadge(preview.item.brand);

    return ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: AppSizes.tryOnBarMaxWidth),
      child: Container(
        padding: AppPadding.hudBar,
        decoration: BoxDecoration(
          color: AppColors.surfaceOverlay,
          borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
          border: Border.all(
            color: AppColors.primaryContainer,
            width: AppSizes.borderWidthSelected,
          ),
        ),
        child: Wrap(
          spacing: AppSpacing.sm,
          runSpacing: AppSpacing.xs,
          crossAxisAlignment: WrapCrossAlignment.center,
          alignment: WrapAlignment.center,
          children: [
            const Icon(
              Icons.visibility_outlined,
              size: AppSizes.iconSm,
              color: AppColors.primaryContainer,
            ),
            Text(
              '${AppStrings.editorPreviewPrefix}: $itemName',
              style: AppTypography.titleSm.copyWith(
                color: AppColors.onSurface,
              ),
              overflow: TextOverflow.ellipsis,
            ),
            CadBadge(
              label: brandBadge,
              tone: CadBadgeTone.amber,
              monospace: true,
              padding: AppPadding.chipTight,
            ),
            CadBadge(
              label: preview.slotCategory,
              tone: CadBadgeTone.cyan,
              monospace: true,
              padding: AppPadding.chipTight,
            ),
            CadPrimaryButton(
              label: preview.hasExistingInSlot
                  ? AppStrings.editorTryOnReplace
                  : AppStrings.editorTryOnMount,
              icon: Icons.swap_horiz,
              padding: AppPadding.buttonCompact,
              onPressed: onReplace,
            ),
            CadSecondaryButton(
              label: AppStrings.editorTryOnAddLayer,
              icon: Icons.layers_outlined,
              active: true,
              padding: AppPadding.buttonCompact,
              onPressed: onAddAsStackLayer,
            ),
            CadSecondaryButton(
              label: AppStrings.editorTryOnCancel,
              icon: Icons.close,
              danger: true,
              padding: AppPadding.buttonCompact,
              onPressed: onCancel,
            ),
          ],
        ),
      ),
    );
  }
}
