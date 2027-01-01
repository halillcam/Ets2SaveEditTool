import 'dart:typed_data';

import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_sizes.dart';

/// Lazy/async thumbnail widget rendering ETS2 in-game 2D accessory or paint icons
/// with a compact category icon fallback when missing or loading.
class CatalogIconThumbnail extends StatefulWidget {
  const CatalogIconThumbnail({
    super.key,
    required this.iconName,
    required this.slotCategory,
    required this.loadIconPng,
    this.width = AppSizes.catalogIconWidth,
    this.height = AppSizes.catalogIconHeight,
  });

  final String? iconName;
  final String slotCategory;
  final Future<Uint8List?> Function(String iconName)? loadIconPng;
  final double width;
  final double height;

  @override
  State<CatalogIconThumbnail> createState() => _CatalogIconThumbnailState();
}

class _CatalogIconThumbnailState extends State<CatalogIconThumbnail> {
  Future<Uint8List?>? _pending;
  String? _loadedKey;

  @override
  void initState() {
    super.initState();
    _scheduleLoad();
  }

  @override
  void didUpdateWidget(covariant CatalogIconThumbnail oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.iconName != widget.iconName ||
        oldWidget.loadIconPng != widget.loadIconPng) {
      _scheduleLoad();
    }
  }

  void _scheduleLoad() {
    final key = widget.iconName?.trim();
    final loader = widget.loadIconPng;
    if (key == null || key.isEmpty || loader == null) {
      _loadedKey = null;
      _pending = null;
      return;
    }
    if (_loadedKey == key && _pending != null) {
      return;
    }
    _loadedKey = key;
    _pending = loader(key);
  }

  @override
  Widget build(BuildContext context) {
    final fallbackIcon = _categoryFallbackIcon(widget.slotCategory);
    final pending = _pending;

    return Container(
      width: widget.width,
      height: widget.height,
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(
        color: AppColors.surfaceContainerLowest,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        border: Border.all(
          color: AppColors.outlineVariant,
          width: AppSizes.borderWidth,
        ),
      ),
      child: pending == null
          ? Center(
              child: Icon(
                fallbackIcon,
                size: AppSizes.iconMd,
                color: AppColors.outline,
              ),
            )
          : FutureBuilder<Uint8List?>(
              future: pending,
              builder: (context, snapshot) {
                final bytes = snapshot.data;
                if (snapshot.connectionState == ConnectionState.done &&
                    bytes != null &&
                    bytes.isNotEmpty) {
                  return Image.memory(
                    bytes,
                    width: widget.width,
                    height: widget.height,
                    fit: BoxFit.contain,
                    filterQuality: FilterQuality.medium,
                    gaplessPlayback: true,
                    errorBuilder: (_, _, _) => Center(
                      child: Icon(
                        fallbackIcon,
                        size: AppSizes.iconMd,
                        color: AppColors.outline,
                      ),
                    ),
                  );
                }
                return Center(
                  child: Icon(
                    fallbackIcon,
                    size: AppSizes.iconMd,
                    color: AppColors.outline,
                  ),
                );
              },
            ),
    );
  }

  static IconData _categoryFallbackIcon(String slotCategory) {
    final s = slotCategory.toLowerCase();
    if (s.contains('paint') || s.contains('company')) {
      return Icons.format_paint_outlined;
    }
    if (s.contains('tire') || s.contains('wheel')) {
      return Icons.tire_repair_outlined;
    }
    if (s.contains('disc') || s.contains('rim') || s.contains('hub') || s.contains('nuts')) {
      return Icons.settings_outlined;
    }
    if (s.contains('steering')) {
      return Icons.directions_car_filled_outlined;
    }
    if (s.contains('dash') || s.contains('glass') || s.contains('curtain')) {
      return Icons.dashboard_customize_outlined;
    }
    if (s.contains('toy') || s.contains('plate') || s.contains('pillow')) {
      return Icons.widgets_outlined;
    }
    if (s.contains('light') || s.contains('beacon') || s.contains('hookup')) {
      return Icons.lightbulb_outline;
    }
    if (s.contains('mirror')) {
      return Icons.visibility_outlined;
    }
    if (s.contains('grill') || s.contains('bumper') || s.contains('sunshld')) {
      return Icons.handyman_outlined;
    }
    return Icons.extension_outlined;
  }
}
