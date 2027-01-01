import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../data/viewport_repository.dart';

/// Minimal technical PoC toolbar for camera presets, cabin mode, and locator overlay.
class ViewportCameraToolbar extends StatelessWidget {
  const ViewportCameraToolbar({
    super.key,
    required this.activePreset,
    required this.cameraMode,
    required this.showLocators,
    required this.onSelectPreset,
    required this.onToggleCameraMode,
    required this.onToggleLocators,
  });

  final ViewportCameraPreset activePreset;
  final ViewportCameraMode cameraMode;
  final bool showLocators;
  final ValueChanged<ViewportCameraPreset> onSelectPreset;
  final VoidCallback onToggleCameraMode;
  final VoidCallback onToggleLocators;

  @override
  Widget build(BuildContext context) {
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
        spacing: AppSpacing.xs,
        runSpacing: AppSpacing.xs,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          _ToolbarChip(
            label: AppStrings.presetFront,
            selected: activePreset == ViewportCameraPreset.front &&
                cameraMode == ViewportCameraMode.exterior,
            onPressed: () => onSelectPreset(ViewportCameraPreset.front),
          ),
          _ToolbarChip(
            label: AppStrings.presetRear,
            selected: activePreset == ViewportCameraPreset.rear &&
                cameraMode == ViewportCameraMode.exterior,
            onPressed: () => onSelectPreset(ViewportCameraPreset.rear),
          ),
          _ToolbarChip(
            label: AppStrings.presetLeft,
            selected: activePreset == ViewportCameraPreset.left &&
                cameraMode == ViewportCameraMode.exterior,
            onPressed: () => onSelectPreset(ViewportCameraPreset.left),
          ),
          _ToolbarChip(
            label: AppStrings.presetRight,
            selected: activePreset == ViewportCameraPreset.right &&
                cameraMode == ViewportCameraMode.exterior,
            onPressed: () => onSelectPreset(ViewportCameraPreset.right),
          ),
          _ToolbarChip(
            label: AppStrings.presetTop,
            selected: activePreset == ViewportCameraPreset.top &&
                cameraMode == ViewportCameraMode.exterior,
            onPressed: () => onSelectPreset(ViewportCameraPreset.top),
          ),
          _ToolbarChip(
            label: AppStrings.presetIsometric,
            selected: activePreset == ViewportCameraPreset.isometric &&
                cameraMode == ViewportCameraMode.exterior,
            onPressed: () => onSelectPreset(ViewportCameraPreset.isometric),
          ),
          _ToolbarChip(
            label: cameraMode == ViewportCameraMode.interior
                ? AppStrings.modeInterior
                : AppStrings.modeExterior,
            selected: cameraMode == ViewportCameraMode.interior,
            onPressed: onToggleCameraMode,
          ),
          _ToolbarChip(
            label: AppStrings.toggleLocators,
            selected: showLocators,
            onPressed: onToggleLocators,
          ),
        ],
      ),
    );
  }
}

class _ToolbarChip extends StatelessWidget {
  const _ToolbarChip({
    required this.label,
    required this.selected,
    required this.onPressed,
  });

  final String label;
  final bool selected;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    return TextButton(
      onPressed: onPressed,
      style: TextButton.styleFrom(
        foregroundColor:
            selected ? AppColors.textPrimary : AppColors.textSecondary,
        backgroundColor: selected ? AppColors.accent : AppColors.surface,
        padding: AppPadding.chip,
        minimumSize: Size.zero,
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(AppSizes.radiusSm),
          side: BorderSide(
            color: selected ? AppColors.accent : AppColors.border,
            width: AppSizes.borderWidth,
          ),
        ),
      ),
      child: Text(label),
    );
  }
}
