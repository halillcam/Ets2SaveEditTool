import 'dart:convert';

import 'package:equatable/equatable.dart';

import '../../catalog/data/catalog_models.dart';
import '../../garage/data/garage_models.dart';

/// Temporary 3D try-on preview state before committing to the save AST.
class TryOnPreview extends Equatable {
  const TryOnPreview({
    required this.item,
    required this.slotCategory,
    required this.tempPreviewUnitId,
    this.replaceTargetUnitId,
    this.hasExistingInSlot = false,
  });

  final CatalogItem item;
  final String slotCategory;
  final String tempPreviewUnitId;
  final String? replaceTargetUnitId;
  final bool hasExistingInSlot;

  @override
  List<Object?> get props => [
        item,
        slotCategory,
        tempPreviewUnitId,
        replaceTargetUnitId,
        hasExistingInSlot,
      ];
}

/// Non-blocking TruckersMP compatibility warning badge entry.
class TruckersMpWarning extends Equatable {
  const TruckersMpWarning({
    required this.label,
    required this.detail,
  });

  final String label;
  final String detail;

  @override
  List<Object?> get props => [label, detail];
}

/// Builds `schema_version: 1` JSON documents matching `scs_archive::presets::PresetCollection`.
abstract final class PresetJsonCodec {
  static const int schemaVersion = 1;

  static String encodeVehicleCombo({
    required VehicleSummary vehicle,
    required String name,
    String description = '',
    bool truckersmpCompatible = false,
  }) {
    final safeId = _slugify(name.trim().isEmpty ? vehicle.unitId : name);
    final brand = (vehicle.brand != null && vehicle.brand!.isNotEmpty)
        ? vehicle.brand!
        : _deriveBrand(vehicle);
    final parts = <Map<String, Object?>>[];
    String? paintPath;

    for (final acc in vehicle.accessories) {
      if (acc.unitType == 'vehicle_paint_job_accessory' ||
          acc.slotCategory == 'paint_job') {
        paintPath ??= acc.dataPath;
        continue;
      }
      if (acc.unitType != 'vehicle_addon_accessory') {
        continue;
      }
      parts.add({
        'slot': acc.slotCategory,
        'data_path': acc.dataPath,
        'source_brand': _extractPathBrand(acc.dataPath),
        if (acc.isStacked) 'note': 'stacked',
      });
    }

    final payload = <String, Object?>{
      'schema_version': schemaVersion,
      'presets': [
        {
          'id': safeId,
          'name': name.trim().isEmpty ? 'Exported Combo' : name.trim(),
          'description': description.trim(),
          'category': 'hybrid',
          'vehicle_kind': vehicle.isTrailer ? 'trailer_owned' : 'truck',
          'target_brand': brand,
          'truckersmp_compatible': truckersmpCompatible,
          'tags': vehicle.isTrailer
              ? const ['trailer', 'custom']
              : const ['truck', 'custom'],
          'parts': parts,
          if (paintPath != null && paintPath.startsWith('/'))
            'paint': {'data_path': paintPath},
        },
      ],
    };
    return const JsonEncoder.withIndent('  ').convert(payload);
  }

  static String _slugify(String raw) {
    final out = raw
        .toLowerCase()
        .replaceAll(RegExp(r'[^a-z0-9]+'), '_')
        .replaceAll(RegExp(r'^_+|_+$'), '');
    return out.isEmpty ? 'custom_combo' : out;
  }

  static String _deriveBrand(VehicleSummary vehicle) {
    for (final acc in vehicle.accessories) {
      final b = _extractPathBrand(acc.dataPath);
      if (b != null && b.isNotEmpty) {
        return b;
      }
    }
    return vehicle.isTrailer ? 'trailer' : 'truck';
  }

  static String? _extractPathBrand(String dataPath) {
    final segs = dataPath.replaceAll('\\', '/').split('/');
    for (final root in const ['truck', 'trailer_owned', 'trailer']) {
      final idx = segs.indexOf(root);
      if (idx >= 0 && idx + 1 < segs.length) {
        return segs[idx + 1];
      }
    }
    return null;
  }
}
