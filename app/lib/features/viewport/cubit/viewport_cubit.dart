import 'dart:async';

import 'package:flutter_bloc/flutter_bloc.dart';

import '../../../core/constants/app_sizes.dart';
import '../../profile/data/profile_models.dart';
import '../../profile/data/profile_repository.dart';
import '../data/viewport_repository.dart';
import 'viewport_state.dart';

/// Coordinates the lifecycle, resize events, camera gestures, live vehicle/part
/// assembly, and telemetry of the native 3D viewport.
class ViewportCubit extends Cubit<ViewportState> {
  ViewportCubit({
    required this._repository,
    this.profileRepository,
    this._frameInterval = const Duration(microseconds: 16667),
  }) : super(const ViewportState());

  final ViewportRepository _repository;
  final ProfileRepository? profileRepository;
  final Duration _frameInterval;

  Timer? _frameTimer;
  bool _isTickInFlight = false;
  bool _isDisposed = false;
  bool _frameLoopEnabled = true;

  /// Initializes the GPU renderer and starts the 60 FPS frame pump.
  Future<void> initialize({required int width, required int height}) async {
    if (state.status == ViewportStatus.initializing ||
        state.status == ViewportStatus.ready) {
      return;
    }

    final clampedWidth = _clampExtent(width);
    final clampedHeight = _clampExtent(height);

    emit(
      state.copyWith(
        status: ViewportStatus.initializing,
        width: clampedWidth,
        height: clampedHeight,
        clearError: true,
      ),
    );

    try {
      final textureId = await _repository.initialize(
        width: clampedWidth,
        height: clampedHeight,
      );
      if (isClosed || _isDisposed) {
        return;
      }

      emit(
        state.copyWith(
          status: ViewportStatus.ready,
          textureId: textureId,
          width: clampedWidth,
          height: clampedHeight,
        ),
      );
      if (_frameLoopEnabled) {
        _startFrameLoop();
      }
      final previewProfiles = profileRepository;
      if (previewProfiles != null) {
        unawaited(_tryAutoLoadLocalPreview(previewProfiles));
      }
    } catch (error) {
      if (isClosed || _isDisposed) {
        return;
      }
      emit(
        state.copyWith(
          status: ViewportStatus.error,
          errorMessage: error.toString(),
        ),
      );
    }
  }

  /// Best-effort read-only preview of the newest local ETS2 save on startup.
  /// Falls back silently to the procedural silhouette if ETS2/saves are absent.
  Future<void> _tryAutoLoadLocalPreview(
    ProfileRepository profileRepository,
  ) async {
    try {
      final profiles = await profileRepository.listProfiles();
      if (isClosed || _isDisposed || profiles.isEmpty) {
        return;
      }

      final preferredProfile = profiles.firstWhere(
        (profile) => !profile.steamCloud.isCloudProfile && profile.saveCount > 0,
        orElse: () => profiles.firstWhere(
          (profile) => profile.saveCount > 0,
          orElse: () => profiles.first,
        ),
      );
      if (preferredProfile.saveCount == 0) {
        return;
      }

      final slots = await profileRepository.listSaveSlots(
        profilePath: preferredProfile.profilePath,
      );
      if (isClosed || _isDisposed || slots.isEmpty) {
        return;
      }

      SaveSlotInfo? targetSlot;
      for (final slot in slots) {
        if (slot.gameSiiSizeBytes > 0) {
          targetSlot = slot;
          break;
        }
      }
      if (targetSlot == null) {
        return;
      }

      final report = await _repository.loadVehicleFromSave(
        gameSiiPath: targetSlot.gameSiiPath,
      );
      final stats = await _repository.getSceneStats();
      final pins = state.showSlotPins
          ? await _safeFetchSlotPins()
          : const <ViewportSlotPin>[];
      if (!isClosed && !_isDisposed && state.status == ViewportStatus.ready) {
        emit(
          state.copyWith(
            lastAssemblyReport: report,
            sceneStats: stats,
            slotPins: pins,
            clearHookupEdit: true,
            cameraMode: stats.cameraMode,
            showLocators: stats.showLocators,
          ),
        );
      }
    } catch (_) {
      // Keep the fallback procedural silhouette when local ETS2 assets are unavailable.
    }
  }

  /// Retries renderer initialization after a failure.
  Future<void> retry({required int width, required int height}) async {
    _stopFrameLoop();
    emit(const ViewportState());
    await initialize(width: width, height: height);
  }

  /// Resizes the native render target when viewport dimensions change.
  Future<void> resize({required int width, required int height}) async {
    final clampedWidth = _clampExtent(width);
    final clampedHeight = _clampExtent(height);

    if (clampedWidth == state.width && clampedHeight == state.height) {
      return;
    }
    if (state.status != ViewportStatus.ready) {
      return;
    }

    emit(state.copyWith(width: clampedWidth, height: clampedHeight));

    try {
      await _repository.resize(width: clampedWidth, height: clampedHeight);
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Rotates the orbit camera around its target.
  Future<void> orbit({required double deltaX, required double deltaY}) async {
    if (state.status != ViewportStatus.ready) {
      return;
    }
    if (deltaX == 0 && deltaY == 0) {
      return;
    }

    try {
      await _repository.orbit(deltaX: deltaX, deltaY: deltaY);
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Pans the orbit camera target.
  Future<void> pan({required double deltaX, required double deltaY}) async {
    if (state.status != ViewportStatus.ready) {
      return;
    }
    if (deltaX == 0 && deltaY == 0) {
      return;
    }

    try {
      await _repository.pan(deltaX: deltaX, deltaY: deltaY);
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Zooms the orbit camera toward or away from its target.
  Future<void> zoom({required double scrollDelta}) async {
    if (state.status != ViewportStatus.ready || scrollDelta == 0) {
      return;
    }

    try {
      await _repository.zoom(scrollDelta: scrollDelta);
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Resets the camera back to its initial viewpoint.
  Future<void> resetCamera() async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    try {
      await _repository.resetCamera();
      if (!isClosed && !_isDisposed) {
        emit(
          state.copyWith(
            cameraMode: ViewportCameraMode.exterior,
            activePreset: ViewportCameraPreset.isometric,
          ),
        );
      }
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Moves the camera to a named preset angle.
  Future<void> setCameraPreset(ViewportCameraPreset preset) async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    try {
      await _repository.setCameraPreset(preset);
      if (!isClosed && !_isDisposed) {
        final mode = preset == ViewportCameraPreset.interior
            ? ViewportCameraMode.interior
            : ViewportCameraMode.exterior;
        emit(
          state.copyWith(
            activePreset: preset,
            cameraMode: mode,
          ),
        );
      }
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Switches between exterior orbit inspection and interior cabin mode.
  Future<void> setCameraMode(ViewportCameraMode mode) async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    try {
      await _repository.setCameraMode(mode);
      if (!isClosed && !_isDisposed) {
        emit(
          state.copyWith(
            cameraMode: mode,
            activePreset: mode == ViewportCameraMode.interior
                ? ViewportCameraPreset.interior
                : state.activePreset,
          ),
        );
      }
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Toggles between exterior and interior cabin camera modes.
  Future<void> toggleCameraMode() {
    final nextMode = state.cameraMode == ViewportCameraMode.exterior
        ? ViewportCameraMode.interior
        : ViewportCameraMode.exterior;
    return setCameraMode(nextMode);
  }

  /// Enables or disables the 3D locator overlay.
  Future<void> setShowLocators(bool show) async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    try {
      await _repository.setShowLocators(show);
      if (!isClosed && !_isDisposed) {
        emit(state.copyWith(showLocators: show));
      }
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Toggles the 3D locator overlay.
  Future<void> toggleLocators() => setShowLocators(!state.showLocators);

  /// Enables or disables the interactive ETS2-style 3D slot pins overlay.
  Future<void> setShowSlotPins(bool show) async {
    if (show == state.showSlotPins) {
      return;
    }
    if (!show) {
      emit(state.copyWith(showSlotPins: false, slotPins: const []));
      return;
    }
    final pins = state.status == ViewportStatus.ready
        ? await _safeFetchSlotPins()
        : const <ViewportSlotPin>[];
    if (!isClosed && !_isDisposed) {
      emit(state.copyWith(showSlotPins: true, slotPins: pins));
    }
  }

  /// Toggles the interactive 3D slot pins overlay.
  Future<void> toggleSlotPins() => setShowSlotPins(!state.showSlotPins);

  /// Highlights the active slot pin corresponding to a selected slot category.
  void selectSlotCategory(String? slotCategory) {
    final normalized = slotCategory?.trim().toLowerCase();
    if (normalized == null || normalized.isEmpty) {
      if (state.selectedSlotCategory != null) {
        emit(state.copyWith(clearSelectedSlot: true));
      }
      return;
    }
    if (state.selectedSlotCategory != normalized) {
      emit(state.copyWith(selectedSlotCategory: normalized));
    }
  }

  /// Starts or pauses the 60 Hz frame pump (paused when leaving the 3D Editor tab).
  void setFrameLoopEnabled(bool enabled) {
    _frameLoopEnabled = enabled;
    if (!enabled) {
      _stopFrameLoop();
      return;
    }
    if (state.status == ViewportStatus.ready && _frameTimer == null) {
      _startFrameLoop();
    }
  }

  /// Refreshes projected slot pins immediately (useful after camera presets or edits).
  Future<void> refreshSlotPins() async {
    if (state.status != ViewportStatus.ready || !state.showSlotPins) {
      return;
    }
    final pins = await _safeFetchSlotPins();
    if (!isClosed && !_isDisposed && !_pinListsClose(state.slotPins, pins)) {
      emit(state.copyWith(slotPins: pins));
    }
  }

  /// Enters per-layer hookup edit mode so ONLY `unitId`'s `slot_0..N` pins are shown.
  Future<void> enterHookupEditMode(String unitId) async {
    final pins = state.status == ViewportStatus.ready
        ? await _safeFetchHookupPins(unitId)
        : const <ViewportHookupPin>[];
    if (!isClosed && !_isDisposed) {
      emit(
        state.copyWith(
          editingHookupUnitId: unitId,
          hookupPins: pins,
          clearSelectedHookupSlot: true,
        ),
      );
    }
  }

  /// Exits per-layer hookup edit mode back to main vehicle slot pins.
  Future<void> exitHookupEditMode() async {
    final slotPins = state.showSlotPins && state.status == ViewportStatus.ready
        ? await _safeFetchSlotPins()
        : state.slotPins;
    if (!isClosed && !_isDisposed) {
      emit(
        state.copyWith(
          clearHookupEdit: true,
          slotPins: slotPins,
        ),
      );
    }
  }

  /// Highlights the selected `slot_N` pin inside the active hookup layer.
  void selectHookupSlot(String? slotName) {
    final normalized = slotName?.trim().toLowerCase();
    if (normalized == null || normalized.isEmpty) {
      emit(state.copyWith(clearSelectedHookupSlot: true));
      return;
    }
    emit(state.copyWith(selectedHookupSlotName: normalized));
  }

  /// Refreshes `slot_0..N` hookup pins for the currently edited layer.
  Future<void> refreshHookupPins() async {
    final unitId = state.editingHookupUnitId;
    if (unitId == null || state.status != ViewportStatus.ready) {
      return;
    }
    final pins = await _safeFetchHookupPins(unitId);
    if (!isClosed &&
        !_isDisposed &&
        !_hookupPinListsClose(state.hookupPins, pins)) {
      emit(state.copyWith(hookupPins: pins));
    }
  }

  /// Refreshes scene geometry and CPU/GPU LRU cache telemetry.
  Future<void> refreshSceneStats() async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    try {
      final stats = await _repository.getSceneStats();
      if (!isClosed && !_isDisposed) {
        emit(
          state.copyWith(
            sceneStats: stats,
            cameraMode: stats.cameraMode,
            showLocators: stats.showLocators,
          ),
        );
      }
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Configures the lazy ETS2 VFS archive stack for 3D asset resolution.
  Future<int?> configureAssets({String? ets2Dir, String? modsDir}) async {
    if (state.status != ViewportStatus.ready) {
      return null;
    }

    try {
      return await _repository.configureAssets(
        ets2Dir: ets2Dir,
        modsDir: modsDir,
      );
    } catch (error) {
      _emitErrorIfActive(error);
      return null;
    }
  }

  /// Loads a vehicle from a save file (read-only) and refreshes scene telemetry.
  Future<void> loadVehicleFromSave({
    required String gameSiiPath,
    String? vehicleUnitId,
    String? ets2Dir,
    String? modsDir,
  }) async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    emit(state.copyWith(isSceneBusy: true, clearError: true));
    try {
      final report = await _repository.loadVehicleFromSave(
        gameSiiPath: gameSiiPath,
        vehicleUnitId: vehicleUnitId,
        ets2Dir: ets2Dir,
        modsDir: modsDir,
      );
      final stats = await _repository.getSceneStats();
      final pins = state.showSlotPins
          ? await _safeFetchSlotPins()
          : const <ViewportSlotPin>[];
      if (!isClosed && !_isDisposed) {
        emit(
          state.copyWith(
            isSceneBusy: false,
            lastAssemblyReport: report,
            sceneStats: stats,
            slotPins: pins,
            clearHookupEdit: true,
            cameraMode: stats.cameraMode,
            showLocators: stats.showLocators,
          ),
        );
      }
    } catch (error) {
      if (!isClosed && !_isDisposed) {
        emit(state.copyWith(isSceneBusy: false));
      }
      _emitErrorIfActive(error);
    }
  }

  /// Incrementally mounts an accessory into the live 3D scene.
  Future<void> mountAccessory(ViewportAccessoryInput accessory) async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    try {
      final report = await _repository.mountAccessory(accessory);
      final stats = await _repository.getSceneStats();
      final pins = state.showSlotPins
          ? await _safeFetchSlotPins()
          : state.slotPins;
      final hookupUnit = state.editingHookupUnitId;
      final hookupPins = hookupUnit != null
          ? await _safeFetchHookupPins(hookupUnit)
          : state.hookupPins;
      if (!isClosed && !_isDisposed) {
        emit(
          state.copyWith(
            lastPartMountReport: report,
            sceneStats: stats,
            slotPins: pins,
            hookupPins: hookupPins,
          ),
        );
      }
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Incrementally replaces an existing mounted accessory in the live 3D scene.
  Future<void> replaceAccessory({
    required String oldUnitId,
    required ViewportAccessoryInput newAccessory,
  }) async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    try {
      final report = await _repository.replaceAccessory(
        oldUnitId: oldUnitId,
        newAccessory: newAccessory,
      );
      final stats = await _repository.getSceneStats();
      final pins = state.showSlotPins
          ? await _safeFetchSlotPins()
          : state.slotPins;
      final hookupUnit = state.editingHookupUnitId;
      final hookupPins = hookupUnit != null
          ? await _safeFetchHookupPins(hookupUnit)
          : state.hookupPins;
      if (!isClosed && !_isDisposed) {
        emit(
          state.copyWith(
            lastPartMountReport: report,
            sceneStats: stats,
            slotPins: pins,
            hookupPins: hookupPins,
          ),
        );
      }
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Removes a mounted accessory from the live 3D scene.
  Future<void> removeAccessory(String unitId) async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    try {
      await _repository.removeAccessory(unitId);
      final stats = await _repository.getSceneStats();
      final pins = state.showSlotPins
          ? await _safeFetchSlotPins()
          : state.slotPins;
      if (!isClosed && !_isDisposed) {
        emit(state.copyWith(sceneStats: stats, slotPins: pins));
      }
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Updates `eut2.truckpaint` colors or paint job mask in-place.
  Future<void> updatePaint(ViewportPaintUpdate request) async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    try {
      await _repository.updatePaint(request);
      final stats = await _repository.getSceneStats();
      if (!isClosed && !_isDisposed) {
        emit(state.copyWith(sceneStats: stats));
      }
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Updates accessory-level `paint_color` tint on a mounted part.
  Future<void> updateAccessoryTint({
    required String unitId,
    List<double>? paintColor,
  }) async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    try {
      await _repository.updateAccessoryTint(
        unitId: unitId,
        paintColor: paintColor,
      );
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Clears the loaded ETS2 vehicle back to the fallback silhouette.
  Future<void> clearScene() async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    try {
      await _repository.clearScene();
      final stats = await _repository.getSceneStats();
      if (!isClosed && !_isDisposed) {
        emit(
          state.copyWith(
            sceneStats: stats,
            slotPins: const [],
            clearHookupEdit: true,
            clearSceneReports: true,
          ),
        );
      }
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Flushes CPU and GPU LRU asset caches.
  Future<void> clearCaches() async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    try {
      await _repository.clearCaches();
      final stats = await _repository.getSceneStats();
      if (!isClosed && !_isDisposed) {
        emit(state.copyWith(sceneStats: stats));
      }
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Advances a single frame and updates telemetry metrics and slot pins.
  Future<void> tickFrame() async {
    if (state.status != ViewportStatus.ready || _isTickInFlight || isClosed) {
      return;
    }

    _isTickInFlight = true;
    try {
      final metrics = await _repository.tickAndGetMetrics();
      final hookupUnit = state.editingHookupUnitId;
      if (hookupUnit != null) {
        final hookupPins = await _safeFetchHookupPins(hookupUnit);
        if (!isClosed && !_isDisposed && state.status == ViewportStatus.ready) {
          final nextHookups = _hookupPinListsClose(state.hookupPins, hookupPins)
              ? state.hookupPins
              : hookupPins;
          emit(
            state.copyWith(
              metrics: metrics,
              hookupPins: nextHookups,
            ),
          );
        }
      } else {
        final pins = state.showSlotPins ? await _safeFetchSlotPins() : null;
        if (!isClosed && !_isDisposed && state.status == ViewportStatus.ready) {
          final nextPins = (pins != null && !_pinListsClose(state.slotPins, pins))
              ? pins
              : state.slotPins;
          emit(
            state.copyWith(
              metrics: metrics,
              slotPins: nextPins,
            ),
          );
        }
      }
    } catch (error) {
      _emitErrorIfActive(error);
    } finally {
      _isTickInFlight = false;
    }
  }

  Future<List<ViewportSlotPin>> _safeFetchSlotPins() async {
    try {
      return await _repository.getProjectedSlotPins();
    } catch (_) {
      return state.slotPins;
    }
  }

  Future<List<ViewportHookupPin>> _safeFetchHookupPins(String unitId) async {
    try {
      return await _repository.getProjectedHookupPins(unitId);
    } catch (_) {
      return state.hookupPins;
    }
  }

  bool _hookupPinListsClose(
    List<ViewportHookupPin> a,
    List<ViewportHookupPin> b,
  ) {
    if (identical(a, b)) {
      return true;
    }
    if (a.length != b.length) {
      return false;
    }
    const eps = 0.0005;
    for (var i = 0; i < a.length; i++) {
      final pa = a[i];
      final pb = b[i];
      if (pa.ownerUnitId != pb.ownerUnitId ||
          pa.slotName != pb.slotName ||
          pa.attachedHookup != pb.attachedHookup ||
          pa.inFront != pb.inFront ||
          (pa.u - pb.u).abs() > eps ||
          (pa.v - pb.v).abs() > eps) {
        return false;
      }
    }
    return true;
  }

  bool _pinListsClose(List<ViewportSlotPin> a, List<ViewportSlotPin> b) {
    if (identical(a, b)) {
      return true;
    }
    if (a.length != b.length) {
      return false;
    }
    const eps = 0.0005;
    for (var i = 0; i < a.length; i++) {
      final pa = a[i];
      final pb = b[i];
      if (pa.slotCategory != pb.slotCategory ||
          pa.locatorName != pb.locatorName ||
          pa.mountedCount != pb.mountedCount ||
          pa.isStacked != pb.isStacked ||
          pa.isInterior != pb.isInterior ||
          pa.inFront != pb.inFront ||
          (pa.u - pb.u).abs() > eps ||
          (pa.v - pb.v).abs() > eps) {
        return false;
      }
    }
    return true;
  }

  void _startFrameLoop() {
    _stopFrameLoop();
    _frameTimer = Timer.periodic(_frameInterval, (_) {
      unawaited(tickFrame());
    });
  }

  void _stopFrameLoop() {
    _frameTimer?.cancel();
    _frameTimer = null;
  }

  void _emitErrorIfActive(Object error) {
    if (isClosed || _isDisposed) {
      return;
    }
    _stopFrameLoop();
    emit(
      state.copyWith(
        status: ViewportStatus.error,
        errorMessage: error.toString(),
      ),
    );
  }

  int _clampExtent(int value) {
    return value.clamp(
      AppSizes.minViewportExtent,
      AppSizes.maxViewportExtent,
    );
  }

  @override
  Future<void> close() async {
    _isDisposed = true;
    _stopFrameLoop();
    await _repository.dispose();
    return super.close();
  }
}
