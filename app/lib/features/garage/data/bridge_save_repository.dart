import '../../../bridge/api/save.dart' as frb;
import '../../profile/data/bridge_profile_repository.dart';
import 'garage_models.dart';
import 'save_repository.dart';

/// Production [SaveRepository] backed by `flutter_rust_bridge` v2 and `sii_codec`.
class BridgeSaveRepository implements SaveRepository {
  const BridgeSaveRepository();

  @override
  Future<SaveSession> openSave({required String gameSiiPath}) async {
    final dto = await frb.openSaveApi(gameSiiPath: gameSiiPath);
    return SaveSession(
      sessionId: dto.sessionId,
      gameSiiPath: dto.gameSiiPath,
      sourceFormat: dto.sourceFormat,
      playerUnitId: dto.playerUnitId,
      assignedTruckId: dto.assignedTruckId,
      myTruckId: dto.myTruckId,
      myTrailerId: dto.myTrailerId,
      trucks: dto.trucks.map(_mapVehicle).toList(growable: false),
      trailers: dto.trailers.map(_mapVehicle).toList(growable: false),
      totalUnits: dto.totalUnits,
      integrity: _mapIntegrity(dto.integrity),
    );
  }

  @override
  Future<void> closeSaveSession({required String sessionId}) {
    return frb.closeSaveSessionApi(sessionId: sessionId);
  }

  @override
  Future<SaveMutation> addAccessory({
    required String sessionId,
    required String vehicleId,
    required String unitType,
    required String dataPath,
    RgbColor? paintColor,
    String? paintColorRaw,
    int? refund,
    List<SlotHookupPair> hookups = const [],
  }) async {
    final dto = await frb.addAccessoryApi(
      sessionId: sessionId,
      vehicleId: vehicleId,
      unitType: unitType,
      dataPath: dataPath,
      paintColor: paintColor == null ? null : _toRgbDto(paintColor),
      paintColorRaw: paintColorRaw,
      refund: refund,
      hookups: hookups.map(_toHookupDto).toList(growable: false),
    );
    return _mapMutation(dto);
  }

  @override
  Future<SaveMutation> updateAccessory({
    required String sessionId,
    required String vehicleId,
    required String accessoryId,
    String? dataPath,
    RgbColor? paintColor,
    bool clearPaintColor = false,
    int? refund,
    bool clearRefund = false,
    List<SlotHookupPair>? hookups,
  }) async {
    final dto = await frb.updateAccessoryApi(
      sessionId: sessionId,
      vehicleId: vehicleId,
      accessoryId: accessoryId,
      dataPath: dataPath,
      paintColor: paintColor == null ? null : _toRgbDto(paintColor),
      clearPaintColor: clearPaintColor,
      refund: refund,
      clearRefund: clearRefund,
      hookups: hookups?.map(_toHookupDto).toList(growable: false),
    );
    return _mapMutation(dto);
  }

  @override
  Future<SaveMutation> removeAccessory({
    required String sessionId,
    required String vehicleId,
    required String accessoryId,
  }) async {
    final dto = await frb.removeAccessoryApi(
      sessionId: sessionId,
      vehicleId: vehicleId,
      accessoryId: accessoryId,
    );
    return _mapMutation(dto);
  }

  @override
  Future<SaveMutation> updatePaintJob({
    required String sessionId,
    required String vehicleId,
    String? dataPath,
    RgbColor? baseColor,
    RgbColor? flipColor,
    RgbColor? flakeColor,
    RgbColor? maskRColor,
    RgbColor? maskGColor,
    RgbColor? maskBColor,
  }) async {
    final dto = await frb.updatePaintJobApi(
      sessionId: sessionId,
      vehicleId: vehicleId,
      dataPath: dataPath,
      baseColor: baseColor == null ? null : _toRgbDto(baseColor),
      flipColor: flipColor == null ? null : _toRgbDto(flipColor),
      flakeColor: flakeColor == null ? null : _toRgbDto(flakeColor),
      maskRColor: maskRColor == null ? null : _toRgbDto(maskRColor),
      maskGColor: maskGColor == null ? null : _toRgbDto(maskGColor),
      maskBColor: maskBColor == null ? null : _toRgbDto(maskBColor),
    );
    return _mapMutation(dto);
  }

  @override
  Future<SnippetImportResult> importSnippet({
    required String sessionId,
    required String vehicleId,
    required String snippetText,
  }) async {
    final dto = await frb.importSnippetApi(
      sessionId: sessionId,
      vehicleId: vehicleId,
      snippetText: snippetText,
    );
    return SnippetImportResult(
      mutation: _mapMutation(dto.mutation),
      importedUnitIds: dto.importedUnitIds,
      oldIds: dto.oldIds,
      slotCategories: dto.slotCategories,
      stackedSlots: dto.stackedSlots,
    );
  }

  @override
  Future<String> exportSnippet({
    required String sessionId,
    required String vehicleId,
    List<String> accessoryIds = const [],
  }) {
    return frb.exportSnippetApi(
      sessionId: sessionId,
      vehicleId: vehicleId,
      accessoryIds: accessoryIds,
    );
  }

  @override
  Future<SaveMutation> undoEdit({required String sessionId}) async {
    return _mapMutation(await frb.undoSaveEditApi(sessionId: sessionId));
  }

  @override
  Future<SaveMutation> redoEdit({required String sessionId}) async {
    return _mapMutation(await frb.redoSaveEditApi(sessionId: sessionId));
  }

  @override
  Future<IntegrityReport> verifyIntegrity({required String sessionId}) async {
    return _mapIntegrity(
      await frb.verifySaveIntegrityApi(sessionId: sessionId),
    );
  }

  @override
  Future<SaveCommitResult> backupAndSave({
    required String sessionId,
    String? backupRoot,
    required String profileId,
    required String saveId,
    String reason = 'editor_save',
  }) async {
    final dto = await frb.backupAndSaveApi(
      sessionId: sessionId,
      backupRoot: backupRoot,
      profileId: profileId,
      saveId: saveId,
      reason: reason,
    );
    return SaveCommitResult(
      backup: mapBackupEntryDto(dto.backup),
      integrity: _mapIntegrity(dto.integrity),
      targetGameSii: dto.targetGameSii,
    );
  }

  SaveMutation _mapMutation(frb.SaveMutationDto dto) {
    return SaveMutation(
      vehicle: _mapVehicle(dto.vehicle),
      createdUnitId: dto.createdUnitId,
      dirty: dto.dirty,
      canUndo: dto.canUndo,
      canRedo: dto.canRedo,
      undoCount: dto.undoCount,
      redoCount: dto.redoCount,
      lastActionLabel: dto.lastActionLabel,
    );
  }

  VehicleSummary _mapVehicle(frb.VehicleSummaryDto dto) {
    return VehicleSummary(
      unitId: dto.unitId,
      unitType: dto.unitType,
      isTrailer: dto.isTrailer,
      isAssigned: dto.isAssigned,
      isPlayerVehicle: dto.isPlayerVehicle,
      brand: dto.brand,
      model: dto.model,
      licensePlate: dto.licensePlate,
      odometer: dto.odometer?.toInt(),
      accessories: dto.accessories.map(_mapAccessory).toList(growable: false),
    );
  }

  AccessorySummary _mapAccessory(frb.AccessorySummaryDto dto) {
    return AccessorySummary(
      accessoryIndex: dto.accessoryIndex,
      unitId: dto.unitId,
      unitType: dto.unitType,
      slotCategory: dto.slotCategory,
      dataPath: dto.dataPath,
      isInterior: dto.isInterior,
      stackIndex: dto.stackIndex,
      stackCount: dto.stackCount,
      paintColor: dto.paintColor == null ? null : _mapRgb(dto.paintColor!),
      paintColorRaw: dto.paintColorRaw,
      refund: dto.refund?.toInt(),
      slots: dto.slots
          .map(
            (s) => SlotHookupPair(
              index: s.index,
              slotName: s.slotName,
              slotHookup: s.slotHookup,
            ),
          )
          .toList(growable: false),
      baseColor: dto.baseColor == null ? null : _mapRgb(dto.baseColor!),
      flipColor: dto.flipColor == null ? null : _mapRgb(dto.flipColor!),
      flakeColor: dto.flakeColor == null ? null : _mapRgb(dto.flakeColor!),
      maskRColor: dto.maskRColor == null ? null : _mapRgb(dto.maskRColor!),
      maskGColor: dto.maskGColor == null ? null : _mapRgb(dto.maskGColor!),
      maskBColor: dto.maskBColor == null ? null : _mapRgb(dto.maskBColor!),
      offset: dto.offset,
    );
  }

  IntegrityReport _mapIntegrity(frb.IntegrityReportDto dto) {
    return IntegrityReport(
      ok: dto.ok,
      errors: dto.errors,
      warnings: dto.warnings,
      vehiclesChecked: dto.vehiclesChecked,
      trailersChecked: dto.trailersChecked,
      accessoriesChecked: dto.accessoriesChecked,
    );
  }

  RgbColor _mapRgb(frb.RgbColorDto dto) => RgbColor(r: dto.r, g: dto.g, b: dto.b);

  frb.RgbColorDto _toRgbDto(RgbColor c) => frb.RgbColorDto(r: c.r, g: c.g, b: c.b);

  frb.SlotHookupPairDto _toHookupDto(SlotHookupPair p) => frb.SlotHookupPairDto(
        index: p.index,
        slotName: p.slotName,
        slotHookup: p.slotHookup,
      );
}
