import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/theme/app_typography.dart';

/// Semantic color tone for compact flat badges.
enum CadBadgeTone {
  neutral,
  amber,
  cyan,
  success,
  warning,
  error,
}

/// Hairline-bordered matte container matching the CAD Studio design discipline.
class CadCard extends StatelessWidget {
  const CadCard({
    super.key,
    required this.child,
    this.padding = AppPadding.lg,
    this.color = AppColors.surfaceContainer,
    this.borderColor = AppColors.outlineVariant,
    this.borderWidth = AppSizes.borderWidth,
    this.radius = AppSizes.radiusDefault,
  });

  final Widget child;
  final EdgeInsetsGeometry padding;
  final Color color;
  final Color borderColor;
  final double borderWidth;
  final double radius;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: padding,
      decoration: BoxDecoration(
        color: color,
        borderRadius: BorderRadius.circular(radius),
        border: Border.all(
          color: borderColor,
          width: borderWidth,
        ),
      ),
      child: child,
    );
  }
}

/// Compact monospaced or label pill badge without drop shadows.
class CadBadge extends StatelessWidget {
  const CadBadge({
    super.key,
    required this.label,
    this.tone = CadBadgeTone.neutral,
    this.monospace = false,
    this.leadingDot = false,
    this.padding = AppPadding.chip,
  });

  final String label;
  final CadBadgeTone tone;
  final bool monospace;
  final bool leadingDot;
  final EdgeInsetsGeometry padding;

  @override
  Widget build(BuildContext context) {
    final (bg, border, fg, dot) = switch (tone) {
      CadBadgeTone.neutral => (
          AppColors.surfaceContainerHighest,
          AppColors.outlineVariant,
          AppColors.onSurfaceVariant,
          AppColors.outline,
        ),
      CadBadgeTone.amber => (
          AppColors.primaryContainer,
          AppColors.primaryContainer,
          AppColors.onPrimaryContainer,
          AppColors.onPrimaryContainer,
        ),
      CadBadgeTone.cyan => (
          AppColors.surfaceContainerLowest,
          AppColors.tertiary,
          AppColors.tertiary,
          AppColors.tertiaryContainer,
        ),
      CadBadgeTone.success => (
          AppColors.successContainer,
          AppColors.successContainer,
          AppColors.onSuccessContainer,
          AppColors.success,
        ),
      CadBadgeTone.warning => (
          AppColors.warningContainer,
          AppColors.warning,
          AppColors.onWarningContainer,
          AppColors.warning,
        ),
      CadBadgeTone.error => (
          AppColors.errorContainer,
          AppColors.error,
          AppColors.onErrorContainer,
          AppColors.error,
        ),
    };

    final baseStyle = monospace ? AppTypography.monoSm : AppTypography.labelSm;

    return Container(
      padding: padding,
      decoration: BoxDecoration(
        color: bg,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        border: Border.all(
          color: border,
          width: AppSizes.borderWidth,
        ),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (leadingDot) ...[
            Container(
              width: AppSizes.statusDotSmall,
              height: AppSizes.statusDotSmall,
              decoration: BoxDecoration(
                color: dot,
                shape: BoxShape.circle,
              ),
            ),
            const SizedBox(width: AppSpacing.xs),
          ],
          Flexible(
            child: Text(
              label,
              style: baseStyle.copyWith(color: fg),
              overflow: TextOverflow.ellipsis,
            ),
          ),
        ],
      ),
    );
  }
}

/// Primary amber action button styled for the flat hairline CAD interface.
class CadPrimaryButton extends StatelessWidget {
  const CadPrimaryButton({
    super.key,
    required this.label,
    required this.onPressed,
    this.icon,
    this.trailingIcon,
    this.padding = AppPadding.buttonPrimary,
    this.expanded = false,
  });

  final String label;
  final VoidCallback? onPressed;
  final IconData? icon;
  final IconData? trailingIcon;
  final EdgeInsetsGeometry padding;
  final bool expanded;

  @override
  Widget build(BuildContext context) {
    final enabled = onPressed != null;
    final fg = enabled
        ? AppColors.onPrimaryContainer
        : AppColors.onSurfaceVariant;
    final button = Material(
      color: enabled
          ? AppColors.primaryContainer
          : AppColors.surfaceContainerHighest,
      borderRadius: BorderRadius.circular(AppSizes.radiusSm),
      child: InkWell(
        onTap: onPressed,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        hoverColor: AppColors.primary,
        child: Container(
          padding: padding,
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(AppSizes.radiusSm),
            border: Border.all(
              color: enabled
                  ? AppColors.primaryContainer
                  : AppColors.outlineVariant,
              width: AppSizes.borderWidth,
            ),
          ),
          child: Row(
            mainAxisSize: expanded ? MainAxisSize.max : MainAxisSize.min,
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              if (icon != null) ...[
                Icon(icon, size: AppSizes.iconSm, color: fg),
                const SizedBox(width: AppSpacing.xs),
              ],
              Flexible(
                child: Text(
                  label,
                  style: AppTypography.labelLg.copyWith(color: fg),
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              if (trailingIcon != null) ...[
                const SizedBox(width: AppSpacing.xs),
                Icon(trailingIcon, size: AppSizes.iconSm, color: fg),
              ],
            ],
          ),
        ),
      ),
    );

    if (expanded) {
      return SizedBox(width: double.infinity, child: button);
    }
    return button;
  }
}

/// Secondary hairline button used for toolbars and inspector actions.
class CadSecondaryButton extends StatelessWidget {
  const CadSecondaryButton({
    super.key,
    required this.label,
    required this.onPressed,
    this.icon,
    this.active = false,
    this.padding = AppPadding.buttonSecondary,
    this.danger = false,
  });

  final String label;
  final VoidCallback? onPressed;
  final IconData? icon;
  final bool active;
  final EdgeInsetsGeometry padding;
  final bool danger;

  @override
  Widget build(BuildContext context) {
    final enabled = onPressed != null;
    final borderColor = active
        ? AppColors.tertiary
        : danger
            ? AppColors.error
            : AppColors.outlineVariant;
    final bgColor = active
        ? AppColors.surfaceContainerLowest
        : AppColors.surfaceContainerHigh;
    final fgColor = !enabled
        ? AppColors.outline
        : active
            ? AppColors.tertiary
            : danger
                ? AppColors.error
                : AppColors.onSurface;

    return Material(
      color: bgColor,
      borderRadius: BorderRadius.circular(AppSizes.radiusSm),
      child: InkWell(
        onTap: onPressed,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        hoverColor: AppColors.surfaceContainerHighest,
        child: Container(
          padding: padding,
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(AppSizes.radiusSm),
            border: Border.all(
              color: borderColor,
              width: AppSizes.borderWidth,
            ),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              if (icon != null) ...[
                Icon(icon, size: AppSizes.iconSm, color: fgColor),
                const SizedBox(width: AppSpacing.xs),
              ],
              Flexible(
                child: Text(
                  label,
                  style: AppTypography.labelLg.copyWith(color: fgColor),
                  overflow: TextOverflow.ellipsis,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Square compact icon button with hairline framing for toolbars.
class CadIconButton extends StatelessWidget {
  const CadIconButton({
    super.key,
    required this.icon,
    required this.tooltip,
    required this.onPressed,
    this.size = AppSizes.actionIconButtonSize,
    this.iconColor,
    this.active = false,
  });

  final IconData icon;
  final String tooltip;
  final VoidCallback? onPressed;
  final double size;
  final Color? iconColor;
  final bool active;

  @override
  Widget build(BuildContext context) {
    final enabled = onPressed != null;
    final effectiveColor = !enabled
        ? AppColors.outline
        : iconColor ??
            (active ? AppColors.primaryContainer : AppColors.onSurface);

    return Tooltip(
      message: tooltip,
      child: Material(
        color: active
            ? AppColors.surfaceContainerHigh
            : AppColors.surfaceContainer,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        child: InkWell(
          onTap: onPressed,
          borderRadius: BorderRadius.circular(AppSizes.radiusSm),
          hoverColor: AppColors.surfaceContainerHighest,
          child: Container(
            width: size,
            height: size,
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(AppSizes.radiusSm),
              border: Border.all(
                color: active
                    ? AppColors.primaryContainer
                    : AppColors.outlineVariant,
                width: AppSizes.borderWidth,
              ),
            ),
            child: Icon(icon, size: AppSizes.iconSm, color: effectiveColor),
          ),
        ),
      ),
    );
  }
}

/// Compact dark input decoration helper shared by search and path text fields.
InputDecoration cadInputDecoration({
  required String hintText,
  IconData? prefixIcon,
  Widget? suffixIcon,
  bool dense = false,
}) {
  final border = OutlineInputBorder(
    borderRadius: BorderRadius.circular(AppSizes.radiusSm),
    borderSide: const BorderSide(
      color: AppColors.outlineVariant,
      width: AppSizes.borderWidth,
    ),
  );
  return InputDecoration(
    hintText: hintText,
    hintStyle: AppTypography.bodySm.copyWith(color: AppColors.outline),
    filled: true,
    fillColor: AppColors.surfaceContainerLowest,
    isDense: dense,
    contentPadding: dense ? AppPadding.inputCompact : AppPadding.inputField,
    prefixIcon: prefixIcon != null
        ? Icon(prefixIcon, size: AppSizes.iconSm, color: AppColors.outline)
        : null,
    suffixIcon: suffixIcon,
    border: border,
    enabledBorder: border,
    focusedBorder: OutlineInputBorder(
      borderRadius: BorderRadius.circular(AppSizes.radiusSm),
      borderSide: const BorderSide(
        color: AppColors.tertiary,
        width: AppSizes.borderWidth,
      ),
    ),
  );
}
