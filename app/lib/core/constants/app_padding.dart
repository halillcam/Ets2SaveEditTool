import 'package:flutter/widgets.dart';

/// Centralized `EdgeInsets` constants.
abstract final class AppPadding {
  static const EdgeInsets none = EdgeInsets.zero;
  static const EdgeInsets xs = EdgeInsets.all(4);
  static const EdgeInsets sm = EdgeInsets.all(8);
  static const EdgeInsets md = EdgeInsets.all(12);
  static const EdgeInsets lg = EdgeInsets.all(16);
  static const EdgeInsets xl = EdgeInsets.all(24);

  static const EdgeInsets hudBar = EdgeInsets.symmetric(
    horizontal: 12,
    vertical: 8,
  );
  static const EdgeInsets chip = EdgeInsets.symmetric(
    horizontal: 10,
    vertical: 4,
  );
}
