import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../data/garage_models.dart';

/// Pure UI formatting helpers deriving display specs from [VehicleSummary].
abstract final class VehicleDisplayHelper {
  static String displayTitle(VehicleSummary vehicle) {
    final brand = _humanizeToken(vehicle.brand);
    final model = _humanizeToken(vehicle.model);
    if (brand.isNotEmpty && model.isNotEmpty) {
      return '$brand $model';
    }
    if (brand.isNotEmpty) {
      return brand;
    }
    if (model.isNotEmpty) {
      return model;
    }
    final fallback = _extractFromChassis(vehicle);
    if (fallback.isNotEmpty) {
      return fallback;
    }
    return vehicle.isTrailer ? 'Owned Trailer' : 'Owned Truck';
  }

  static String subtitle(VehicleSummary vehicle) {
    final chassis = accessoryLeaf(vehicle, 'chassis');
    final cabin = accessoryLeaf(vehicle, 'cabin');
    final parts = <String>[
      ?chassis,
      ?cabin,
      if (vehicle.licensePlate != null && vehicle.licensePlate!.isNotEmpty)
        vehicle.licensePlate!,
    ];
    if (parts.isEmpty) {
      return vehicle.unitId;
    }
    return parts.join(' · ');
  }

  static String? accessoryLeaf(VehicleSummary vehicle, String slotCategory) {
    for (final acc in vehicle.accessories) {
      if (acc.slotCategory == slotCategory) {
        return leafName(acc.dataPath);
      }
    }
    return null;
  }

  static String leafName(String dataPath) {
    final clean = dataPath.replaceAll('\\', '/');
    final file = clean.split('/').last;
    return file.endsWith('.sii') ? file.substring(0, file.length - 4) : file;
  }

  static Color paintSwatchColor(VehicleSummary vehicle) {
    for (final acc in vehicle.accessories) {
      if (acc.unitType == 'vehicle_paint_job_accessory' ||
          acc.slotCategory == 'paint_job') {
        final base = acc.baseColor ?? acc.maskRColor;
        if (base != null) {
          return rgbToColor(base);
        }
      }
    }
    return AppColors.surfaceVariant;
  }

  static Color rgbToColor(RgbColor rgb) {
    return Color.fromRGBO(
      (rgb.r.clamp(0.0, 1.0) * 255).round(),
      (rgb.g.clamp(0.0, 1.0) * 255).round(),
      (rgb.b.clamp(0.0, 1.0) * 255).round(),
      1.0,
    );
  }

  static List<String> stackedSlots(VehicleSummary vehicle) {
    final counts = <String, int>{};
    for (final acc in vehicle.accessories) {
      counts[acc.slotCategory] = (counts[acc.slotCategory] ?? 0) + 1;
    }
    return counts.entries
        .where((e) => e.value > 1)
        .map((e) => e.key)
        .toList(growable: false);
  }

  static int stackedAccessoryCount(VehicleSummary vehicle) {
    return vehicle.accessories.where((a) => a.isStacked).length;
  }

  static bool hasHybridParts(VehicleSummary vehicle) {
    if (stackedAccessoryCount(vehicle) > 0) {
      return true;
    }
    final brandToken = vehicle.brand?.toLowerCase();
    if (brandToken == null || brandToken.isEmpty) {
      return false;
    }
    for (final acc in vehicle.accessories) {
      final path = acc.dataPath.toLowerCase();
      final isTruckDef = path.contains('/def/vehicle/truck/');
      if (isTruckDef && !path.contains(brandToken)) {
        final segments = path.split('/');
        final idx = segments.indexOf('truck');
        if (idx >= 0 && idx + 1 < segments.length) {
          final partBrand = segments[idx + 1];
          if (!partBrand.startsWith(brandToken.split('.').first)) {
            return true;
          }
        }
      }
    }
    return false;
  }

  static String _extractFromChassis(VehicleSummary vehicle) {
    for (final acc in vehicle.accessories) {
      if (acc.slotCategory == 'chassis' || acc.slotCategory == 'cabin') {
        final segs = acc.dataPath.replaceAll('\\', '/').split('/');
        final idx = segs.indexOf(vehicle.isTrailer ? 'trailer_owned' : 'truck');
        if (idx >= 0 && idx + 1 < segs.length) {
          return _humanizeToken(segs[idx + 1]);
        }
      }
    }
    return '';
  }

  static String _humanizeToken(String? raw) {
    if (raw == null || raw.trim().isEmpty) {
      return '';
    }
    return raw
        .trim()
        .replaceAll('.', ' ')
        .replaceAll('_', ' ')
        .split(RegExp(r'\s+'))
        .where((w) => w.isNotEmpty)
        .map((w) => w.length <= 3 ? w.toUpperCase() : '${w[0].toUpperCase()}${w.substring(1)}')
        .join(' ');
  }
}
