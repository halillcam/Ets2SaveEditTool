import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../cubit/app_shell_state.dart';

/// Persistent 64px left navigation rail matching the approved CAD Studio design.
class AppNavRail extends StatelessWidget {
  const AppNavRail({
    super.key,
    required this.activeSection,
    required this.onSelectSection,
    required this.onRefresh,
  });

  final AppSection activeSection;
  final ValueChanged<AppSection> onSelectSection;
  final VoidCallback onRefresh;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: AppSizes.navRailWidth,
      padding: AppPadding.navRail,
      decoration: const BoxDecoration(
        color: AppColors.surfaceContainerLow,
        border: Border(
          right: BorderSide(
            color: AppColors.outlineVariant,
            width: AppSizes.borderWidth,
          ),
        ),
      ),
      child: Column(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Column(
            children: [
              const _RailBrandLogo(),
              const SizedBox(height: AppSpacing.xl),
              Padding(
                padding: AppPadding.navRailItems,
                child: Column(
                  children: [
                    _RailNavItem(
                      icon: Icons.folder_copy_outlined,
                      activeIcon: Icons.folder_copy,
                      tooltip: AppStrings.navSetup,
                      selected: activeSection == AppSection.setup,
                      onTap: () => onSelectSection(AppSection.setup),
                    ),
                    const SizedBox(height: AppSpacing.sm),
                    _RailNavItem(
                      icon: Icons.manage_accounts_outlined,
                      activeIcon: Icons.manage_accounts,
                      tooltip: AppStrings.navProfiles,
                      selected: activeSection == AppSection.profiles,
                      onTap: () => onSelectSection(AppSection.profiles),
                    ),
                    const SizedBox(height: AppSpacing.sm),
                    _RailNavItem(
                      icon: Icons.local_shipping_outlined,
                      activeIcon: Icons.local_shipping,
                      tooltip: AppStrings.navGarage,
                      selected: activeSection == AppSection.garage,
                      onTap: () => onSelectSection(AppSection.garage),
                    ),
                    const SizedBox(height: AppSpacing.sm),
                    _RailNavItem(
                      icon: Icons.view_in_ar_outlined,
                      activeIcon: Icons.view_in_ar,
                      tooltip: AppStrings.navEditor,
                      selected: activeSection == AppSection.editor,
                      onTap: () => onSelectSection(AppSection.editor),
                    ),
                  ],
                ),
              ),
            ],
          ),
          Column(
            children: [
              Tooltip(
                message: AppStrings.viewportBadge,
                child: Column(
                  children: [
                    Container(
                      width: AppSizes.statusDotSize,
                      height: AppSizes.statusDotSize,
                      decoration: const BoxDecoration(
                        color: AppColors.success,
                        shape: BoxShape.circle,
                      ),
                    ),
                    const SizedBox(height: AppSpacing.xs),
                    Text(
                      AppStrings.dx12Tag,
                      style: AppTypography.monoXs.copyWith(
                        color: AppColors.onSurfaceVariant,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: AppSpacing.md),
              Tooltip(
                message: AppStrings.navSettings,
                child: Material(
                  color: AppColors.transparent,
                  borderRadius: BorderRadius.circular(AppSizes.radiusSm),
                  child: InkWell(
                    onTap: onRefresh,
                    borderRadius: BorderRadius.circular(AppSizes.radiusSm),
                    hoverColor: AppColors.surfaceContainer,
                    child: const SizedBox(
                      width: AppSizes.appLogoSize,
                      height: AppSizes.appLogoSize,
                      child: Icon(
                        Icons.refresh,
                        size: AppSizes.iconMd,
                        color: AppColors.onSurfaceVariant,
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _RailBrandLogo extends StatelessWidget {
  const _RailBrandLogo();

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: AppStrings.appTitle,
      child: Column(
        children: [
          ClipRRect(
            borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
            child: Image.asset(
              'assets/images/app_icon.png',
              width: AppSizes.appLogoSize,
              height: AppSizes.appLogoSize,
              fit: BoxFit.cover,
              errorBuilder: (_, _, _) => Container(
                width: AppSizes.appLogoSize,
                height: AppSizes.appLogoSize,
                decoration: BoxDecoration(
                  color: AppColors.primaryContainer,
                  borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
                ),
                child: const Icon(
                  Icons.precision_manufacturing,
                  size: AppSizes.iconLg,
                  color: AppColors.onPrimaryContainer,
                ),
              ),
            ),
          ),
          const SizedBox(height: AppSpacing.xs),
          Text(
            AppStrings.appShortLabel,
            style: AppTypography.monoXs.copyWith(
              color: AppColors.onSurfaceVariant,
            ),
          ),
        ],
      ),
    );
  }
}

class _RailNavItem extends StatelessWidget {
  const _RailNavItem({
    required this.icon,
    required this.activeIcon,
    required this.tooltip,
    required this.selected,
    required this.onTap,
  });

  final IconData icon;
  final IconData activeIcon;
  final String tooltip;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: tooltip,
      child: Material(
        color: selected
            ? AppColors.surfaceContainerHigh
            : AppColors.transparent,
        borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
        child: InkWell(
          onTap: onTap,
          borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
          hoverColor: AppColors.surfaceContainer,
          child: Container(
            width: AppSizes.navButtonSize,
            height: AppSizes.navButtonSize,
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
              border: selected
                  ? Border.all(
                      color: AppColors.outlineVariant,
                      width: AppSizes.borderWidth,
                    )
                  : null,
            ),
            child: Icon(
              selected ? activeIcon : icon,
              size: AppSizes.iconMd,
              color: selected
                  ? AppColors.primaryContainer
                  : AppColors.onSurfaceVariant,
            ),
          ),
        ),
      ),
    );
  }
}
