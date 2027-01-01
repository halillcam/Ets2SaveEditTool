import 'package:ets2_save_editor/core/constants/app_strings.dart';
import 'package:ets2_save_editor/core/theme/app_theme.dart';
import 'package:ets2_save_editor/features/catalog/cubit/catalog_cubit.dart';
import 'package:ets2_save_editor/features/catalog/data/catalog_models.dart';
import 'package:ets2_save_editor/features/catalog/data/catalog_repository.dart';
import 'package:ets2_save_editor/features/editor/cubit/editor_cubit.dart';
import 'package:ets2_save_editor/features/editor/presentation/pages/editor_page.dart';
import 'package:ets2_save_editor/features/garage/cubit/garage_cubit.dart';
import 'package:ets2_save_editor/features/garage/data/garage_models.dart';
import 'package:ets2_save_editor/features/garage/data/save_repository.dart';
import 'package:ets2_save_editor/features/garage/presentation/pages/garage_page.dart';
import 'package:ets2_save_editor/features/profile/cubit/profile_cubit.dart';
import 'package:ets2_save_editor/features/profile/data/profile_models.dart';
import 'package:ets2_save_editor/features/profile/data/profile_repository.dart';
import 'package:ets2_save_editor/features/profile/presentation/pages/profiles_page.dart';
import 'package:ets2_save_editor/features/setup/cubit/setup_cubit.dart';
import 'package:ets2_save_editor/features/setup/data/setup_models.dart';
import 'package:ets2_save_editor/features/setup/data/setup_repository.dart';
import 'package:ets2_save_editor/features/setup/presentation/pages/setup_page.dart';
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
  const sampleInstall = Ets2Installation(
    installDir: r'C:\ETS2',
    detectedVia: 'steam',
    isValid: true,
    dlcCount: 12,
    modCount: 2,
    archives: [],
  );

  const sampleStats = CatalogStats(
    dbPath: r'C:\cache\catalog.db',
    dbSizeBytes: 10 * 1024 * 1024,
    ets2Dir: r'C:\ETS2',
    indexedAtUnix: 1700000000,
    totalItems: 89695,
    truckBrands: 8,
    trailerBrands: 4,
    truckParts: 54210,
    trailerParts: 15000,
    wheelParts: 6840,
    paintJobs: 10000,
    companyPaintJobs: 3645,
    companies: 45,
    archivesIndexed: 112,
    dlcCount: 108,
    modCount: 0,
  );

  const sampleCache = CacheStatus(
    exists: true,
    isValid: true,
    dbPath: r'C:\cache\catalog.db',
    dbSizeBytes: 10 * 1024 * 1024,
    totalItems: 89695,
    reason: 'fresh',
  );

  const sampleProfileLocal = ProfileInfo(
    id: '2F414952',
    displayName: 'EuroHaul_Local',
    profilePath: r'C:\profiles\2F414952',
    isSteamProfile: false,
    saveCount: 2,
    steamCloud: SteamCloudStatus(
      isCloudProfile: false,
      detectionSource: 'local',
    ),
  );

  const sampleProfileCloud = ProfileInfo(
    id: '53544541',
    displayName: 'Main_Cloud',
    profilePath: r'C:\steam_profiles\53544541',
    isSteamProfile: true,
    saveCount: 1,
    steamCloud: SteamCloudStatus(
      isCloudProfile: true,
      detectionSource: 'steam_profiles',
      warningMessage: 'Steam Cloud overwrites local edits.',
    ),
  );

  const sampleSlot = SaveSlotInfo(
    slotId: 'quicksave',
    displayName: 'Quicksave',
    slotKind: 'quicksave',
    saveDir: r'C:\save\quicksave',
    gameSiiPath: r'C:\save\quicksave\game.sii',
    gameSiiSizeBytes: 4096,
    gameSiiFormat: 'ScsC',
    moneyAccount: 2480950,
    infoSiiPresent: true,
  );

  const sampleBackup = BackupEntry(
    backupId: 'bk_1',
    profileId: '2F414952',
    saveId: 'quicksave',
    backupDir: r'C:\backups\bk_1',
    createdAtUnixSecs: 1700000000,
    createdAtMs: 0,
    reason: 'auto_pre_save',
    files: ['game.sii'],
    totalBytes: 4096,
    gameSiiSizeBytes: 4096,
  );

  const sampleTruck = VehicleSummary(
    unitId: '_nameless.truck.1',
    unitType: 'vehicle',
    isTrailer: false,
    isAssigned: true,
    isPlayerVehicle: true,
    brand: 'volvo',
    model: 'fh16_2021',
    licensePlate: 'ETS 2027',
    odometer: 12450,
    accessories: [
      AccessorySummary(
        accessoryIndex: 0,
        unitId: '_nameless.acc.1',
        unitType: 'vehicle_addon_accessory',
        slotCategory: 'b_grill',
        dataPath: '/def/vehicle/truck/volvo.fh16_2021/accessory/b_grill/low.sii',
        isInterior: false,
        stackIndex: 0,
        stackCount: 2,
      ),
      AccessorySummary(
        accessoryIndex: 1,
        unitId: '_nameless.acc.2',
        unitType: 'vehicle_addon_accessory',
        slotCategory: 'b_grill',
        dataPath: '/def/vehicle/truck/daf.xf_euro6/accessory/b_grill/daf_bar.sii',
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

  const sampleTrailer = VehicleSummary(
    unitId: '_nameless.trl.1',
    unitType: 'trailer',
    isTrailer: true,
    isAssigned: false,
    isPlayerVehicle: false,
    brand: 'krone',
    model: 'coolliner',
  );

  const sampleSession = SaveSession(
    sessionId: 'sess_1',
    gameSiiPath: r'C:\save\quicksave\game.sii',
    sourceFormat: 'ScsC',
    assignedTruckId: '_nameless.truck.1',
    trucks: [sampleTruck],
    trailers: [sampleTrailer],
    totalUnits: 2,
    integrity: IntegrityReport(
      ok: true,
      vehiclesChecked: 1,
      trailersChecked: 1,
      accessoriesChecked: 2,
    ),
  );

  setUpAll(() {
    registerFallbackValue(const CatalogQuery());
    registerFallbackValue(ViewportCameraPreset.front);
    registerFallbackValue(ViewportCameraMode.exterior);
    registerFallbackValue(sampleTruck);
    registerFallbackValue(
      const ViewportAccessoryInput(
        unitId: 'u',
        slotCategory: 'b_grill',
        dataPath: 'd',
      ),
    );
  });

  testWidgets('SetupPage displays cache metrics and continues to profiles',
      (tester) async {
    tester.view.physicalSize = const Size(1440, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    final setupRepo = _MockSetupRepo();
    when(() => setupRepo.detectInstallation())
        .thenAnswer((_) async => sampleInstall);
    when(
      () => setupRepo.checkCacheStatus(
        ets2Dir: any(named: 'ets2Dir'),
        modsDir: any(named: 'modsDir'),
        cachePath: any(named: 'cachePath'),
      ),
    ).thenAnswer((_) async => sampleCache);
    when(() => setupRepo.loadStats(cachePath: any(named: 'cachePath')))
        .thenAnswer((_) async => sampleStats);

    final setupCubit = SetupCubit(repository: setupRepo);
    await setupCubit.detectInstallation();

    var continued = false;
    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.cadStudio(),
        home: Scaffold(
          body: BlocProvider.value(
            value: setupCubit,
            child: SetupPage(onContinueToProfiles: () => continued = true),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('89,695'), findsOneWidget);
    expect(find.text(AppStrings.setupCacheHit), findsOneWidget);
    await tester.tap(find.text(AppStrings.setupContinueProfiles));
    await tester.pump();
    expect(continued, isTrue);

    await setupCubit.close();
  });

  testWidgets('ProfilesPage shows Steam Cloud warning and backup restore dialog',
      (tester) async {
    tester.view.physicalSize = const Size(1440, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    final setupRepo = _MockSetupRepo();
    final profileRepo = _MockProfileRepo();
    when(() => profileRepo.listProfiles(docsDir: any(named: 'docsDir')))
        .thenAnswer((_) async => const [sampleProfileLocal, sampleProfileCloud]);
    when(() => profileRepo.listSaveSlots(profilePath: any(named: 'profilePath')))
        .thenAnswer((_) async => const [sampleSlot]);
    when(
      () => profileRepo.listBackups(
        backupRoot: any(named: 'backupRoot'),
        profileId: any(named: 'profileId'),
        saveId: any(named: 'saveId'),
      ),
    ).thenAnswer((_) async => const [sampleBackup]);

    final setupCubit = SetupCubit(repository: setupRepo);
    final profileCubit = ProfileCubit(repository: profileRepo);
    await profileCubit.loadProfiles();
    await profileCubit.selectSlot(sampleSlot);

    SaveSlotInfo? opened;
    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.cadStudio(),
        home: Scaffold(
          body: MultiBlocProvider(
            providers: [
              BlocProvider.value(value: setupCubit),
              BlocProvider.value(value: profileCubit),
            ],
            child: ProfilesPage(onOpenSaveSlot: (slot) => opened = slot),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text(AppStrings.profilesCloudTitle), findsOneWidget);
    expect(find.text('ScsC'), findsOneWidget);

    await tester.tap(find.text(AppStrings.profilesOpenSave));
    await tester.pump();
    expect(opened?.slotId, 'quicksave');

    await tester.tap(find.text(AppStrings.backupsRestore));
    await tester.pumpAndSettle();
    expect(find.text(AppStrings.backupsRestoreTitle), findsOneWidget);
    await tester.tap(find.text(AppStrings.actionCancel));
    await tester.pumpAndSettle();

    await profileCubit.close();
    await setupCubit.close();
  });

  testWidgets('GaragePage switches Trucks/Trailers tabs and triggers Edit in 3D',
      (tester) async {
    tester.view.physicalSize = const Size(1440, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    final saveRepo = _MockSaveRepo();
    final profileRepo = _MockProfileRepo();
    when(() => saveRepo.openSave(gameSiiPath: any(named: 'gameSiiPath')))
        .thenAnswer((_) async => sampleSession);
    when(() => saveRepo.closeSaveSession(sessionId: any(named: 'sessionId')))
        .thenAnswer((_) async {});

    final garageCubit = GarageCubit(repository: saveRepo);
    final profileCubit = ProfileCubit(repository: profileRepo);
    await garageCubit.openSave(sampleSession.gameSiiPath);

    VehicleSummary? edited;
    await tester.pumpWidget(
      MaterialApp(
        theme: AppTheme.cadStudio(),
        home: Scaffold(
          body: MultiBlocProvider(
            providers: [
              BlocProvider.value(value: garageCubit),
              BlocProvider.value(value: profileCubit),
            ],
            child: GaragePage(
              onEditIn3D: (v) => edited = v,
              onGoToProfiles: () {},
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Trucks (1)'), findsOneWidget);
    expect(find.text('Trailers (1)'), findsOneWidget);
    await tester.tap(find.text(AppStrings.garageEditIn3D));
    await tester.pump();
    expect(edited?.unitId, '_nameless.truck.1');

    await tester.tap(find.text('Trailers (1)'));
    await tester.pumpAndSettle();
    expect(find.text('Krone Coolliner'), findsWidgets);

    await garageCubit.close();
    await profileCubit.close();
  });

  testWidgets(
      'EditorPage filters Catalog on 3D slot pin tap and keeps stacked tree synced',
      (tester) async {
    tester.view.physicalSize = const Size(1440, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    final saveRepo = _MockSaveRepo();
    final profileRepo = _MockProfileRepo();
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
    ).thenAnswer(
      (_) async => const CatalogFacets(
        vehicleKinds: ['truck'],
        brands: ['volvo.fh16_2021', 'daf.xf_euro6'],
        categories: ['accessory'],
        slots: ['b_grill'],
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
    ).thenAnswer(
      (_) async => const CatalogPage(
        items: [],
        totalCount: 0,
        limit: 50,
        offset: 0,
      ),
    );

    when(
      () => viewportRepo.initialize(
        width: any(named: 'width'),
        height: any(named: 'height'),
      ),
    ).thenAnswer((_) async => 99);
    when(
      () => viewportRepo.resize(
        width: any(named: 'width'),
        height: any(named: 'height'),
      ),
    ).thenAnswer((_) async {});
    when(() => viewportRepo.dispose()).thenAnswer((_) async {});
    when(() => viewportRepo.tickAndGetMetrics()).thenAnswer(
      (_) async => const ViewportMetrics(
        fps: 120,
        frameTimeMs: 8.3,
        frameCount: 10,
        width: 800,
        height: 600,
        backendName: 'DX12',
        adapterName: 'Test GPU',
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

    final setupRepo = _MockSetupRepo();
    final garageCubit = GarageCubit(repository: saveRepo);
    final profileCubit = ProfileCubit(repository: profileRepo);
    final catalogCubit = CatalogCubit(repository: catalogRepo);
    final editorCubit = EditorCubit(repository: saveRepo);
    final setupCubit = SetupCubit(repository: setupRepo);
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
              BlocProvider.value(value: garageCubit),
              BlocProvider.value(value: profileCubit),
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
    await viewportCubit.tickFrame();
    await tester.pumpAndSettle();

    expect(find.text('b_grill'), findsWidgets);
    expect(find.text('2x'), findsWidgets);
    expect(find.text('120 FPS · DX12'), findsOneWidget);

    await tester.tap(find.byKey(const ValueKey('slot_pin_b_grill_b_grill')));
    await tester.pumpAndSettle();

    expect(catalogCubit.state.query.slot, 'b_grill');
    expect(find.textContaining('slot: b_grill'), findsOneWidget);
    expect(find.textContaining('slot_0 -> smalllight7'), findsOneWidget);

    await tester.tap(find.text(AppStrings.editorSnippetButton));
    await tester.pumpAndSettle();
    expect(find.text(AppStrings.snippetTabImport), findsOneWidget);
    await tester.tap(find.text(AppStrings.actionCancel));
    await tester.pumpAndSettle();

    await viewportCubit.close();
    await setupCubit.close();
    await editorCubit.close();
    await catalogCubit.close();
    await garageCubit.close();
    await profileCubit.close();
  });
}
