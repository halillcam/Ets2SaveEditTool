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

/// Right-hand technical summary sidebar for the selected fleet vehicle.
class GarageSummaryPanel extends StatelessWidget {
  const GarageSummaryPanel({
    super.key,
    required this.vehicle,
    required this.onOpenInEditor,
  });

  final VehicleSummary? vehicle;
  final VoidCallback onOpenInEditor;

  @override
  Widget build(BuildContext context) {
    final v = vehicle;
    return Container(
      width: AppSizes.garageRightPanelWidth,
      padding: AppPadding.lg,
      decoration: const BoxDecoration(
        color: AppColors.surfaceContainerLow,
        border: Border(
          left: BorderSide(
            color: AppColors.outlineVariant,
            width: AppSizes.borderWidth,
          ),
        ),
      ),
      child: v == null
          ? const Center(
              child: Text(
                AppStrings.editorNoVehicle,
                style: AppTypography.bodySm,
              ),
            )
          : Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  AppStrings.garageSelectedLabel,
                  style: AppTypography.monoSm.copyWith(
                    color: AppColors.tertiary,
                  ),
                ),
                const SizedBox(height: AppSpacing.xs),
                Text(
                  VehicleDisplayHelper.displayTitle(v),
                  style: AppTypography.headlineMd,
                  overflow: TextOverflow.ellipsis,
                ),
                const SizedBox(height: AppSpacing.xxs),
                Text(
                  'unit_id: ${v.unitId}',
                  style: AppTypography.monoSm,
                  overflow: TextOverflow.ellipsis,
                ),
                const SizedBox(height: AppSpacing.lg),
                const Divider(),
                const SizedBox(height: AppSpacing.md),
                _SpecRow(
                  label: AppStrings.garageSpecChassis,
                  value: VehicleDisplayHelper.accessoryLeaf(v, 'chassis') ?? '—',
                ),
                const SizedBox(height: AppSpacing.sm),
                _SpecRow(
                  label: AppStrings.garageSpecCabin,
                  value: VehicleDisplayHelper.accessoryLeaf(v, 'cabin') ?? '—',
                ),
                const SizedBox(height: AppSpacing.sm),
                _SpecRow(
                  label: AppStrings.garageSpecEngine,
                  value: VehicleDisplayHelper.accessoryLeaf(v, 'engine') ?? '—',
                ),
                const SizedBox(height: AppSpacing.sm),
                _SpecRow(
                  label: AppStrings.garageSpecTransmission,
                  value: VehicleDisplayHelper.accessoryLeaf(v, 'transmission') ??
                      '—',
                ),
                const SizedBox(height: AppSpacing.sm),
                _SpecRow(
                  label: AppStrings.garageSpecPaint,
                  value:
                      VehicleDisplayHelper.accessoryLeaf(v, 'paint_job') ?? '—',
                ),
                if (v.odometer != null) ...[
                  const SizedBox(height: AppSpacing.sm),
                  _SpecRow(
                    label: AppStrings.garageSpecOdometer,
                    value: '${AppStrings.formatCount(v.odometer!)} km',
                  ),
                ],
                const SizedBox(height: AppSpacing.lg),
                _StackedSummaryBox(vehicle: v),
                const Spacer(),
                CadPrimaryButton(
                  label: AppStrings.garageOpenIn3D,
                  icon: Icons.view_in_ar,
                  expanded: true,
                  onPressed: onOpenInEditor,
                ),
              ],
            ),
    );
  }
}

class _SpecRow extends StatelessWidget {
  const _SpecRow({
    required this.label,
    required this.value,
  });

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        Expanded(child: Text(label, style: AppTypography.bodySm)),
        const SizedBox(width: AppSpacing.sm),
        Flexible(
          child: Text(
            value,
            style: AppTypography.monoMd,
            overflow: TextOverflow.ellipsis,
            textAlign: TextAlign.end,
          ),
        ),
      ],
    );
  }
}

class _StackedSummaryBox extends StatelessWidget {
  const _StackedSummaryBox({required this.vehicle});

  final VehicleSummary vehicle;

  @override
  Widget build(BuildContext context) {
    final stackedSlots = VehicleDisplayHelper.stackedSlots(vehicle);
    final totalStacked = VehicleDisplayHelper.stackedAccessoryCount(vehicle);
    return CadCard(
      padding: AppPadding.md,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              const Expanded(
                child: Text(
                  AppStrings.garageStackedTitle,
                  style: AppTypography.titleSm,
                ),
              ),
              CadBadge(
                label: AppStrings.formatStackedTotal(totalStacked),
                tone: CadBadgeTone.cyan,
                monospace: true,
                padding: AppPadding.chipTight,
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.xs),
          Text(
            stackedSlots.isEmpty
                ? 'No duplicate stacked slots detected on this vehicle.'
                : 'Stacked slots: ${stackedSlots.join(', ')}',
            style: AppTypography.bodySm,
          ),
        ],
      ),
    );
  }
}
