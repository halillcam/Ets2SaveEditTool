import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../data/viewport_repository.dart';

/// Interactive overlay displaying ONLY the selected layer's `slot_0..N` hookup pins.
class ViewportHookupPinsOverlay extends StatelessWidget {
  const ViewportHookupPinsOverlay({
    super.key,
    required this.pins,
    required this.selectedSlotName,
    required this.onPinTap,
  });

  final List<ViewportHookupPin> pins;
  final String? selectedSlotName;
  final ValueChanged<ViewportHookupPin> onPinTap;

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
                  _HookupPinNode(
                    key: ValueKey('hookup_pin_${pin.ownerUnitId}_${pin.slotName}'),
                    pin: pin,
                    centerX: pin.u * width,
                    centerY: pin.v * height,
                    selected: selectedSlotName != null &&
                        selectedSlotName!.toLowerCase() ==
                            pin.slotName.toLowerCase(),
                    onTap: () => onPinTap(pin),
                  ),
            ],
          );
        },
      ),
    );
  }
}

class _HookupPinNode extends StatefulWidget {
  const _HookupPinNode({
    super.key,
    required this.pin,
    required this.centerX,
    required this.centerY,
    required this.selected,
    required this.onTap,
  });

  final ViewportHookupPin pin;
  final double centerX;
  final double centerY;
  final bool selected;
  final VoidCallback onTap;

  @override
  State<_HookupPinNode> createState() => _HookupPinNodeState();
}

class _HookupPinNodeState extends State<_HookupPinNode> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final pin = widget.pin;
    final active = widget.selected || _hovered;
    final dotSize = widget.selected
        ? AppSizes.hookupPinSelectedSize
        : AppSizes.hookupPinSize;
    final isOccupied = pin.isOccupied;
    final fillColor = widget.selected
        ? AppColors.primaryContainer
        : isOccupied
            ? AppColors.warningContainer
            : AppColors.surfaceContainerLowest;
    final borderColor = widget.selected || isOccupied
        ? AppColors.primaryContainer
        : AppColors.tertiary;
    final glowColor = widget.selected || isOccupied
        ? AppColors.pinGlowAmber
        : AppColors.pinGlowCyan;
    final label = AppStrings.formatHookupPinTooltip(
      slotName: pin.slotName,
      attachedHookup: pin.attachedHookup,
    );

    return Positioned(
      left: widget.centerX - AppSizes.hookupPinHitSize * 0.5,
      top: widget.centerY - AppSizes.hookupPinHitSize * 0.5,
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        onEnter: (_) => setState(() => _hovered = true),
        onExit: (_) => setState(() => _hovered = false),
        child: Tooltip(
          message: label,
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: widget.onTap,
            child: SizedBox(
              width: AppSizes.hookupPinHitSize,
              height: AppSizes.hookupPinHitSize,
              child: Stack(
                clipBehavior: Clip.none,
                alignment: Alignment.center,
                children: [
                  AnimatedContainer(
                    duration: const Duration(milliseconds: 110),
                    width: active ? dotSize + 8 : dotSize + 4,
                    height: active ? dotSize + 8 : dotSize + 4,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: glowColor,
                    ),
                  ),
                  AnimatedContainer(
                    duration: const Duration(milliseconds: 110),
                    width: dotSize,
                    height: dotSize,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: fillColor,
                      border: Border.all(
                        color: borderColor,
                        width: AppSizes.slotPinBorderWidth,
                      ),
                    ),
                  ),
                  if (active)
                    Positioned(
                      left: AppSizes.hookupPinHitSize + AppSpacing.xs,
                      child: IgnorePointer(
                        child: Container(
                          padding: AppPadding.chipTight,
                          decoration: BoxDecoration(
                            color: AppColors.surfaceContainerLowest,
                            borderRadius: BorderRadius.circular(
                              AppSizes.radiusSm,
                            ),
                            border: Border.all(
                              color: borderColor,
                              width: AppSizes.borderWidth,
                            ),
                          ),
                          child: Text(
                            label,
                            style: AppTypography.monoXs.copyWith(
                              color: borderColor,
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
