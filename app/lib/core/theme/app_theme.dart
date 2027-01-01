import 'package:flutter/material.dart';

import '../constants/app_colors.dart';

/// Minimal dark theme used strictly for the Phase 0 technical PoC shell.
abstract final class AppTheme {
  static ThemeData darkPoc() {
    return ThemeData(
      useMaterial3: true,
      brightness: Brightness.dark,
      scaffoldBackgroundColor: AppColors.background,
      colorScheme: const ColorScheme.dark(
        primary: AppColors.accent,
        surface: AppColors.surface,
        error: AppColors.error,
        onPrimary: AppColors.textPrimary,
        onSurface: AppColors.textPrimary,
        onError: AppColors.textPrimary,
      ),
      dividerColor: AppColors.border,
    );
  }
}
