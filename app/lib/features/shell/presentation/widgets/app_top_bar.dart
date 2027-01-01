import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';

/// Unified 48px CAD Studio top header bar shared across all four screens.
class AppTopBar extends StatelessWidget {
  const AppTopBar({
    super.key,
    required this.sectionTitle,
    this.trailing,
  });

  final String sectionTitle;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    return Container(
      height: AppSizes.topBarHeight,
      padding: AppPadding.topBarWide,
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
          const Text(
            AppStrings.appTitle,
            style: AppTypography.titleMd,
          ),
          const SizedBox(width: AppSpacing.md),
          Text(
            '/',
            style: AppTypography.bodyMd.copyWith(
              color: AppColors.outlineVariant,
            ),
          ),
          const SizedBox(width: AppSpacing.md),
          Expanded(
            child: Text(
              sectionTitle,
              style: AppTypography.bodyMd.copyWith(
                color: AppColors.onSurfaceVariant,
              ),
              overflow: TextOverflow.ellipsis,
            ),
          ),
          ?trailing,
        ],
      ),
    );
  }
}
