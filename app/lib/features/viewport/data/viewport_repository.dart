import 'package:equatable/equatable.dart';

/// Quick camera angles supported by the 3D viewport.
enum ViewportCameraPreset {
  front,
  rear,
  left,
  right,
  top,
  isometric,
  interior,
}

/// Exterior truck inspection vs interior cabin inspection mode.
enum ViewportCameraMode {
  exterior,
  interior,
}

/// Frame timing and backend status snapshot returned by the native renderer.
class ViewportMetrics extends Equatable {
  const ViewportMetrics({
    required this.fps,
    required this.frameTimeMs,
    required this.frameCount,
    required this.width,
    required this.height,
    required this.backendName,
    required this.adapterName,
  });

  final double fps;
  final double frameTimeMs;
  final int frameCount;
  final int width;
  final int height;
  final String backendName;
  final String adapterName;

  @override
  List<Object?> get props => [
        fps,
        frameTimeMs,
        frameCount,
        width,
        height,
        backendName,
        adapterName,
      ];
}

/// Scene geometry, locator overlay, and CPU/GPU LRU cache telemetry.
class ViewportSceneStats extends Equatable {
  const ViewportSceneStats({
    required this.hasLoadedVehicle,
    required this.partCount,
    required this.drawCallCount,
    required this.triangleCount,
    required this.locatorCount,
    required this.showLocators,
    required this.cameraMode,
    required this.gpuTextureCount,
    required this.gpuTextureBytes,
    required this.gpuTextureBudgetBytes,
    required this.gpuMeshCount,
    required this.gpuMeshBytes,
    required this.gpuMeshBudgetBytes,
    required this.gpuCacheHits,
    required this.gpuCacheMisses,
    required this.gpuCacheEvictions,
    required this.bcCompressionSupported,
    required this.cpuCacheBytes,
    required this.cpuCacheHits,
    required this.cpuCacheMisses,
    required this.cpuCacheEvictions,
    required this.hookupDefsIndexed,
  });

  final bool hasLoadedVehicle;
  final int partCount;
  final int drawCallCount;
  final int triangleCount;
  final int locatorCount;
  final bool showLocators;
  final ViewportCameraMode cameraMode;
  final int gpuTextureCount;
  final int gpuTextureBytes;
  final int gpuTextureBudgetBytes;
  final int gpuMeshCount;
  final int gpuMeshBytes;
  final int gpuMeshBudgetBytes;
  final int gpuCacheHits;
  final int gpuCacheMisses;
  final int gpuCacheEvictions;
  final bool bcCompressionSupported;
  final int cpuCacheBytes;
  final int cpuCacheHits;
  final int cpuCacheMisses;
  final int cpuCacheEvictions;
  final int hookupDefsIndexed;

  int get totalGpuBytes => gpuTextureBytes + gpuMeshBytes;

  @override
  List<Object?> get props => [
        hasLoadedVehicle,
        partCount,
        drawCallCount,
        triangleCount,
        locatorCount,
        showLocators,
        cameraMode,
        gpuTextureCount,
        gpuTextureBytes,
        gpuTextureBudgetBytes,
        gpuMeshCount,
        gpuMeshBytes,
        gpuMeshBudgetBytes,
        gpuCacheHits,
        gpuCacheMisses,
        gpuCacheEvictions,
        bcCompressionSupported,
        cpuCacheBytes,
        cpuCacheHits,
        cpuCacheMisses,
        cpuCacheEvictions,
        hookupDefsIndexed,
      ];
}

/// Screen-space projected interactive slot pin on the live 3D viewport.
class ViewportSlotPin extends Equatable {
  const ViewportSlotPin({
    required this.slotCategory,
    required this.locatorName,
    required this.u,
    required this.v,
    required this.depth,
    required this.inFront,
    required this.isInterior,
    required this.mountedCount,
    required this.isStacked,
  });

  final String slotCategory;
  final String locatorName;
  final double u;
  final double v;
  final double depth;
  final bool inFront;
  final bool isInterior;
  final int mountedCount;
  final bool isStacked;

  @override
  List<Object?> get props => [
        slotCategory,
        locatorName,
        u,
        v,
        depth,
        inFront,
        isInterior,
        mountedCount,
        isStacked,
      ];
}

/// Screen-space projected sub-slot (`slot_0..N`) hookup pin strictly for one layer `unit_id`.
class ViewportHookupPin extends Equatable {
  const ViewportHookupPin({
    required this.ownerUnitId,
    required this.slotName,
    required this.u,
    required this.v,
    required this.depth,
    required this.inFront,
    this.attachedHookup,
  });

  final String ownerUnitId;
  final String slotName;
  final double u;
  final double v;
  final double depth;
  final bool inFront;
  final String? attachedHookup;

  bool get isOccupied => attachedHookup != null && attachedHookup!.isNotEmpty;

  @override
  List<Object?> get props => [
        ownerUnitId,
        slotName,
        u,
        v,
        depth,
        inFront,
        attachedHookup,
      ];
}

/// Summary returned after assembling a full vehicle from a save file.
class ViewportAssemblyReport extends Equatable {
  const ViewportAssemblyReport({
    required this.vehicleId,
    required this.mountedParts,
    required this.mountedHookups,
    required this.drawCalls,
    required this.locatorCount,
    required this.missingAssets,
    required this.elapsedMs,
  });

  final String vehicleId;
  final int mountedParts;
  final int mountedHookups;
  final int drawCalls;
  final int locatorCount;
  final List<String> missingAssets;
  final double elapsedMs;

  @override
  List<Object?> get props => [
        vehicleId,
        mountedParts,
        mountedHookups,
        drawCalls,
        locatorCount,
        missingAssets,
        elapsedMs,
      ];
}

/// Summary returned after incrementally mounting or replacing an accessory.
class ViewportPartMountReport extends Equatable {
  const ViewportPartMountReport({
    required this.partId,
    required this.slotCategory,
    required this.drawCallsAdded,
    required this.hookupsMounted,
    required this.elapsedMs,
  });

  final String partId;
  final String slotCategory;
  final int drawCallsAdded;
  final int hookupsMounted;
  final double elapsedMs;

  @override
  List<Object?> get props => [
        partId,
        slotCategory,
        drawCallsAdded,
        hookupsMounted,
        elapsedMs,
      ];
}

/// One `slot_name -> slot_hookup` attachment pair for live viewport preview.
class ViewportHookupInput extends Equatable {
  const ViewportHookupInput({
    required this.slotName,
    required this.slotHookup,
  });

  final String slotName;
  final String slotHookup;

  @override
  List<Object?> get props => [slotName, slotHookup];
}

/// Accessory descriptor for live `<50ms` viewport mount or replace.
class ViewportAccessoryInput extends Equatable {
  const ViewportAccessoryInput({
    required this.unitId,
    required this.slotCategory,
    required this.dataPath,
    this.isInterior = false,
    this.paintColor,
    this.slots = const [],
  });

  final String unitId;
  final String slotCategory;
  final String dataPath;
  final bool isInterior;
  final List<double>? paintColor;
  final List<ViewportHookupInput> slots;

  @override
  List<Object?> get props => [
        unitId,
        slotCategory,
        dataPath,
        isInterior,
        paintColor,
        slots,
      ];
}

/// Live `eut2.truckpaint` color/mask update request.
class ViewportPaintUpdate extends Equatable {
  const ViewportPaintUpdate({
    this.paintDataPath,
    this.baseColor,
    this.flipColor,
    this.flakeColor,
    this.maskRColor,
    this.maskGColor,
    this.maskBColor,
  });

  final String? paintDataPath;
  final List<double>? baseColor;
  final List<double>? flipColor;
  final List<double>? flakeColor;
  final List<double>? maskRColor;
  final List<double>? maskGColor;
  final List<double>? maskBColor;

  @override
  List<Object?> get props => [
        paintDataPath,
        baseColor,
        flipColor,
        flakeColor,
        maskRColor,
        maskGColor,
        maskBColor,
      ];
}

/// Abstract gateway between [ViewportCubit] and the Rust 3D rendering backend.
abstract class ViewportRepository {
  /// Initializes the native renderer and registers a shared Flutter texture.
  ///
  /// Returns the Flutter external texture ID to display in a `Texture` widget.
  Future<int> initialize({required int width, required int height});

  /// Resizes the GPU render target in physical pixels.
  Future<void> resize({required int width, required int height});

  /// Rotates the orbit camera by normalized pointer deltas.
  Future<void> orbit({required double deltaX, required double deltaY});

  /// Pans the orbit camera target along the camera plane.
  Future<void> pan({required double deltaX, required double deltaY});

  /// Zooms the orbit camera toward or away from its target.
  Future<void> zoom({required double scrollDelta});

  /// Restores the camera to its default framing.
  Future<void> resetCamera();

  /// Moves the camera to a named preset angle.
  Future<void> setCameraPreset(ViewportCameraPreset preset);

  /// Switches between exterior and interior cabin camera modes.
  Future<void> setCameraMode(ViewportCameraMode mode);

  /// Toggles visibility of 3D locator gizmos.
  Future<void> setShowLocators(bool show);

  /// Fetches current scene geometry and CPU/GPU LRU cache telemetry.
  Future<ViewportSceneStats> getSceneStats();

  /// Mounts the lazy ETS2 VFS archive stack and returns mounted archive count.
  Future<int> configureAssets({String? ets2Dir, String? modsDir});

  /// Loads a vehicle from a save file (read-only) and assembles it in 3D.
  Future<ViewportAssemblyReport> loadVehicleFromSave({
    required String gameSiiPath,
    String? vehicleUnitId,
    String? ets2Dir,
    String? modsDir,
  });

  /// Incrementally mounts an accessory (including cross-truck/hookups) into the scene.
  Future<ViewportPartMountReport> mountAccessory(
    ViewportAccessoryInput accessory,
  );

  /// Incrementally replaces `oldUnitId` with `newAccessory` in the scene.
  Future<ViewportPartMountReport> replaceAccessory({
    required String oldUnitId,
    required ViewportAccessoryInput newAccessory,
  });

  /// Removes all draw items for `unitId` from the scene and returns removed draw calls.
  Future<int> removeAccessory(String unitId);

  /// Updates `eut2.truckpaint` colors and optional mask texture in-place.
  Future<void> updatePaint(ViewportPaintUpdate request);

  /// Updates accessory-level `paint_color` tint on a mounted part.
  Future<int> updateAccessoryTint({
    required String unitId,
    List<double>? paintColor,
  });

  /// Clears the loaded ETS2 vehicle back to the fallback silhouette.
  Future<void> clearScene();

  /// Flushes CPU and GPU LRU asset caches.
  Future<void> clearCaches();

  /// Fetches screen-space projected interactive slot pins for the active camera mode.
  Future<List<ViewportSlotPin>> getProjectedSlotPins();

  /// Fetches screen-space projected `slot_0..N` hookup pins strictly for one layer `unitId`.
  Future<List<ViewportHookupPin>> getProjectedHookupPins(String unitId);

  /// Renders a frame when requested or fetches the latest telemetry snapshot.
  Future<ViewportMetrics> tickAndGetMetrics();

  /// Releases native GPU resources and unregisters the Flutter texture.
  Future<void> dispose();
}
