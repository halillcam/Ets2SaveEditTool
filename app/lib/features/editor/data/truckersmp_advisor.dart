import '../../garage/data/garage_models.dart';
import 'editor_models.dart';

/// Pure non-blocking heuristic checking stacked slots, cross-brand parts, and hookup density.
abstract final class TruckersMpAdvisor {
  static const int maxSingleLayerHookups = 16;
  static const int maxTotalHookups = 40;

  static List<TruckersMpWarning> analyze(VehicleSummary? vehicle) {
    if (vehicle == null) {
      return const [];
    }

    final warnings = <TruckersMpWarning>[];
    final slotCounts = <String, int>{};
    var totalHookups = 0;
    var heavyLayerFound = false;
    var crossBrandFound = false;
    final vehicleBrandRoot = _brandRoot(vehicle);

    for (final acc in vehicle.accessories) {
      if (acc.unitType == 'vehicle_paint_job_accessory' ||
          acc.slotCategory == 'paint_job') {
        continue;
      }
      if (acc.unitType == 'vehicle_addon_accessory') {
        final key = acc.slotCategory.toLowerCase();
        slotCounts[key] = (slotCounts[key] ?? 0) + 1;
      }
      totalHookups += acc.slots.length;
      if (acc.slots.length > maxSingleLayerHookups) {
        heavyLayerFound = true;
      }

      if (vehicleBrandRoot != null && !vehicle.isTrailer) {
        final partRoot = _pathBrandRoot(acc.dataPath);
        if (partRoot != null && partRoot != vehicleBrandRoot) {
          crossBrandFound = true;
        }
      }
    }

    final stacked = slotCounts.entries
        .where((e) => e.value > 1)
        .map((e) => '${e.key} (${e.value}x)')
        .toList(growable: false);
    if (stacked.isNotEmpty) {
      warnings.add(
        TruckersMpWarning(
          label: 'TMP: Stacked (${stacked.length})',
          detail:
              'Multiple layers share the same slot: ${stacked.join(', ')}. '
              'Verify TruckersMP save-editing limits before multiplayer.',
        ),
      );
    }

    if (crossBrandFound) {
      warnings.add(
        const TruckersMpWarning(
          label: 'TMP: Cross-Brand',
          detail:
              'Vehicle mixes parts from multiple truck brands. Allowed in SP '
              'and some hybrid setups, but may trigger TMP rules.',
        ),
      );
    }

    if (heavyLayerFound || totalHookups > maxTotalHookups) {
      warnings.add(
        TruckersMpWarning(
          label: 'TMP: Hookups ($totalHookups)',
          detail:
              'High addon hookup count ($totalHookups total). Excessive lights '
              'or beacons can cause kick/moderation in TruckersMP.',
        ),
      );
    }

    return warnings;
  }

  static String? _brandRoot(VehicleSummary vehicle) {
    final raw = vehicle.brand?.toLowerCase().trim();
    if (raw != null && raw.isNotEmpty) {
      return raw.split('.').first;
    }
    for (final acc in vehicle.accessories) {
      if (acc.slotCategory == 'chassis' || acc.slotCategory == 'cabin') {
        final r = _pathBrandRoot(acc.dataPath);
        if (r != null) {
          return r;
        }
      }
    }
    return null;
  }

  static String? _pathBrandRoot(String dataPath) {
    final segs = dataPath.replaceAll('\\', '/').toLowerCase().split('/');
    final idx = segs.indexOf('truck');
    if (idx >= 0 && idx + 1 < segs.length) {
      final token = segs[idx + 1];
      if (token.isNotEmpty && !token.endsWith('.sii')) {
        return token.split('.').first;
      }
    }
    return null;
  }
}
