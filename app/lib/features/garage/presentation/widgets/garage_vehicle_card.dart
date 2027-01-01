import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';
import '../../data/garage_models.dart';
import 'vehicle_helpers.dart';

/// Fleet grid card summarizing a truck or trailer without bundling proprietary renders.
class GarageVehicleCard extends StatelessWidget {
  const GarageVehicleCard({
    super.key,
    required this.vehicle,
    required this.selected,
    required this.onSelect,
    required this.onEditIn3D,
  });

  final VehicleSummary vehicle;
  final bool selected;
  final VoidCallback onSelect;
  final VoidCallback onEditIn3D;

  @override
  Widget build(BuildContext context) {
    final title = VehicleDisplayHelper.displayTitle(vehicle);
    final subtitle = VehicleDisplayHelper.subtitle(vehicle);
    final swatch = VehicleDisplayHelper.paintSwatchColor(vehicle);
    final isHybrid = VehicleDisplayHelper.hasHybridParts(vehicle);
    final stacked = VehicleDisplayHelper.stackedSlots(vehicle);

    return Material(
      color: selected
          ? AppColors.surfaceContainerHigh
          : AppColors.surfaceContainer,
      borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
      child: InkWell(
        onTap: onSelect,
        borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
        hoverColor: AppColors.surfaceContainerHighest,
        child: Container(
          padding: AppPadding.lg,
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
            border: Border.all(
              color: selected
                  ? AppColors.primaryContainer
                  : AppColors.outlineVariant,
              width: AppSizes.borderWidth,
            ),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              _VehicleBlueprintPreview(
                vehicle: vehicle,
                paintColor: swatch,
                stackedCount: stacked.length,
              ),
              const SizedBox(height: AppSpacing.md),
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          title,
                          style: AppTypography.titleMd,
                          overflow: TextOverflow.ellipsis,
                        ),
                        const SizedBox(height: AppSpacing.xxs),
                        Text(
                          subtitle,
                          style: AppTypography.monoSm,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(width: AppSpacing.xs),
                  if (vehicle.isAssigned || vehicle.isPlayerVehicle)
                    CadBadge(
                      label: vehicle.isTrailer
                          ? AppStrings.garageActiveTrailer
                          : AppStrings.garageActiveTruck,
                      tone: CadBadgeTone.success,
                      padding: AppPadding.chipTight,
                    )
                  else if (isHybrid)
                    const CadBadge(
                      label: AppStrings.garageHybridBadge,
                      tone: CadBadgeTone.cyan,
                      monospace: true,
                      padding: AppPadding.chipTight,
                    ),
                ],
              ),
              const Spacer(),
              const Divider(),
              const SizedBox(height: AppSpacing.sm),
              Row(
                children: [
                  Container(
                    width: AppSizes.swatchSm,
                    height: AppSizes.swatchSm,
                    decoration: BoxDecoration(
                      color: swatch,
                      borderRadius: BorderRadius.circular(AppSizes.radiusSm),
                      border: Border.all(
                        color: AppColors.outline,
                        width: AppSizes.borderWidth,
                      ),
                    ),
                  ),
                  const SizedBox(width: AppSpacing.sm),
                  Expanded(
                    child: Text(
                      AppStrings.formatAccessoryCount(
                        vehicle.accessories.length,
                      ),
                      style: AppTypography.monoSm,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  if (selected)
                    CadPrimaryButton(
                      label: AppStrings.garageEditIn3D,
                      icon: Icons.view_in_ar,
                      padding: AppPadding.buttonCompact,
                      onPressed: onEditIn3D,
                    )
                  else
                    CadSecondaryButton(
                      label: AppStrings.garageEditIn3D,
                      icon: Icons.view_in_ar,
                      padding: AppPadding.buttonCompact,
                      onPressed: onEditIn3D,
                    ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _VehicleBlueprintPreview extends StatelessWidget {
  const _VehicleBlueprintPreview({
    required this.vehicle,
    required this.paintColor,
    required this.stackedCount,
  });

  final VehicleSummary vehicle;
  final Color paintColor;
  final int stackedCount;

  @override
  Widget build(BuildContext context) {
    return Container(
      height: AppSizes.fleetThumbHeight,
      width: double.infinity,
      decoration: BoxDecoration(
        color: AppColors.surfaceContainerLowest,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        border: Border.all(
          color: AppColors.outlineVariant,
          width: AppSizes.borderWidth,
        ),
      ),
      child: Stack(
        children: [
          Center(
            child: Icon(
              vehicle.isTrailer ? Icons.rv_hookup : Icons.local_shipping,
              size: 46,
              color: paintColor == AppColors.surfaceVariant
                  ? AppColors.outline
                  : paintColor,
            ),
          ),
          if (vehicle.licensePlate != null && vehicle.licensePlate!.isNotEmpty)
            Positioned(
              left: AppSpacing.sm,
              bottom: AppSpacing.sm,
              child: CadBadge(
                label: vehicle.licensePlate!,
                tone: CadBadgeTone.neutral,
                monospace: true,
                padding: AppPadding.chipTight,
              ),
            ),
          if (stackedCount > 0)
            Positioned(
              right: AppSpacing.sm,
              top: AppSpacing.sm,
              child: CadBadge(
                label: '${stackedCount}x stacked',
                tone: CadBadgeTone.cyan,
                monospace: true,
                padding: AppPadding.chipTight,
              ),
            ),
        ],
      ),
    );
  }
}
