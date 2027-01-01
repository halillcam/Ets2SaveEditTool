import 'package:flutter/material.dart';

/// Centralized color palette for the application.
///
/// Widgets must reference these constants rather than raw `Color(0x...)` literals.
abstract final class AppColors {
  static const Color background = Color(0xFF0E1116);
  static const Color surface = Color(0xFF161B22);
  static const Color surfaceOverlay = Color(0xCC161B22);
  static const Color border = Color(0xFF2B323C);

  static const Color textPrimary = Color(0xFFE6EDF3);
  static const Color textSecondary = Color(0xFF9AA5B1);
  static const Color textMuted = Color(0xFF6E7681);

  static const Color accent = Color(0xFF3B82F6);
  static const Color success = Color(0xFF22C55E);
  static const Color warning = Color(0xFFF59E0B);
  static const Color error = Color(0xFFEF4444);

  static const Color transparent = Colors.transparent;
}
