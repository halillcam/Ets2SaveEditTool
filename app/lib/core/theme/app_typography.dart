import 'package:flutter/material.dart';

import '../constants/app_colors.dart';

/// Typography scale matching `DESIGN.md`:
/// - `Wix Madefor Display` for display and section headings
/// - `Radio Canada Big` for UI controls and body text
/// - `Red Hat Mono` (`tabular-nums`) for SII identifiers, paths, and telemetry
abstract final class AppTypography {
  static const String displayFamily = 'Wix Madefor Display';
  static const String bodyFamily = 'Radio Canada Big';
  static const String monoFamily = 'Red Hat Mono';

  static const List<String> displayFallback = ['Segoe UI', 'sans-serif'];
  static const List<String> bodyFallback = ['Segoe UI', 'sans-serif'];
  static const List<String> monoFallback = [
    'Cascadia Mono',
    'Consolas',
    'monospace',
  ];

  static const List<FontFeature> tabular = [FontFeature.tabularFigures()];

  static const TextStyle displayMd = TextStyle(
    fontFamily: displayFamily,
    fontFamilyFallback: displayFallback,
    fontSize: 26,
    height: 1.2,
    fontWeight: FontWeight.w700,
    color: AppColors.onSurface,
    letterSpacing: -0.3,
  );

  static const TextStyle headlineMd = TextStyle(
    fontFamily: displayFamily,
    fontFamilyFallback: displayFallback,
    fontSize: 18,
    height: 1.25,
    fontWeight: FontWeight.w600,
    color: AppColors.onSurface,
  );

  static const TextStyle titleMd = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 14,
    height: 1.3,
    fontWeight: FontWeight.w600,
    color: AppColors.onSurface,
  );

  static const TextStyle titleSm = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 12.5,
    height: 1.3,
    fontWeight: FontWeight.w600,
    color: AppColors.onSurface,
  );

  static const TextStyle bodyMd = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 13,
    height: 1.4,
    fontWeight: FontWeight.w400,
    color: AppColors.onSurface,
  );

  static const TextStyle bodySm = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 12,
    height: 1.35,
    fontWeight: FontWeight.w400,
    color: AppColors.onSurfaceVariant,
  );

  static const TextStyle labelLg = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 12.5,
    height: 1.2,
    fontWeight: FontWeight.w600,
    color: AppColors.onSurface,
  );

  static const TextStyle labelSm = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 11,
    height: 1.2,
    fontWeight: FontWeight.w600,
    color: AppColors.onSurface,
    letterSpacing: 0.2,
  );

  static const TextStyle monoMd = TextStyle(
    fontFamily: monoFamily,
    fontFamilyFallback: monoFallback,
    fontSize: 12,
    height: 1.3,
    fontWeight: FontWeight.w500,
    color: AppColors.onSurface,
    fontFeatures: tabular,
  );

  static const TextStyle monoSm = TextStyle(
    fontFamily: monoFamily,
    fontFamilyFallback: monoFallback,
    fontSize: 11,
    height: 1.25,
    fontWeight: FontWeight.w500,
    color: AppColors.onSurfaceVariant,
    fontFeatures: tabular,
  );

  static const TextStyle monoXs = TextStyle(
    fontFamily: monoFamily,
    fontFamilyFallback: monoFallback,
    fontSize: 9.5,
    height: 1.15,
    fontWeight: FontWeight.w600,
    color: AppColors.onSurface,
    fontFeatures: tabular,
  );

  static TextTheme buildTextTheme() {
    return const TextTheme(
      displayMedium: displayMd,
      headlineMedium: headlineMd,
      titleMedium: titleMd,
      titleSmall: titleSm,
      bodyMedium: bodyMd,
      bodySmall: bodySm,
      labelLarge: labelLg,
      labelMedium: monoMd,
      labelSmall: labelSm,
    );
  }
}
