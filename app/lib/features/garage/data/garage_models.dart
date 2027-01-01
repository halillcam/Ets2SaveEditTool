import 'package:equatable/equatable.dart';

import '../../profile/data/profile_models.dart';

/// Immutable RGB float triplet (0.0..1.0+, supports IEEE-754 hex float values).
class RgbColor extends Equatable {
  const RgbColor({
    required this.r,
    required this.g,
    required this.b,
  });

  final double r;
  final double g;
  final double b;

  @override
  List<Object?> get props => [r, g, b];
}

/// One paired `slot_name[i] <-> slot_hookup[i]` entry.
class SlotHookupPair extends Equatable {
  const SlotHookupPair({
    required this.index,
    required this.slotName,
    required this.slotHookup,
  });

  final int index;
  final String slotName;
  final String slotHookup;

  @override
  List<Object?> get props => [index, slotName, slotHookup];
}

/// Extracted metadata for one vehicle or trailer accessory.
class AccessorySummary extends Equatable {
  const AccessorySummary({
    required this.accessoryIndex,
    required this.unitId,
    required this.unitType,
    required this.slotCategory,
    required this.dataPath,
    required this.isInterior,
    required this.stackIndex,
    required this.stackCount,
    this.paintColor,
    this.paintColorRaw,
    this.refund,
    this.slots = const [],
    this.baseColor,
    this.flipColor,
    this.flakeColor,
    this.maskRColor,
    this.maskGColor,
    this.maskBColor,
    this.offset,
  });

  final int accessoryIndex;
  final String unitId;
  final String unitType;
  final String slotCategory;
  final String dataPath;
  final bool isInterior;
  final int stackIndex;
  final int stackCount;
  final RgbColor? paintColor;
  final String? paintColorRaw;
  final int? refund;
  final List<SlotHookupPair> slots;
  final RgbColor? baseColor;
  final RgbColor? flipColor;
  final RgbColor? flakeColor;
  final RgbColor? maskRColor;
  final RgbColor? maskGColor;
  final RgbColor? maskBColor;
  final int? offset;

  bool get isStacked => stackCount > 1;

  @override
  List<Object?> get props => [
        accessoryIndex,
        unitId,
        unitType,
        slotCategory,
        dataPath,
        isInterior,
        stackIndex,
        stackCount,
        paintColor,
        paintColorRaw,
        refund,
        slots,
        baseColor,
        flipColor,
        flakeColor,
        maskRColor,
        maskGColor,
        maskBColor,
        offset,
      ];
}

/// Summary for a single truck or trailer extracted from `player`.
class VehicleSummary extends Equatable {
  const VehicleSummary({
    required this.unitId,
    required this.unitType,
    required this.isTrailer,
    required this.isAssigned,
    required this.isPlayerVehicle,
    this.brand,
    this.model,
    this.licensePlate,
    this.odometer,
    this.accessories = const [],
  });

  final String unitId;
  final String unitType;
  final bool isTrailer;
  final bool isAssigned;
  final bool isPlayerVehicle;
  final String? brand;
  final String? model;
  final String? licensePlate;
  final int? odometer;
  final List<AccessorySummary> accessories;

  @override
  List<Object?> get props => [
        unitId,
        unitType,
        isTrailer,
        isAssigned,
        isPlayerVehicle,
        brand,
        model,
        licensePlate,
        odometer,
        accessories,
      ];
}

/// Reference integrity check summary for a save document.
class IntegrityReport extends Equatable {
  const IntegrityReport({
    required this.ok,
    this.errors = const [],
    this.warnings = const [],
    required this.vehiclesChecked,
    required this.trailersChecked,
    required this.accessoriesChecked,
  });

  final bool ok;
  final List<String> errors;
  final List<String> warnings;
  final int vehiclesChecked;
  final int trailersChecked;
  final int accessoriesChecked;

  @override
  List<Object?> get props => [
        ok,
        errors,
        warnings,
        vehiclesChecked,
        trailersChecked,
        accessoriesChecked,
      ];
}

/// Open save editing session metadata returned by the Rust backend.
class SaveSession extends Equatable {
  const SaveSession({
    required this.sessionId,
    required this.gameSiiPath,
    required this.sourceFormat,
    this.playerUnitId,
    this.assignedTruckId,
    this.myTruckId,
    this.myTrailerId,
    required this.trucks,
    required this.trailers,
    required this.totalUnits,
    required this.integrity,
  });

  final String sessionId;
  final String gameSiiPath;
  final String sourceFormat;
  final String? playerUnitId;
  final String? assignedTruckId;
  final String? myTruckId;
  final String? myTrailerId;
  final List<VehicleSummary> trucks;
  final List<VehicleSummary> trailers;
  final int totalUnits;
  final IntegrityReport integrity;

  @override
  List<Object?> get props => [
        sessionId,
        gameSiiPath,
        sourceFormat,
        playerUnitId,
        assignedTruckId,
        myTruckId,
        myTrailerId,
        trucks,
        trailers,
        totalUnits,
        integrity,
      ];
}

/// Result of any mutating editor call including updated Undo/Redo metadata.
class SaveMutation extends Equatable {
  const SaveMutation({
    required this.vehicle,
    this.createdUnitId,
    required this.dirty,
    required this.canUndo,
    required this.canRedo,
    required this.undoCount,
    required this.redoCount,
    this.lastActionLabel,
  });

  final VehicleSummary vehicle;
  final String? createdUnitId;
  final bool dirty;
  final bool canUndo;
  final bool canRedo;
  final int undoCount;
  final int redoCount;
  final String? lastActionLabel;

  @override
  List<Object?> get props => [
        vehicle,
        createdUnitId,
        dirty,
        canUndo,
        canRedo,
        undoCount,
        redoCount,
        lastActionLabel,
      ];
}

/// Result of importing community SII accessory snippet blocks.
class SnippetImportResult extends Equatable {
  const SnippetImportResult({
    required this.mutation,
    required this.importedUnitIds,
    required this.oldIds,
    required this.slotCategories,
    required this.stackedSlots,
  });

  final SaveMutation mutation;
  final List<String> importedUnitIds;
  final List<String> oldIds;
  final List<String> slotCategories;
  final List<String> stackedSlots;

  @override
  List<Object?> get props => [
        mutation,
        importedUnitIds,
        oldIds,
        slotCategories,
        stackedSlots,
      ];
}

/// Outcome of automatic backup + atomic save.
class SaveCommitResult extends Equatable {
  const SaveCommitResult({
    required this.backup,
    required this.integrity,
    required this.targetGameSii,
  });

  final BackupEntry backup;
  final IntegrityReport integrity;
  final String targetGameSii;

  @override
  List<Object?> get props => [backup, integrity, targetGameSii];
}
