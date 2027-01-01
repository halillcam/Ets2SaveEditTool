import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../garage/data/garage_models.dart';
import '../../../garage/presentation/widgets/vehicle_helpers.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';
import '../../data/editor_models.dart';

/// 48px top action bar for the 3D Vehicle Editor workspace.
class EditorTopBar extends StatelessWidget {
  const EditorTopBar({
    super.key,
    required this.profileName,
    required this.slotName,
    required this.vehicles,
    required this.activeVehicle,
    required this.dirty,
    required this.undoCount,
    required this.canUndo,
    required this.canRedo,
    required this.isSaving,
    required this.isMutating,
    required this.onSelectVehicle,
    required this.onUndo,
    required this.onRedo,
    required this.onOpenSnippetDialog,
    required this.onBackupAndSave,
    this.tmpWarnings = const [],
  });

  final String? profileName;
  final String? slotName;
  final List<VehicleSummary> vehicles;
  final VehicleSummary? activeVehicle;
  final bool dirty;
  final int undoCount;
  final bool canUndo;
  final bool canRedo;
  final bool isSaving;
  final bool isMutating;
  final ValueChanged<VehicleSummary> onSelectVehicle;
  final VoidCallback onUndo;
  final VoidCallback onRedo;
  final VoidCallback onOpenSnippetDialog;
  final VoidCallback onBackupAndSave;
  final List<TruckersMpWarning> tmpWarnings;

  @override
  Widget build(BuildContext context) {
    final hasSession = activeVehicle != null;

    return Container(
      height: AppSizes.topBarHeight,
      padding: AppPadding.topBar,
      decoration: const BoxDecoration(
        color: AppColors.surfaceContainerLow,
        border: Border(
          bottom: BorderSide(
            color: AppColors.outlineVariant,
            width: AppSizes.borderWidth,
          ),
        ),
      ),
      child: Row(
        children: [
          Expanded(
            child: Row(
              children: [
                if (profileName != null && profileName!.isNotEmpty) ...[
                  Flexible(
                    child: Text(
                      profileName!,
                      style: AppTypography.monoSm,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  const SizedBox(width: AppSpacing.xs),
                  Text(
                    '/',
                    style: AppTypography.monoSm.copyWith(
                      color: AppColors.outlineVariant,
                    ),
                  ),
                  const SizedBox(width: AppSpacing.xs),
                ],
                if (slotName != null && slotName!.isNotEmpty) ...[
                  Flexible(
                    child: Text(
                      slotName!,
                      style: AppTypography.monoSm,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  const SizedBox(width: AppSpacing.xs),
                  Text(
                    '/',
                    style: AppTypography.monoSm.copyWith(
                      color: AppColors.outlineVariant,
                    ),
                  ),
                  const SizedBox(width: AppSpacing.xs),
                ],
                _VehicleSwitcher(
                  vehicles: vehicles,
                  activeVehicle: activeVehicle,
                  onSelectVehicle: onSelectVehicle,
                ),
                const SizedBox(width: AppSpacing.sm),
                if (dirty)
                  CadBadge(
                    label: undoCount > 0
                        ? '${AppStrings.editorUnsaved} ($undoCount)'
                        : AppStrings.editorUnsaved,
                    tone: CadBadgeTone.warning,
                    leadingDot: true,
                    monospace: true,
                    padding: AppPadding.chip,
                  )
                else if (hasSession)
                  const CadBadge(
                    label: AppStrings.editorSaved,
                    tone: CadBadgeTone.success,
                    leadingDot: true,
                    monospace: true,
                    padding: AppPadding.chip,
                  ),
                if (tmpWarnings.isNotEmpty) ...[
                  const SizedBox(width: AppSpacing.xs),
                  Tooltip(
                    message: tmpWarnings
                        .map((w) => '${w.label}: ${w.detail}')
                        .join('\n'),
                    child: CadBadge(
                      label: tmpWarnings.first.label,
                      tone: CadBadgeTone.warning,
                      monospace: true,
                      padding: AppPadding.chip,
                    ),
                  ),
                ],
              ],
            ),
          ),
          const SizedBox(width: AppSpacing.sm),
          CadIconButton(
            icon: Icons.undo,
            tooltip: AppStrings.editorUndo,
            onPressed: canUndo && !isMutating && !isSaving ? onUndo : null,
          ),
          const SizedBox(width: AppSpacing.xs),
          CadIconButton(
            icon: Icons.redo,
            tooltip: AppStrings.editorRedo,
            onPressed: canRedo && !isMutating && !isSaving ? onRedo : null,
          ),
          const SizedBox(width: AppSpacing.sm),
          CadSecondaryButton(
            label: AppStrings.editorSnippetButton,
            icon: Icons.code,
            padding: AppPadding.buttonCompact,
            onPressed: hasSession && !isSaving ? onOpenSnippetDialog : null,
          ),
          const SizedBox(width: AppSpacing.sm),
          CadPrimaryButton(
            label: isSaving ? 'Saving...' : AppStrings.editorBackupAndSave,
            icon: Icons.save_outlined,
            padding: AppPadding.buttonCompact,
            onPressed: hasSession && !isSaving && !isMutating
                ? onBackupAndSave
                : null,
          ),
        ],
      ),
    );
  }
}

class _VehicleSwitcher extends StatelessWidget {
  const _VehicleSwitcher({
    required this.vehicles,
    required this.activeVehicle,
    required this.onSelectVehicle,
  });

  final List<VehicleSummary> vehicles;
  final VehicleSummary? activeVehicle;
  final ValueChanged<VehicleSummary> onSelectVehicle;

  @override
  Widget build(BuildContext context) {
    if (vehicles.isEmpty || activeVehicle == null) {
      return CadCard(
        padding: AppPadding.chip,
        color: AppColors.surfaceContainer,
        child: Text(
          AppStrings.editorNoVehicle,
          style: AppTypography.titleSm.copyWith(
            color: AppColors.onSurfaceVariant,
          ),
        ),
      );
    }

    return ConstrainedBox(
      constraints: const BoxConstraints(
        maxWidth: AppSizes.vehicleDropdownMaxWidth,
      ),
      child: PopupMenuButton<VehicleSummary>(
        tooltip: 'Switch active vehicle',
        color: AppColors.surfaceContainerLow,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
          side: const BorderSide(
            color: AppColors.outlineVariant,
            width: AppSizes.borderWidth,
          ),
        ),
        onSelected: onSelectVehicle,
        itemBuilder: (context) => [
          for (final vehicle in vehicles)
            PopupMenuItem<VehicleSummary>(
              value: vehicle,
              child: Row(
                children: [
                  Icon(
                    vehicle.isTrailer ? Icons.rv_hookup : Icons.local_shipping,
                    size: AppSizes.iconSm,
                    color: vehicle.unitId == activeVehicle?.unitId
                        ? AppColors.primaryContainer
                        : AppColors.onSurfaceVariant,
                  ),
                  const SizedBox(width: AppSpacing.sm),
                  Expanded(
                    child: Text(
                      VehicleDisplayHelper.displayTitle(vehicle),
                      style: AppTypography.titleSm,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                ],
              ),
            ),
        ],
        child: Container(
          padding: AppPadding.chip,
          decoration: BoxDecoration(
            color: AppColors.surfaceContainer,
            borderRadius: BorderRadius.circular(AppSizes.radiusSm),
            border: Border.all(
              color: AppColors.outlineVariant,
              width: AppSizes.borderWidth,
            ),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Flexible(
                child: Text(
                  VehicleDisplayHelper.displayTitle(activeVehicle!),
                  style: AppTypography.titleSm,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              const SizedBox(width: AppSpacing.xs),
              const Icon(
                Icons.expand_more,
                size: AppSizes.iconSm,
                color: AppColors.onSurfaceVariant,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
