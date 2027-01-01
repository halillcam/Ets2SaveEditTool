import 'package:flutter/material.dart';

/// Centralized CAD Studio color palette matching `DESIGN.md`.
///
/// Widgets must reference these semantic constants rather than raw `Color(0x...)`
/// literals.
abstract final class AppColors {
  static const Color primary = Color(0xFFFFB781);
  static const Color onPrimary = Color(0xFF4E2600);
  static const Color primaryContainer = Color(0xFFFF8C1A);
  static const Color onPrimaryContainer = Color(0xFF2F1400);

  static const Color secondary = Color(0xFFFCB886);
  static const Color onSecondary = Color(0xFF4E2601);
  static const Color secondaryContainer = Color(0xFF32353A);
  static const Color onSecondaryContainer = Color(0xFFE1E2E9);

  static const Color tertiary = Color(0xFF7BD0FF);
  static const Color onTertiary = Color(0xFF00354A);
  static const Color tertiaryContainer = Color(0xFF2CB6F1);
  static const Color onTertiaryContainer = Color(0xFF001E2C);

  static const Color background = Color(0xFF101418);
  static const Color onBackground = Color(0xFFE1E2E9);

  static const Color surface = Color(0xFF101418);
  static const Color surfaceDim = Color(0xFF0B0E13);
  static const Color surfaceBright = Color(0xFF36393F);
  static const Color surfaceContainerLowest = Color(0xFF0B0E13);
  static const Color surfaceContainerLow = Color(0xFF191C21);
  static const Color surfaceContainer = Color(0xFF1D2025);
  static const Color surfaceContainerHigh = Color(0xFF272A2F);
  static const Color surfaceContainerHighest = Color(0xFF32353A);
  static const Color onSurface = Color(0xFFE1E2E9);

  static const Color surfaceVariant = Color(0xFF2E3036);
  static const Color onSurfaceVariant = Color(0xFFA9ABB2);
  static const Color outline = Color(0xFF8E9197);
  static const Color outlineVariant = Color(0xFF32353A);

  static const Color inverseSurface = Color(0xFFE1E2E9);
  static const Color inverseOnSurface = Color(0xFF191C21);
  static const Color inversePrimary = Color(0xFF924C00);

  static const Color success = Color(0xFF4ADE80);
  static const Color onSuccess = Color(0xFF052E16);
  static const Color successContainer = Color(0xFF14532D);
  static const Color onSuccessContainer = Color(0xFFBBF7D0);

  static const Color warning = Color(0xFFFBBF24);
  static const Color onWarning = Color(0xFF451A03);
  static const Color warningContainer = Color(0xFF78350F);
  static const Color onWarningContainer = Color(0xFFFEF3C7);

  static const Color error = Color(0xFFFFB4AB);
  static const Color onError = Color(0xFF690005);
  static const Color errorContainer = Color(0xFF93000A);
  static const Color onErrorContainer = Color(0xFFFFDAD6);

  // Translucent overlays for the live 3D viewport HUD and pins.
  static const Color surfaceOverlay = Color(0xCC191C21);
  static const Color pinGlowCyan = Color(0x4D2CB6F1);
  static const Color pinGlowAmber = Color(0x66FF8C1A);
  static const Color reticleBorder = Color(0x6632353A);

  // Legacy convenience aliases referencing CAD Studio tokens.
  static const Color border = outlineVariant;
  static const Color textPrimary = onSurface;
  static const Color textSecondary = onSurfaceVariant;
  static const Color textMuted = outline;
  static const Color accent = primaryContainer;

  static const Color transparent = Colors.transparent;
}
