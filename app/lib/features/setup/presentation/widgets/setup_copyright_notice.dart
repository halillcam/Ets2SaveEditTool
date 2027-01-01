import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';

/// Copyright and local-only SCS asset processing notice displayed on Setup.
class SetupCopyrightNotice extends StatelessWidget {
  const SetupCopyrightNotice({super.key});

  @override
  Widget build(BuildContext context) {
    return const CadCard(
      padding: AppPadding.lg,
      color: AppColors.surfaceContainerLow,
      radius: AppSizes.radiusMd,
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Icon(
            Icons.verified_user_outlined,
            size: AppSizes.iconMd,
            color: AppColors.tertiary,
          ),
          SizedBox(width: AppSpacing.md),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  AppStrings.setupCopyrightTitle,
                  style: AppTypography.titleSm,
                ),
                SizedBox(height: AppSpacing.xs),
                Text(
                  AppStrings.setupCopyrightBody,
                  style: AppTypography.bodySm,
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
