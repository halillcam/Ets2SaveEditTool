import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../data/viewport_repository.dart';

/// Interactive ETS2-service-style circular slot pin overlay projected over the 3D texture.
///
/// Built to sit inside a `BlocSelector` so 60 Hz frame ticks only repaint this
/// lightweight overlay when projected pin positions change.
class ViewportSlotPinsOverlay extends StatelessWidget {
  const ViewportSlotPinsOverlay({
    super.key,
    required this.pins,
    required this.selectedSlotCategory,
    required this.onPinTap,
  });

  final List<ViewportSlotPin> pins;
  final String? selectedSlotCategory;
  final ValueChanged<ViewportSlotPin> onPinTap;

  @override
  Widget build(BuildContext context) {
    if (pins.isEmpty) {
      return const SizedBox.shrink();
    }

    return RepaintBoundary(
      child: LayoutBuilder(
        builder: (context, constraints) {
          final width = constraints.maxWidth;
          final height = constraints.maxHeight;
          if (width <= 0 || height <= 0) {
            return const SizedBox.shrink();
          }

          return Stack(
            clipBehavior: Clip.hardEdge,
            children: [
              for (final pin in pins)
                if (pin.inFront &&
                    pin.u >= -0.02 &&
                    pin.u <= 1.02 &&
                    pin.v >= -0.02 &&
                    pin.v <= 1.02)
                  _SlotPinNode(
                    key: ValueKey('slot_pin_${pin.slotCategory}_${pin.locatorName}'),
                    pin: pin,
                    centerX: pin.u * width,
                    centerY: pin.v * height,
                    selected: selectedSlotCategory != null &&
                        selectedSlotCategory!.toLowerCase() ==
                            pin.slotCategory.toLowerCase(),
                    onTap: () => onPinTap(pin),
                  ),
            ],
          );
        },
      ),
    );
  }
}

class _SlotPinNode extends StatefulWidget {
  const _SlotPinNode({
    super.key,
    required this.pin,
    required this.centerX,
    required this.centerY,
    required this.selected,
    required this.onTap,
  });

  final ViewportSlotPin pin;
  final double centerX;
  final double centerY;
  final bool selected;
  final VoidCallback onTap;

  @override
  State<_SlotPinNode> createState() => _SlotPinNodeState();
}

class _SlotPinNodeState extends State<_SlotPinNode> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final pin = widget.pin;
    final active = widget.selected || _hovered;
    final outerSize = widget.selected
        ? AppSizes.slotPinSelectedSize
        : AppSizes.slotPinSize;
    final fillColor = widget.selected
        ? AppColors.primaryContainer
        : AppColors.tertiaryContainer;
    final glowColor = widget.selected
        ? AppColors.pinGlowAmber
        : AppColors.pinGlowCyan;
    final labelBorder = widget.selected
        ? AppColors.primaryContainer
        : AppColors.tertiary;
    final labelTextColor = widget.selected
        ? AppColors.primary
        : AppColors.tertiary;

    final tooltip = AppStrings.formatPinTooltip(
      slotCategory: pin.slotCategory,
      locatorName: pin.locatorName,
      mountedCount: pin.mountedCount,
    );

    return Positioned(
      left: widget.centerX - AppSizes.slotPinHitSize * 0.5,
      top: widget.centerY - AppSizes.slotPinHitSize * 0.5,
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        onEnter: (_) => setState(() => _hovered = true),
        onExit: (_) => setState(() => _hovered = false),
        child: Tooltip(
          message: tooltip,
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: widget.onTap,
            child: SizedBox(
              width: AppSizes.slotPinHitSize,
              height: AppSizes.slotPinHitSize,
              child: Stack(
                clipBehavior: Clip.none,
                alignment: Alignment.center,
                children: [
                  AnimatedContainer(
                    duration: const Duration(milliseconds: 120),
                    width: active ? outerSize + 8 : outerSize + 4,
                    height: active ? outerSize + 8 : outerSize + 4,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: glowColor,
                    ),
                  ),
                  AnimatedContainer(
                    duration: const Duration(milliseconds: 120),
                    width: outerSize,
                    height: outerSize,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: fillColor,
                      border: Border.all(
                        color: AppColors.onSurface,
                        width: AppSizes.slotPinBorderWidth,
                      ),
                    ),
                    child: Center(
                      child: Container(
                        width: AppSizes.slotPinInnerDot,
                        height: AppSizes.slotPinInnerDot,
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          color: widget.selected
                              ? AppColors.onPrimaryContainer
                              : AppColors.onTertiaryContainer,
                        ),
                      ),
                    ),
                  ),
                  if (pin.isStacked)
                    Positioned(
                      right: 0,
                      top: 0,
                      child: Container(
                        padding: AppPadding.horizontalXxs,
                        decoration: BoxDecoration(
                          color: AppColors.surfaceContainerLowest,
                          borderRadius: BorderRadius.circular(
                            AppSizes.radiusFull,
                          ),
                          border: Border.all(
                            color: labelBorder,
                            width: AppSizes.borderWidth,
                          ),
                        ),
                        child: Text(
                          '${pin.mountedCount}x',
                          style: AppTypography.monoXs.copyWith(
                            color: labelTextColor,
                          ),
                        ),
                      ),
                    ),
                  if (active)
                    Positioned(
                      left: AppSizes.slotPinHitSize + AppSpacing.xs,
                      child: IgnorePointer(
                        child: Container(
                          padding: AppPadding.chipTight,
                          decoration: BoxDecoration(
                            color: AppColors.surfaceContainerLowest,
                            borderRadius: BorderRadius.circular(
                              AppSizes.radiusSm,
                            ),
                            border: Border.all(
                              color: labelBorder,
                              width: AppSizes.borderWidth,
                            ),
                          ),
                          child: Text(
                            pin.isStacked
                                ? '${pin.slotCategory} (${pin.mountedCount}x)'
                                : pin.slotCategory,
                            style: AppTypography.monoSm.copyWith(
                              color: labelTextColor,
                            ),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
