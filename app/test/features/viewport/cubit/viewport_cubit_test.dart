import 'package:bloc_test/bloc_test.dart';
import 'package:ets2_save_editor/features/viewport/cubit/viewport_cubit.dart';
import 'package:ets2_save_editor/features/viewport/cubit/viewport_state.dart';
import 'package:ets2_save_editor/features/viewport/data/viewport_repository.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

class _MockViewportRepository extends Mock implements ViewportRepository {}

void main() {
  const sampleMetrics = ViewportMetrics(
    fps: 60.0,
    frameTimeMs: 16.6,
    frameCount: 120,
    width: 1280,
    height: 720,
    backendName: 'DX12',
    adapterName: 'Test GPU',
  );

  const sampleSceneStats = ViewportSceneStats(
    hasLoadedVehicle: true,
    partCount: 57,
    drawCallCount: 331,
    triangleCount: 125000,
    locatorCount: 209,
    showLocators: true,
    cameraMode: ViewportCameraMode.exterior,
    gpuTextureCount: 42,
    gpuTextureBytes: 12 * 1024 * 1024,
    gpuTextureBudgetBytes: 128 * 1024 * 1024,
    gpuMeshCount: 120,
    gpuMeshBytes: 8 * 1024 * 1024,
    gpuMeshBudgetBytes: 64 * 1024 * 1024,
    gpuCacheHits: 180,
    gpuCacheMisses: 42,
    gpuCacheEvictions: 0,
    bcCompressionSupported: true,
    cpuCacheBytes: 15 * 1024 * 1024,
    cpuCacheHits: 240,
    cpuCacheMisses: 55,
    cpuCacheEvictions: 0,
    hookupDefsIndexed: 64,
  );

  const sampleAssemblyReport = ViewportAssemblyReport(
    vehicleId: '_nameless.25e.31f4.4c28',
    mountedParts: 57,
    mountedHookups: 39,
    drawCalls: 331,
    locatorCount: 209,
    missingAssets: [],
    elapsedMs: 120.5,
  );

  const samplePartReport = ViewportPartMountReport(
    partId: '_nameless.daf.bgrill',
    slotCategory: 'b_grill',
    drawCallsAdded: 6,
    hookupsMounted: 2,
    elapsedMs: 18.4,
  );

  const sampleAccessory = ViewportAccessoryInput(
    unitId: '_nameless.daf.bgrill',
    slotCategory: 'b_grill',
    dataPath: '/def/vehicle/truck/daf.xf_euro6/accessory/b_grill/daf_pack_bgrill_p.sii',
    slots: [
      ViewportHookupInput(
        slotName: 'slot_1',
        slotHookup: 'smalllight1.addon_hookup',
      ),
    ],
  );

  const samplePaintUpdate = ViewportPaintUpdate(
    baseColor: [0.1, 0.3, 0.8],
    flipColor: [0.05, 0.15, 0.4],
  );

  late _MockViewportRepository repository;

  setUpAll(() {
    registerFallbackValue(ViewportCameraPreset.front);
    registerFallbackValue(ViewportCameraMode.exterior);
    registerFallbackValue(sampleAccessory);
    registerFallbackValue(samplePaintUpdate);
  });

  setUp(() {
    repository = _MockViewportRepository();
    when(() => repository.dispose()).thenAnswer((_) async {});
    when(() => repository.tickAndGetMetrics())
        .thenAnswer((_) async => sampleMetrics);
    when(() => repository.getSceneStats())
        .thenAnswer((_) async => sampleSceneStats);
    when(() => repository.getProjectedSlotPins())
        .thenAnswer((_) async => const []);
  });

  group('ViewportCubit', () {
    blocTest<ViewportCubit, ViewportState>(
      'emits initializing then ready when initialize succeeds',
      setUp: () {
        when(() => repository.initialize(width: 1280, height: 720))
            .thenAnswer((_) async => 42);
      },
      build: () => ViewportCubit(
        repository: repository,
        frameInterval: const Duration(hours: 1),
      ),
      act: (cubit) => cubit.initialize(width: 1280, height: 720),
      expect: () => const [
        ViewportState(
          status: ViewportStatus.initializing,
          width: 1280,
          height: 720,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 42,
          width: 1280,
          height: 720,
        ),
      ],
      verify: (_) {
        verify(() => repository.initialize(width: 1280, height: 720)).called(1);
      },
    );

    blocTest<ViewportCubit, ViewportState>(
      'clamps viewport extents before initializing',
      setUp: () {
        when(() => repository.initialize(width: 64, height: 4096))
            .thenAnswer((_) async => 7);
      },
      build: () => ViewportCubit(
        repository: repository,
        frameInterval: const Duration(hours: 1),
      ),
      act: (cubit) => cubit.initialize(width: 10, height: 9999),
      expect: () => const [
        ViewportState(
          status: ViewportStatus.initializing,
          width: 64,
          height: 4096,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 7,
          width: 64,
          height: 4096,
        ),
      ],
    );

    blocTest<ViewportCubit, ViewportState>(
      'emits error when initialize throws',
      setUp: () {
        when(() => repository.initialize(width: 800, height: 600))
            .thenThrow(StateError('DX12 device unavailable'));
      },
      build: () => ViewportCubit(
        repository: repository,
        frameInterval: const Duration(hours: 1),
      ),
      act: (cubit) => cubit.initialize(width: 800, height: 600),
      expect: () => [
        const ViewportState(
          status: ViewportStatus.initializing,
          width: 800,
          height: 600,
        ),
        const ViewportState(
          status: ViewportStatus.error,
          width: 800,
          height: 600,
          errorMessage: 'Bad state: DX12 device unavailable',
        ),
      ],
    );

    blocTest<ViewportCubit, ViewportState>(
      'forwards resize only when dimensions change',
      setUp: () {
        when(() => repository.initialize(width: 800, height: 600))
            .thenAnswer((_) async => 1);
        when(() => repository.resize(width: 1024, height: 768))
            .thenAnswer((_) async {});
      },
      build: () => ViewportCubit(
        repository: repository,
        frameInterval: const Duration(hours: 1),
      ),
      act: (cubit) async {
        await cubit.initialize(width: 800, height: 600);
        await cubit.resize(width: 800, height: 600);
        await cubit.resize(width: 1024, height: 768);
      },
      expect: () => const [
        ViewportState(
          status: ViewportStatus.initializing,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 1,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 1,
          width: 1024,
          height: 768,
        ),
      ],
      verify: (_) {
        verify(() => repository.resize(width: 1024, height: 768)).called(1);
      },
    );

    blocTest<ViewportCubit, ViewportState>(
      'forwards orbit, pan, zoom, resetCamera, and tickFrame',
      setUp: () {
        when(() => repository.initialize(width: 800, height: 600))
            .thenAnswer((_) async => 9);
        when(() => repository.orbit(deltaX: 12, deltaY: -4))
            .thenAnswer((_) async {});
        when(() => repository.pan(deltaX: -5, deltaY: 3))
            .thenAnswer((_) async {});
        when(() => repository.zoom(scrollDelta: -120))
            .thenAnswer((_) async {});
        when(() => repository.resetCamera()).thenAnswer((_) async {});
      },
      build: () => ViewportCubit(
        repository: repository,
        frameInterval: const Duration(hours: 1),
      ),
      act: (cubit) async {
        await cubit.initialize(width: 800, height: 600);
        await cubit.orbit(deltaX: 12, deltaY: -4);
        await cubit.pan(deltaX: -5, deltaY: 3);
        await cubit.zoom(scrollDelta: -120);
        await cubit.resetCamera();
        await cubit.tickFrame();
      },
      expect: () => const [
        ViewportState(
          status: ViewportStatus.initializing,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 9,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 9,
          width: 800,
          height: 600,
          metrics: sampleMetrics,
        ),
      ],
      verify: (_) {
        verify(() => repository.orbit(deltaX: 12, deltaY: -4)).called(1);
        verify(() => repository.pan(deltaX: -5, deltaY: 3)).called(1);
        verify(() => repository.zoom(scrollDelta: -120)).called(1);
        verify(() => repository.resetCamera()).called(1);
        verify(() => repository.tickAndGetMetrics()).called(1);
      },
    );

    blocTest<ViewportCubit, ViewportState>(
      'handles camera presets, interior mode toggle, and locator overlay',
      setUp: () {
        when(() => repository.initialize(width: 800, height: 600))
            .thenAnswer((_) async => 11);
        when(() => repository.setCameraPreset(any())).thenAnswer((_) async {});
        when(() => repository.setCameraMode(any())).thenAnswer((_) async {});
        when(() => repository.setShowLocators(any())).thenAnswer((_) async {});
      },
      build: () => ViewportCubit(
        repository: repository,
        frameInterval: const Duration(hours: 1),
      ),
      act: (cubit) async {
        await cubit.initialize(width: 800, height: 600);
        await cubit.setCameraPreset(ViewportCameraPreset.front);
        await cubit.toggleCameraMode();
        await cubit.toggleLocators();
      },
      expect: () => const [
        ViewportState(
          status: ViewportStatus.initializing,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 11,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 11,
          width: 800,
          height: 600,
          activePreset: ViewportCameraPreset.front,
          cameraMode: ViewportCameraMode.exterior,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 11,
          width: 800,
          height: 600,
          activePreset: ViewportCameraPreset.interior,
          cameraMode: ViewportCameraMode.interior,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 11,
          width: 800,
          height: 600,
          activePreset: ViewportCameraPreset.interior,
          cameraMode: ViewportCameraMode.interior,
          showLocators: true,
        ),
      ],
      verify: (_) {
        verify(() => repository.setCameraPreset(ViewportCameraPreset.front))
            .called(1);
        verify(() => repository.setCameraMode(ViewportCameraMode.interior))
            .called(1);
        verify(() => repository.setShowLocators(true)).called(1);
      },
    );

    blocTest<ViewportCubit, ViewportState>(
      'loads vehicle from save, mounts/replaces/removes accessory, and updates paint',
      setUp: () {
        when(() => repository.initialize(width: 800, height: 600))
            .thenAnswer((_) async => 15);
        when(
          () => repository.loadVehicleFromSave(
            gameSiiPath: any(named: 'gameSiiPath'),
            vehicleUnitId: any(named: 'vehicleUnitId'),
            ets2Dir: any(named: 'ets2Dir'),
            modsDir: any(named: 'modsDir'),
          ),
        ).thenAnswer((_) async => sampleAssemblyReport);
        when(() => repository.mountAccessory(any()))
            .thenAnswer((_) async => samplePartReport);
        when(
          () => repository.replaceAccessory(
            oldUnitId: any(named: 'oldUnitId'),
            newAccessory: any(named: 'newAccessory'),
          ),
        ).thenAnswer((_) async => samplePartReport);
        when(() => repository.removeAccessory(any()))
            .thenAnswer((_) async => 6);
        when(() => repository.updatePaint(any())).thenAnswer((_) async {});
      },
      build: () => ViewportCubit(
        repository: repository,
        frameInterval: const Duration(hours: 1),
      ),
      act: (cubit) async {
        await cubit.initialize(width: 800, height: 600);
        await cubit.loadVehicleFromSave(gameSiiPath: 'C:/temp/game.sii');
        await cubit.mountAccessory(sampleAccessory);
        await cubit.replaceAccessory(
          oldUnitId: '_nameless.old',
          newAccessory: sampleAccessory,
        );
        await cubit.removeAccessory('_nameless.daf.bgrill');
        await cubit.updatePaint(samplePaintUpdate);
      },
      expect: () => const [
        ViewportState(
          status: ViewportStatus.initializing,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 15,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 15,
          width: 800,
          height: 600,
          isSceneBusy: true,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 15,
          width: 800,
          height: 600,
          isSceneBusy: false,
          showLocators: true,
          sceneStats: sampleSceneStats,
          lastAssemblyReport: sampleAssemblyReport,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 15,
          width: 800,
          height: 600,
          isSceneBusy: false,
          showLocators: true,
          sceneStats: sampleSceneStats,
          lastAssemblyReport: sampleAssemblyReport,
          lastPartMountReport: samplePartReport,
        ),
      ],
      verify: (_) {
        verify(
          () => repository.loadVehicleFromSave(gameSiiPath: 'C:/temp/game.sii'),
        ).called(1);
        verify(() => repository.mountAccessory(sampleAccessory)).called(1);
        verify(
          () => repository.replaceAccessory(
            oldUnitId: '_nameless.old',
            newAccessory: sampleAccessory,
          ),
        ).called(1);
        verify(() => repository.removeAccessory('_nameless.daf.bgrill'))
            .called(1);
        verify(() => repository.updatePaint(samplePaintUpdate)).called(1);
      },
    );

    blocTest<ViewportCubit, ViewportState>(
      'toggles slot pins, highlights selected slot, and updates pins on tick',
      setUp: () {
        when(() => repository.initialize(width: 800, height: 600))
            .thenAnswer((_) async => 21);
        when(() => repository.getProjectedSlotPins()).thenAnswer(
          (_) async => const [
            ViewportSlotPin(
              slotCategory: 'b_grill',
              locatorName: 'b_grill',
              u: 0.42,
              v: 0.61,
              depth: 0.5,
              inFront: true,
              isInterior: false,
              mountedCount: 2,
              isStacked: true,
            ),
          ],
        );
      },
      build: () => ViewportCubit(
        repository: repository,
        frameInterval: const Duration(hours: 1),
      ),
      act: (cubit) async {
        await cubit.initialize(width: 800, height: 600);
        await cubit.tickFrame();
        cubit.selectSlotCategory('b_grill');
        await cubit.toggleSlotPins();
        await cubit.toggleSlotPins();
      },
      expect: () => const [
        ViewportState(
          status: ViewportStatus.initializing,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 21,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 21,
          width: 800,
          height: 600,
          metrics: sampleMetrics,
          slotPins: [
            ViewportSlotPin(
              slotCategory: 'b_grill',
              locatorName: 'b_grill',
              u: 0.42,
              v: 0.61,
              depth: 0.5,
              inFront: true,
              isInterior: false,
              mountedCount: 2,
              isStacked: true,
            ),
          ],
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 21,
          width: 800,
          height: 600,
          metrics: sampleMetrics,
          selectedSlotCategory: 'b_grill',
          slotPins: [
            ViewportSlotPin(
              slotCategory: 'b_grill',
              locatorName: 'b_grill',
              u: 0.42,
              v: 0.61,
              depth: 0.5,
              inFront: true,
              isInterior: false,
              mountedCount: 2,
              isStacked: true,
            ),
          ],
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 21,
          width: 800,
          height: 600,
          metrics: sampleMetrics,
          selectedSlotCategory: 'b_grill',
          showSlotPins: false,
          slotPins: [],
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 21,
          width: 800,
          height: 600,
          metrics: sampleMetrics,
          selectedSlotCategory: 'b_grill',
          showSlotPins: true,
          slotPins: [
            ViewportSlotPin(
              slotCategory: 'b_grill',
              locatorName: 'b_grill',
              u: 0.42,
              v: 0.61,
              depth: 0.5,
              inFront: true,
              isInterior: false,
              mountedCount: 2,
              isStacked: true,
            ),
          ],
        ),
      ],
    );
  });
}
