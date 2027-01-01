import 'dart:typed_data';

import 'package:irondash_engine_context/irondash_engine_context.dart';

import '../../../bridge/api/viewport.dart' as frb;
import 'viewport_repository.dart';

/// Production [ViewportRepository] backed by `flutter_rust_bridge` v2 and `wgpu` DX12.
class BridgeViewportRepository implements ViewportRepository {
  const BridgeViewportRepository();

  @override
  Future<int> initialize({required int width, required int height}) async {
    final engineHandle = await EngineContext.instance.getEngineHandle();
    final textureId = frb.initViewport(
      engineHandle: engineHandle,
      width: width,
      height: height,
    );
    return textureId;
  }

  @override
  Future<void> resize({required int width, required int height}) async {
    frb.resizeViewport(width: width, height: height);
  }

  @override
  Future<void> orbit({required double deltaX, required double deltaY}) async {
    frb.orbitCamera(deltaX: deltaX, deltaY: deltaY);
  }

  @override
  Future<void> pan({required double deltaX, required double deltaY}) async {
    frb.panCamera(deltaX: deltaX, deltaY: deltaY);
  }

  @override
  Future<void> zoom({required double scrollDelta}) async {
    frb.zoomCamera(scrollDelta: scrollDelta);
  }

  @override
  Future<void> resetCamera() async {
    frb.resetCamera();
  }

  @override
  Future<void> setCameraPreset(ViewportCameraPreset preset) async {
    frb.setCameraPreset(preset: _toPresetDto(preset));
  }

  @override
  Future<void> setCameraMode(ViewportCameraMode mode) async {
    frb.setCameraMode(mode: _toModeDto(mode));
  }

  @override
  Future<void> setShowLocators(bool show) async {
    frb.setShowLocators(show_: show);
  }

  @override
  Future<ViewportSceneStats> getSceneStats() async {
    final dto = frb.getViewportSceneStats();
    return ViewportSceneStats(
      hasLoadedVehicle: dto.hasLoadedVehicle,
      partCount: dto.partCount,
      drawCallCount: dto.drawCallCount,
      triangleCount: dto.triangleCount,
      locatorCount: dto.locatorCount,
      showLocators: dto.showLocators,
      cameraMode: _fromModeDto(dto.cameraMode),
      gpuTextureCount: dto.gpuTextureCount,
      gpuTextureBytes: dto.gpuTextureBytes.toInt(),
      gpuTextureBudgetBytes: dto.gpuTextureBudgetBytes.toInt(),
      gpuMeshCount: dto.gpuMeshCount,
      gpuMeshBytes: dto.gpuMeshBytes.toInt(),
      gpuMeshBudgetBytes: dto.gpuMeshBudgetBytes.toInt(),
      gpuCacheHits: dto.gpuCacheHits.toInt(),
      gpuCacheMisses: dto.gpuCacheMisses.toInt(),
      gpuCacheEvictions: dto.gpuCacheEvictions.toInt(),
      bcCompressionSupported: dto.bcCompressionSupported,
      cpuCacheBytes: dto.cpuCacheBytes.toInt(),
      cpuCacheHits: dto.cpuCacheHits.toInt(),
      cpuCacheMisses: dto.cpuCacheMisses.toInt(),
      cpuCacheEvictions: dto.cpuCacheEvictions.toInt(),
      hookupDefsIndexed: dto.hookupDefsIndexed,
    );
  }

  @override
  Future<int> configureAssets({String? ets2Dir, String? modsDir}) async {
    return frb.configureViewportAssets(ets2Dir: ets2Dir, modsDir: modsDir);
  }

  @override
  Future<ViewportAssemblyReport> loadVehicleFromSave({
    required String gameSiiPath,
    String? vehicleUnitId,
    String? ets2Dir,
    String? modsDir,
  }) async {
    final dto = frb.loadVehicleFromSave(
      gameSiiPath: gameSiiPath,
      vehicleUnitId: vehicleUnitId,
      ets2Dir: ets2Dir,
      modsDir: modsDir,
    );
    return ViewportAssemblyReport(
      vehicleId: dto.vehicleId,
      mountedParts: dto.mountedParts,
      mountedHookups: dto.mountedHookups,
      drawCalls: dto.drawCalls,
      locatorCount: dto.locatorCount,
      missingAssets: dto.missingAssets,
      elapsedMs: dto.elapsedMs,
    );
  }

  @override
  Future<ViewportPartMountReport> mountAccessory(
    ViewportAccessoryInput accessory,
  ) async {
    final dto = frb.mountViewportAccessory(
      accessory: _toAccessoryDto(accessory),
    );
    return _fromPartReportDto(dto);
  }

  @override
  Future<ViewportPartMountReport> replaceAccessory({
    required String oldUnitId,
    required ViewportAccessoryInput newAccessory,
  }) async {
    final dto = frb.replaceViewportAccessory(
      oldUnitId: oldUnitId,
      newAccessory: _toAccessoryDto(newAccessory),
    );
    return _fromPartReportDto(dto);
  }

  @override
  Future<int> removeAccessory(String unitId) async {
    return frb.removeViewportAccessory(unitId: unitId);
  }

  @override
  Future<void> updatePaint(ViewportPaintUpdate request) async {
    frb.updateViewportPaint(
      request: frb.ViewportPaintUpdateDto(
        paintDataPath: request.paintDataPath,
        baseColor: _toFloat32List(request.baseColor),
        flipColor: _toFloat32List(request.flipColor),
        flakeColor: _toFloat32List(request.flakeColor),
        maskRColor: _toFloat32List(request.maskRColor),
        maskGColor: _toFloat32List(request.maskGColor),
        maskBColor: _toFloat32List(request.maskBColor),
      ),
    );
  }

  @override
  Future<int> updateAccessoryTint({
    required String unitId,
    List<double>? paintColor,
  }) async {
    return frb.updateViewportAccessoryTint(
      unitId: unitId,
      paintColor: _toFloat32List(paintColor),
    );
  }

  @override
  Future<void> clearScene() async {
    frb.clearViewportScene();
  }

  @override
  Future<void> clearCaches() async {
    frb.clearViewportCaches();
  }

  @override
  Future<List<ViewportSlotPin>> getProjectedSlotPins() async {
    final dtos = frb.getProjectedSlotPins();
    return dtos
        .map(
          (dto) => ViewportSlotPin(
            slotCategory: dto.slotCategory,
            locatorName: dto.locatorName,
            u: dto.u,
            v: dto.v,
            depth: dto.depth,
            inFront: dto.inFront,
            isInterior: dto.isInterior,
            mountedCount: dto.mountedCount,
            isStacked: dto.isStacked,
          ),
        )
        .toList(growable: false);
  }

  @override
  Future<List<ViewportHookupPin>> getProjectedHookupPins(String unitId) async {
    final dtos = frb.getProjectedHookupPins(unitId: unitId);
    return dtos
        .map(
          (dto) => ViewportHookupPin(
            ownerUnitId: dto.ownerUnitId,
            slotName: dto.slotName,
            u: dto.u,
            v: dto.v,
            depth: dto.depth,
            inFront: dto.inFront,
            attachedHookup: dto.attachedHookup,
          ),
        )
        .toList(growable: false);
  }

  @override
  Future<ViewportMetrics> tickAndGetMetrics() async {
    final dto = frb.tickViewportFrame();
    return ViewportMetrics(
      fps: dto.fps,
      frameTimeMs: dto.frameTimeMs,
      frameCount: dto.frameCount.toInt(),
      width: dto.width,
      height: dto.height,
      backendName: dto.backendName,
      adapterName: dto.adapterName,
    );
  }

  @override
  Future<void> dispose() async {
    frb.disposeViewport();
  }

  static frb.ViewportCameraPresetDto _toPresetDto(ViewportCameraPreset preset) {
    return switch (preset) {
      ViewportCameraPreset.front => frb.ViewportCameraPresetDto.front,
      ViewportCameraPreset.rear => frb.ViewportCameraPresetDto.rear,
      ViewportCameraPreset.left => frb.ViewportCameraPresetDto.left,
      ViewportCameraPreset.right => frb.ViewportCameraPresetDto.right,
      ViewportCameraPreset.top => frb.ViewportCameraPresetDto.top,
      ViewportCameraPreset.isometric => frb.ViewportCameraPresetDto.isometric,
      ViewportCameraPreset.interior => frb.ViewportCameraPresetDto.interior,
    };
  }

  static frb.ViewportCameraModeDto _toModeDto(ViewportCameraMode mode) {
    return switch (mode) {
      ViewportCameraMode.exterior => frb.ViewportCameraModeDto.exterior,
      ViewportCameraMode.interior => frb.ViewportCameraModeDto.interior,
    };
  }

  static ViewportCameraMode _fromModeDto(frb.ViewportCameraModeDto mode) {
    return switch (mode) {
      frb.ViewportCameraModeDto.exterior => ViewportCameraMode.exterior,
      frb.ViewportCameraModeDto.interior => ViewportCameraMode.interior,
    };
  }

  static frb.ViewportAccessoryInputDto _toAccessoryDto(
    ViewportAccessoryInput input,
  ) {
    return frb.ViewportAccessoryInputDto(
      unitId: input.unitId,
      slotCategory: input.slotCategory,
      dataPath: input.dataPath,
      isInterior: input.isInterior,
      paintColor: _toFloat32List(input.paintColor),
      slots: input.slots
          .map(
            (pair) => frb.ViewportHookupInputDto(
              slotName: pair.slotName,
              slotHookup: pair.slotHookup,
            ),
          )
          .toList(growable: false),
    );
  }

  static ViewportPartMountReport _fromPartReportDto(
    frb.ViewportPartMountReportDto dto,
  ) {
    return ViewportPartMountReport(
      partId: dto.partId,
      slotCategory: dto.slotCategory,
      drawCallsAdded: dto.drawCallsAdded,
      hookupsMounted: dto.hookupsMounted,
      elapsedMs: dto.elapsedMs,
    );
  }

  static Float32List? _toFloat32List(List<double>? values) {
    if (values == null) {
      return null;
    }
    return Float32List.fromList(values);
  }
}
