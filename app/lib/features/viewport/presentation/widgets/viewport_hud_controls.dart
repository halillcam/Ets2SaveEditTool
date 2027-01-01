import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../data/viewport_repository.dart';

/// Compact floating telemetry badge designed for the CAD Studio 3D viewport.
class ViewportTelemetryPill extends StatelessWidget {
  const ViewportTelemetryPill({
    super.key,
    required this.fps,
    this.gpuBytes,
    this.partCount,
  });

  final double fps;
  final int? gpuBytes;
  final int? partCount;

  @override
  Widget build(BuildContext context) {
    final mainText = AppStrings.formatTelemetryPill(fps, gpuBytes);
    final label = partCount != null && partCount! > 0
        ? '$mainText · $partCount parts'
        : mainText;

    return Container(
      padding: AppPadding.hudPill,
      decoration: BoxDecoration(
        color: AppColors.surfaceOverlay,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        border: Border.all(
          color: AppColors.outlineVariant,
          width: AppSizes.borderWidth,
        ),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Container(
            width: AppSizes.statusDotSize,
            height: AppSizes.statusDotSize,
            decoration: const BoxDecoration(
              color: AppColors.success,
              shape: BoxShape.circle,
            ),
          ),
          const SizedBox(width: AppSpacing.sm),
          Text(
            label,
            style: AppTypography.monoSm.copyWith(color: AppColors.onSurface),
          ),
        ],
      ),
    );
  }
}

/// Top-right floating viewport controls for Exterior/Interior, Slot Pins, and Locators.
class ViewportModeBar extends StatelessWidget {
  const ViewportModeBar({
    super.key,
    required this.cameraMode,
    required this.showSlotPins,
    required this.showLocators,
    required this.onSelectMode,
    required this.onToggleSlotPins,
    required this.onToggleLocators,
  });

  final ViewportCameraMode cameraMode;
  final bool showSlotPins;
  final bool showLocators;
  final ValueChanged<ViewportCameraMode> onSelectMode;
  final VoidCallback onToggleSlotPins;
  final VoidCallback onToggleLocators;

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Container(
          padding: AppPadding.xs,
          decoration: BoxDecoration(
            color: AppColors.surfaceOverlay,
            borderRadius: BorderRadius.circular(AppSizes.radiusSm),
            border: Border.all(
              color: AppColors.outlineVariant,
              width: AppSizes.borderWidth,
            ),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              _HudToggleButton(
                label: AppStrings.modeExterior,
                selected: cameraMode == ViewportCameraMode.exterior,
                onTap: () => onSelectMode(ViewportCameraMode.exterior),
              ),
              const SizedBox(width: AppSpacing.xs),
              _HudToggleButton(
                label: AppStrings.modeInterior,
                selected: cameraMode == ViewportCameraMode.interior,
                onTap: () => onSelectMode(ViewportCameraMode.interior),
              ),
            ],
          ),
        ),
        const SizedBox(width: AppSpacing.sm),
        _HudChipToggle(
          icon: Icons.adjust,
          label: AppStrings.toggleSlotPins,
          active: showSlotPins,
          onTap: onToggleSlotPins,
        ),
        const SizedBox(width: AppSpacing.xs),
        _HudChipToggle(
          icon: Icons.my_location,
          label: AppStrings.toggleLocators,
          active: showLocators,
          onTap: onToggleLocators,
        ),
      ],
    );
  }
}

/// Bottom-center floating camera preset switcher + Slot Pins quick toggle + Reset.
class ViewportPresetBar extends StatelessWidget {
  const ViewportPresetBar({
    super.key,
    required this.activePreset,
    required this.cameraMode,
    required this.showSlotPins,
    required this.onSelectPreset,
    required this.onToggleSlotPins,
    required this.onResetCamera,
  });

  final ViewportCameraPreset activePreset;
  final ViewportCameraMode cameraMode;
  final bool showSlotPins;
  final ValueChanged<ViewportCameraPreset> onSelectPreset;
  final VoidCallback onToggleSlotPins;
  final VoidCallback onResetCamera;

  @override
  Widget build(BuildContext context) {
    final isExterior = cameraMode == ViewportCameraMode.exterior;

    return Container(
      padding: AppPadding.xs,
      decoration: BoxDecoration(
        color: AppColors.surfaceOverlay,
        borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
        border: Border.all(
          color: AppColors.outlineVariant,
          width: AppSizes.borderWidth,
        ),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          _PresetButton(
            label: AppStrings.presetFront,
            selected: isExterior && activePreset == ViewportCameraPreset.front,
            onTap: () => onSelectPreset(ViewportCameraPreset.front),
          ),
          _PresetButton(
            label: AppStrings.presetRear,
            selected: isExterior && activePreset == ViewportCameraPreset.rear,
            onTap: () => onSelectPreset(ViewportCameraPreset.rear),
          ),
          _PresetButton(
            label: AppStrings.presetLeft,
            selected: isExterior && activePreset == ViewportCameraPreset.left,
            onTap: () => onSelectPreset(ViewportCameraPreset.left),
          ),
          _PresetButton(
            label: AppStrings.presetRight,
            selected: isExterior && activePreset == ViewportCameraPreset.right,
            onTap: () => onSelectPreset(ViewportCameraPreset.right),
          ),
          _PresetButton(
            label: AppStrings.presetTop,
            selected: isExterior && activePreset == ViewportCameraPreset.top,
            onTap: () => onSelectPreset(ViewportCameraPreset.top),
          ),
          _PresetButton(
            label: AppStrings.presetIsometric,
            selected:
                isExterior && activePreset == ViewportCameraPreset.isometric,
            onTap: () => onSelectPreset(ViewportCameraPreset.isometric),
          ),
          Container(
            width: AppSizes.borderWidth,
            height: AppSizes.dividerHeight,
            margin: AppPadding.horizontalXs,
            color: AppColors.outlineVariant,
          ),
          _HudActionButton(
            icon: Icons.adjust,
            label: AppStrings.toggleSlotPins,
            highlighted: showSlotPins,
            onTap: onToggleSlotPins,
          ),
          _HudActionButton(
            icon: Icons.center_focus_strong,
            label: AppStrings.actionResetCamera,
            onTap: onResetCamera,
          ),
        ],
      ),
    );
  }
}

class _HudToggleButton extends StatelessWidget {
  const _HudToggleButton({
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final String label;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: selected
          ? AppColors.surfaceContainerHigh
          : AppColors.transparent,
      borderRadius: BorderRadius.circular(AppSizes.radiusSm),
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        child: Padding(
          padding: AppPadding.chip,
          child: Text(
            label,
            style: AppTypography.labelSm.copyWith(
              color: selected
                  ? AppColors.onSurface
                  : AppColors.onSurfaceVariant,
            ),
          ),
        ),
      ),
    );
  }
}

class _HudChipToggle extends StatelessWidget {
  const _HudChipToggle({
    required this.icon,
    required this.label,
    required this.active,
    required this.onTap,
  });

  final IconData icon;
  final String label;
  final bool active;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final fg = active ? AppColors.tertiary : AppColors.onSurfaceVariant;
    final border = active ? AppColors.tertiary : AppColors.outlineVariant;

    return Material(
      color: AppColors.surfaceOverlay,
      borderRadius: BorderRadius.circular(AppSizes.radiusSm),
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        child: Container(
          padding: AppPadding.hudPill,
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(AppSizes.radiusSm),
            border: Border.all(
              color: border,
              width: AppSizes.borderWidth,
            ),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(icon, size: AppSizes.iconXs, color: fg),
              const SizedBox(width: AppSpacing.xs),
              Text(
                label,
                style: AppTypography.labelSm.copyWith(color: fg),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _PresetButton extends StatelessWidget {
  const _PresetButton({
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final String label;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: selected ? AppColors.primaryContainer : AppColors.transparent,
      borderRadius: BorderRadius.circular(AppSizes.radiusSm),
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        child: Padding(
          padding: AppPadding.chip,
          child: Text(
            label,
            style: AppTypography.monoSm.copyWith(
              color: selected
                  ? AppColors.onPrimaryContainer
                  : AppColors.onSurfaceVariant,
            ),
          ),
        ),
      ),
    );
  }
}

class _HudActionButton extends StatelessWidget {
  const _HudActionButton({
    required this.icon,
    required this.label,
    this.highlighted = false,
    required this.onTap,
  });

  final IconData icon;
  final String label;
  final bool highlighted;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final fg = highlighted ? AppColors.tertiary : AppColors.onSurfaceVariant;
    return Material(
      color: AppColors.transparent,
      borderRadius: BorderRadius.circular(AppSizes.radiusSm),
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        child: Padding(
          padding: AppPadding.chip,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(icon, size: AppSizes.iconXs, color: fg),
              const SizedBox(width: AppSpacing.xs),
              Text(
                label,
                style: AppTypography.labelSm.copyWith(color: fg),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
