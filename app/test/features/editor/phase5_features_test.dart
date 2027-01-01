import 'dart:convert';

import 'package:ets2_save_editor/core/constants/app_strings.dart';
import 'package:ets2_save_editor/core/theme/app_theme.dart';
import 'package:ets2_save_editor/features/catalog/cubit/catalog_cubit.dart';
import 'package:ets2_save_editor/features/catalog/data/catalog_models.dart';
import 'package:ets2_save_editor/features/catalog/data/catalog_repository.dart';
import 'package:ets2_save_editor/features/editor/cubit/editor_cubit.dart';
import 'package:ets2_save_editor/features/editor/data/editor_models.dart';
import 'package:ets2_save_editor/features/editor/data/truckersmp_advisor.dart';
import 'package:ets2_save_editor/features/editor/presentation/pages/editor_page.dart';
import 'package:ets2_save_editor/features/garage/cubit/garage_cubit.dart';
import 'package:ets2_save_editor/features/garage/data/garage_models.dart';
import 'package:ets2_save_editor/features/garage/data/save_repository.dart';
import 'package:ets2_save_editor/features/profile/cubit/profile_cubit.dart';
import 'package:ets2_save_editor/features/profile/data/profile_repository.dart';
import 'package:ets2_save_editor/features/setup/cubit/setup_cubit.dart';
import 'package:ets2_save_editor/features/setup/data/setup_repository.dart';
import 'package:ets2_save_editor/features/viewport/cubit/viewport_cubit.dart';
import 'package:ets2_save_editor/features/viewport/data/viewport_repository.dart';
import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

class _MockSetupRepo extends Mock implements SetupRepository {}

class _MockProfileRepo extends Mock implements ProfileRepository {}

class _MockSaveRepo extends Mock implements SaveRepository {}

class _MockCatalogRepo extends Mock implements CatalogRepository {}

class _MockViewportRepo extends Mock implements ViewportRepository {}

void main() {
  const sampleIntakeItem = CatalogItem(
    id: 101,
    vehicleKind: 'truck',
    brand: 'volvo.fh_2021',
    category: 'accessory',
    slot: 'f_intake_cab',
    unitType: 'vehicle_addon_accessory',
    unitName: 'stock.volvo.fh_2021.f_intake_cab',
    dataPath:
        '/def/vehicle/truck/volvo.fh_2021/accessory/f_intake_cab/stock.sii',
    name: 'Aero Intake',
    sourceArchive: 'def.scs',
    isCompanyPaint: false,
    suitableFor: [],
    conflictWith: [],
    defaults: [],
  );

  const sampleDafGrill = CatalogItem(
    id: 102,
    vehicleKind: 'truck',
    brand: 'daf.xf_euro6',
    category: 'accessory',
    slot: 'b_grill',
    unitType: 'vehicle_addon_accessory',
    unitName: 'daf_bar.daf.xf_euro6.b_grill',
    dataPath:
        '/def/vehicle/truck/daf.xf_euro6/accessory/b_grill/daf_bar.sii',
    name: 'DAF Lower Bar',
    sourceArchive: 'def.scs',
    isCompanyPaint: false,
    suitableFor: [],
    conflictWith: [],
    defaults: [],
  );

  const sampleHookup = CatalogItem(
    id: 201,
    vehicleKind: 'truck',
    brand: 'shared',
    category: 'addon_hookup',
    slot: 'addon_hookup',
    unitType: 'accessory_hookup_data',
    unitName: 'lumen.addon_hookup',
    dataPath: '/def/vehicle/addon_hookups/lights.sui#lumen.addon_hookup',
    name: 'Lumen Mark I',
    sourceArchive: 'def.scs',
    isCompanyPaint: false,
    suitableFor: [],
    conflictWith: [],
    defaults: [],
  );

  const sampleTruck = VehicleSummary(
    unitId: '_nameless.truck.1',
    unitType: 'vehicle',
    isTrailer: false,
    isAssigned: true,
    isPlayerVehicle: true,
    brand: 'volvo',
    model: 'fh_2021',
    accessories: [
      AccessorySummary(
        accessoryIndex: 0,
        unitId: '_nameless.acc.1',
        unitType: 'vehicle_addon_accessory',
        slotCategory: 'b_grill',
        dataPath: '/def/vehicle/truck/volvo.fh_2021/accessory/b_grill/low.sii',
        isInterior: false,
        stackIndex: 0,
        stackCount: 2,
      ),
      AccessorySummary(
        accessoryIndex: 1,
        unitId: '_nameless.acc.2',
        unitType: 'vehicle_addon_accessory',
        slotCategory: 'b_grill',
        dataPath:
            '/def/vehicle/truck/daf.xf_euro6/accessory/b_grill/daf_pack.sii',
        isInterior: false,
        stackIndex: 1,
        stackCount: 2,
        slots: [
          SlotHookupPair(
            index: 0,
            slotName: 'slot_0',
            slotHookup: 'smalllight7.addon_hookup',
          ),
        ],
      ),
    ],
  );

  const sampleSession = SaveSession(
    sessionId: 'sess_1',
    gameSiiPath: r'C:\save\quicksave\game.sii',
    sourceFormat: 'text',
    assignedTruckId: '_nameless.truck.1',
    trucks: [sampleTruck],
    trailers: [],
    totalUnits: 1,
    integrity: IntegrityReport(
      ok: true,
      vehiclesChecked: 1,
      trailersChecked: 0,
      accessoriesChecked: 2,
    ),
  );

  setUpAll(() {
    registerFallbackValue(const CatalogQuery());
    registerFallbackValue(
      const ViewportAccessoryInput(
        unitId: 'u',
        slotCategory: 'b_grill',
        dataPath: 'd',
      ),
    );
  });

  test('TruckersMpAdvisor flags stacked and cross-brand parts without blocking',
      () {
    final warnings = TruckersMpAdvisor.analyze(sampleTruck);
    expect(warnings.length, 2);
    expect(warnings.any((w) => w.label.contains('Stacked')), isTrue);
    expect(warnings.any((w) => w.label.contains('Cross-Brand')), isTrue);
  });

  test('PresetJsonCodec exports valid schema_version 1 JSON collection', () {
    final jsonText = PresetJsonCodec.encodeVehicleCombo(
      vehicle: sampleTruck,
      name: 'Volvo Test Combo',
      description: 'Stacked b_grill demo',
    );
    final decoded = jsonDecode(jsonText) as Map<String, dynamic>;
    expect(decoded['schema_version'], 1);
    final presets = decoded['presets'] as List<dynamic>;
    expect(presets.length, 1);
    final first = presets.first as Map<String, dynamic>;
    expect(first['id'], 'volvo_test_combo');
    expect((first['parts'] as List<dynamic>).length, 2);
  });

  testWidgets(
      'EditorPage shows Build Index Now when catalog cache is unavailable',
      (tester) async {
    tester.view.physicalSize = const Size(1440, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    final setupRepo = _MockSetupRepo();
    final profileRepo = _MockProfileRepo();
    final saveRepo = _MockSaveRepo();
    final catalogRepo = _MockCatalogRepo();
    final viewportRepo = _MockViewportRepo();

    when(() => saveRepo.openSave(gameSiiPath: any(named: 'gameSiiPath')))
        .thenAnswer((_) async => sampleSession);
    when(() => saveRepo.closeSaveSession(sessionId: any(named: 'sessionId')))
        .thenAnswer((_) async {});
    when(
      () => catalogRepo.fetchFacets(
        cachePath: any(named: 'cachePath'),
        vehicleKind: any(named: 'vehicleKind'),
      ),
    ).thenThrow(StateError('catalog.sqlite missing'));
    when(
      () => viewportRepo.initialize(
        width: any(named: 'width'),
        height: any(named: 'height'),
      ),
    ).thenAnswer((_) async => 1);
    when(
      () => viewportRepo.resize(
        width: any(named: 'width'),
        height: any(named: 'height'),
      ),
    ).thenAnswer((_) async {});
    when(() => viewportRepo.dispose()).thenAnswer((_) async {});

    final setupCubit = SetupCubit(repository: setupRepo);
    final profileCubit = ProfileCubit(repository: profileRepo);
    final garageCubit = GarageCubit(repository: saveRepo);
    final catalogCubit = CatalogCubit(repository: catalogRepo);
    final editorCubit = EditorCubit(repository: saveRepo);
    final viewportCubit = ViewportCubit(
      repository: viewportRepo,
      frameInterval: const Duration(hours: 1),
    );

    await garageCubit.openSave(sampleSession.gameSiiPath);
    editorCubit.attachVehicle(
      sessionId: sampleSession.sessionId,
      vehicle: sampleTruck,
    );

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.cadStudio(),
        home: Scaffold(
          body: MultiBlocProvider(
            providers: [
              BlocProvider.value(value: setupCubit),
              BlocProvider.value(value: profileCubit),
              BlocProvider.value(value: garageCubit),
              BlocProvider.value(value: catalogCubit),
              BlocProvider.value(value: editorCubit),
              BlocProvider.value(value: viewportCubit),
            ],
            child: const EditorPage(),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text(AppStrings.editorCacheMissingTitle), findsOneWidget);
    expect(find.text(AppStrings.editorBuildIndexNow), findsOneWidget);

    await viewportCubit.close();
    await editorCubit.close();
    await catalogCubit.close();
    await garageCubit.close();
    await profileCubit.close();
    await setupCubit.close();
  });

  testWidgets(
      'EditorPage Try-On previews without saving, stacks layer #3, cancels preview, and edits per-layer hookups',
      (tester) async {
    tester.view.physicalSize = const Size(1440, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    final setupRepo = _MockSetupRepo();
    final profileRepo = _MockProfileRepo();
    final saveRepo = _MockSaveRepo();
    final catalogRepo = _MockCatalogRepo();
    final viewportRepo = _MockViewportRepo();

    when(() => saveRepo.openSave(gameSiiPath: any(named: 'gameSiiPath')))
        .thenAnswer((_) async => sampleSession);
    when(() => saveRepo.closeSaveSession(sessionId: any(named: 'sessionId')))
        .thenAnswer((_) async {});
    when(
      () => saveRepo.addAccessory(
        sessionId: any(named: 'sessionId'),
        vehicleId: any(named: 'vehicleId'),
        unitType: any(named: 'unitType'),
        dataPath: any(named: 'dataPath'),
        paintColor: any(named: 'paintColor'),
        paintColorRaw: any(named: 'paintColorRaw'),
        refund: any(named: 'refund'),
        hookups: any(named: 'hookups'),
      ),
    ).thenAnswer((_) async {
      final nextTruck = VehicleSummary(
        unitId: sampleTruck.unitId,
        unitType: sampleTruck.unitType,
        isTrailer: false,
        isAssigned: true,
        isPlayerVehicle: true,
        brand: sampleTruck.brand,
        model: sampleTruck.model,
        accessories: [
          ...sampleTruck.accessories,
          const AccessorySummary(
            accessoryIndex: 2,
            unitId: '_nameless.acc.3',
            unitType: 'vehicle_addon_accessory',
            slotCategory: 'b_grill',
            dataPath:
                '/def/vehicle/truck/daf.xf_euro6/accessory/b_grill/daf_bar.sii',
            isInterior: false,
            stackIndex: 2,
            stackCount: 3,
          ),
        ],
      );
      return SaveMutation(
        vehicle: nextTruck,
        createdUnitId: '_nameless.acc.3',
        dirty: true,
        canUndo: true,
        canRedo: false,
        undoCount: 1,
        redoCount: 0,
      );
    });

    when(
      () => catalogRepo.fetchFacets(
        cachePath: any(named: 'cachePath'),
        vehicleKind: any(named: 'vehicleKind'),
      ),
    ).thenAnswer(
      (_) async => const CatalogFacets(
        vehicleKinds: ['truck', 'wheel'],
        brands: ['volvo.fh_2021', 'daf.xf_euro6'],
        categories: ['accessory', 'addon_hookup'],
        slots: ['f_intake_cab', 'b_grill', 'addon_hookup'],
        dlcNames: [],
        companyIds: [],
      ),
    );
    when(() => catalogRepo.listCompanies(cachePath: any(named: 'cachePath')))
        .thenAnswer((_) async => const []);
    when(() => catalogRepo.loadPresets(presetsDir: any(named: 'presetsDir')))
        .thenAnswer((_) async => const []);
    when(
      () => catalogRepo.queryItems(
        cachePath: any(named: 'cachePath'),
        query: any(named: 'query'),
      ),
    ).thenAnswer((invocation) async {
      final q = invocation.namedArguments[#query] as CatalogQuery;
      if (q.slot == 'addon_hookup') {
        return const CatalogPage(
          items: [sampleHookup],
          totalCount: 1,
          limit: 50,
          offset: 0,
        );
      }
      return const CatalogPage(
        items: [sampleIntakeItem, sampleDafGrill],
        totalCount: 2,
        limit: 50,
        offset: 0,
      );
    });
    when(
      () => catalogRepo.getItemDetail(
        cachePath: any(named: 'cachePath'),
        dataPath: any(named: 'dataPath'),
      ),
    ).thenAnswer((_) async => sampleDafGrill);

    when(
      () => viewportRepo.initialize(
        width: any(named: 'width'),
        height: any(named: 'height'),
      ),
    ).thenAnswer((_) async => 42);
    when(
      () => viewportRepo.resize(
        width: any(named: 'width'),
        height: any(named: 'height'),
      ),
    ).thenAnswer((_) async {});
    when(() => viewportRepo.dispose()).thenAnswer((_) async {});
    when(() => viewportRepo.mountAccessory(any())).thenAnswer(
      (_) async => const ViewportPartMountReport(
        partId: '__tryon_preview__1',
        slotCategory: 'b_grill',
        drawCallsAdded: 4,
        hookupsMounted: 0,
        elapsedMs: 6.5,
      ),
    );
    when(() => viewportRepo.removeAccessory(any())).thenAnswer((_) async => 4);
    when(() => viewportRepo.getSceneStats()).thenAnswer(
      (_) async => const ViewportSceneStats(
        hasLoadedVehicle: true,
        partCount: 2,
        drawCallCount: 10,
        triangleCount: 1000,
        locatorCount: 10,
        showLocators: false,
        cameraMode: ViewportCameraMode.exterior,
        gpuTextureCount: 1,
        gpuTextureBytes: 1024,
        gpuTextureBudgetBytes: 1024 * 1024,
        gpuMeshCount: 1,
        gpuMeshBytes: 1024,
        gpuMeshBudgetBytes: 1024 * 1024,
        gpuCacheHits: 1,
        gpuCacheMisses: 1,
        gpuCacheEvictions: 0,
        bcCompressionSupported: true,
        cpuCacheBytes: 1024,
        cpuCacheHits: 1,
        cpuCacheMisses: 1,
        cpuCacheEvictions: 0,
        hookupDefsIndexed: 42,
      ),
    );
    when(() => viewportRepo.getProjectedSlotPins()).thenAnswer(
      (_) async => const [
        ViewportSlotPin(
          slotCategory: 'b_grill',
          locatorName: 'b_grill',
          u: 0.48,
          v: 0.62,
          depth: 0.5,
          inFront: true,
          isInterior: false,
          mountedCount: 2,
          isStacked: true,
        ),
      ],
    );
    when(() => viewportRepo.getProjectedHookupPins(any())).thenAnswer(
      (_) async => const [
        ViewportHookupPin(
          ownerUnitId: '_nameless.acc.2',
          slotName: 'slot_0',
          u: 0.50,
          v: 0.58,
          depth: 0.4,
          inFront: true,
          attachedHookup: 'smalllight7.addon_hookup',
        ),
      ],
    );

    final setupCubit = SetupCubit(repository: setupRepo);
    final profileCubit = ProfileCubit(repository: profileRepo);
    final garageCubit = GarageCubit(repository: saveRepo);
    final catalogCubit = CatalogCubit(repository: catalogRepo);
    final editorCubit = EditorCubit(repository: saveRepo);
    final viewportCubit = ViewportCubit(
      repository: viewportRepo,
      frameInterval: const Duration(hours: 1),
    );

    await garageCubit.openSave(sampleSession.gameSiiPath);
    editorCubit.attachVehicle(
      sessionId: sampleSession.sessionId,
      vehicle: sampleTruck,
    );
    await catalogCubit.initialize();

    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.cadStudio(),
        home: Scaffold(
          body: MultiBlocProvider(
            providers: [
              BlocProvider.value(value: setupCubit),
              BlocProvider.value(value: profileCubit),
              BlocProvider.value(value: garageCubit),
              BlocProvider.value(value: catalogCubit),
              BlocProvider.value(value: editorCubit),
              BlocProvider.value(value: viewportCubit),
            ],
            child: const EditorPage(),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    // Non-blocking TruckersMP warning badge is visible in EditorTopBar.
    expect(find.textContaining('TMP: Stacked'), findsOneWidget);

    // Single-click DAF Lower Bar enters Try-On preview without mutating save list yet.
    await tester.tap(find.text('DAF Lower Bar'));
    await tester.pumpAndSettle();
    expect(find.text(AppStrings.editorTryOnAddLayer), findsOneWidget);
    expect(find.text(AppStrings.editorTryOnReplace), findsOneWidget);
    expect(find.text(AppStrings.editorTryOnCancel), findsOneWidget);
    expect(editorCubit.state.vehicle?.accessories.length, 2);

    // Cancel Preview leaves save list untouched.
    await tester.tap(find.text(AppStrings.editorTryOnCancel));
    await tester.pumpAndSettle();
    expect(find.text(AppStrings.editorTryOnAddLayer), findsNothing);
    expect(editorCubit.state.vehicle?.accessories.length, 2);

    // Try-On again, then "+ Add as Stack Layer" commits layer #3!
    await tester.tap(find.text('DAF Lower Bar'));
    await tester.pumpAndSettle();
    await tester.tap(find.text(AppStrings.editorTryOnAddLayer));
    await tester.pumpAndSettle();
    expect(editorCubit.state.vehicle?.accessories.length, 3);

    // Expand b_grill in MountedSlotsTree and enter per-layer Hookup Edit Mode.
    await tester.tap(find.text('b_grill'));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('edit_hookups__nameless.acc.2')));
    await tester.pumpAndSettle();

    // ONLY hookup pins for _nameless.acc.2 render, and catalog shows addon hookups.
    expect(
      find.byKey(const ValueKey('hookup_pin__nameless.acc.2_slot_0')),
      findsOneWidget,
    );
    expect(find.byKey(const ValueKey('slot_pin_b_grill_b_grill')), findsNothing);
    expect(find.text('Lumen Mark I'), findsOneWidget);

    // Exit hookup mode and check Presets tab Export/Import buttons.
    await tester.tap(find.byTooltip(AppStrings.editorHookupExit));
    await tester.pumpAndSettle();
    await tester.tap(find.text(AppStrings.editorTabPresets));
    await tester.pumpAndSettle();
    expect(find.text(AppStrings.editorPresetExport), findsOneWidget);
    expect(find.text(AppStrings.editorPresetImport), findsOneWidget);

    await viewportCubit.close();
    await editorCubit.close();
    await catalogCubit.close();
    await garageCubit.close();
    await profileCubit.close();
    await setupCubit.close();
  });
}
