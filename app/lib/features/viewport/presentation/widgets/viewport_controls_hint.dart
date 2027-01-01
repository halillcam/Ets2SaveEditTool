import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';

/// Displays basic camera interaction hints for the technical PoC viewport.
class ViewportControlsHint extends StatelessWidget {
  const ViewportControlsHint({super.key});

  @override
  Widget build(BuildContext context) {
    final style = Theme.of(context).textTheme.labelSmall?.copyWith(
          color: AppColors.textSecondary,
        );

    return IgnorePointer(
      child: Container(
        padding: AppPadding.chip,
        decoration: BoxDecoration(
          color: AppColors.surfaceOverlay,
          borderRadius: BorderRadius.circular(AppSizes.radiusSm),
          border: Border.all(
            color: AppColors.border,
            width: AppSizes.borderWidth,
          ),
        ),
        child: Wrap(
          spacing: AppSpacing.md,
          children: [
            Text(AppStrings.hintOrbit, style: style),
            Text(AppStrings.hintPan, style: style),
            Text(AppStrings.hintZoom, style: style),
          ],
        ),
      ),
    );
  }
}
