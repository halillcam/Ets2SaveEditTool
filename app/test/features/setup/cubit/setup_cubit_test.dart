import 'dart:async';

import 'package:bloc_test/bloc_test.dart';
import 'package:ets2_save_editor/features/setup/cubit/setup_cubit.dart';
import 'package:ets2_save_editor/features/setup/cubit/setup_state.dart';
import 'package:ets2_save_editor/features/setup/data/setup_models.dart';
import 'package:ets2_save_editor/features/setup/data/setup_repository.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

class _MockSetupRepository extends Mock implements SetupRepository {}

void main() {
  late _MockSetupRepository repository;

  const validInstall = Ets2Installation(
    installDir: r'C:\Games\ETS2',
    detectedVia: 'steam_library',
    isValid: true,
    dlcCount: 5,
    modCount: 1,
    archives: [
      ArchiveInfo(
        name: 'def.scs',
        path: r'C:\Games\ETS2\def.scs',
        size: 1000,
        mtimeUnixSecs: 100,
        isDlc: false,
        isMod: false,
      ),
    ],
  );

  const staleCache = CacheStatus(
    exists: false,
    isValid: false,
    dbPath: r'C:\cache\catalog.sqlite',
    dbSizeBytes: 0,
    totalItems: 0,
    reason: 'cache_missing',
  );

  const validCache = CacheStatus(
    exists: true,
    isValid: true,
    dbPath: r'C:\cache\catalog.sqlite',
    dbSizeBytes: 4096,
    indexedAtUnix: 200,
    totalItems: 42,
    reason: 'up_to_date',
  );

  const sampleStats = CatalogStats(
    dbPath: r'C:\cache\catalog.sqlite',
    dbSizeBytes: 4096,
    ets2Dir: r'C:\Games\ETS2',
    indexedAtUnix: 200,
    totalItems: 42,
    truckBrands: 7,
    trailerBrands: 4,
    truckParts: 20,
    trailerParts: 10,
    wheelParts: 5,
    paintJobs: 7,
    companyPaintJobs: 3,
    companies: 8,
    archivesIndexed: 8,
    dlcCount: 5,
    modCount: 1,
  );

  setUp(() {
    repository = _MockSetupRepository();
  });

  group('SetupCubit', () {
    blocTest<SetupCubit, SetupState>(
      'detectInstallation emits completed when cache is valid',
      build: () {
        when(() => repository.detectInstallation())
            .thenAnswer((_) async => validInstall);
        when(
          () => repository.checkCacheStatus(
            ets2Dir: validInstall.installDir,
            modsDir: null,
            cachePath: null,
          ),
        ).thenAnswer((_) async => validCache);
        when(() => repository.loadStats(cachePath: null))
            .thenAnswer((_) async => sampleStats);
        return SetupCubit(repository: repository);
      },
      act: (cubit) => cubit.detectInstallation(),
      expect: () => const [
        SetupState(status: SetupStatus.detecting),
        SetupState(
          status: SetupStatus.completed,
          installation: validInstall,
          cacheStatus: validCache,
          stats: sampleStats,
        ),
      ],
    );

    blocTest<SetupCubit, SetupState>(
      'detectInstallation emits readyToIndex when cache is missing',
      build: () {
        when(() => repository.detectInstallation())
            .thenAnswer((_) async => validInstall);
        when(
          () => repository.checkCacheStatus(
            ets2Dir: validInstall.installDir,
            modsDir: null,
            cachePath: null,
          ),
        ).thenAnswer((_) async => staleCache);
        return SetupCubit(repository: repository);
      },
      act: (cubit) => cubit.detectInstallation(),
      expect: () => const [
        SetupState(status: SetupStatus.detecting),
        SetupState(
          status: SetupStatus.readyToIndex,
          installation: validInstall,
          cacheStatus: staleCache,
        ),
      ],
    );

    blocTest<SetupCubit, SetupState>(
      'validateManualDirectory rejects empty path without calling repository',
      build: () => SetupCubit(repository: repository),
      act: (cubit) => cubit.validateManualDirectory(path: '   '),
      expect: () => const [
        SetupState(
          status: SetupStatus.error,
          errorMessage: 'ETS2 directory path must not be empty',
        ),
      ],
      verify: (_) {
        verifyNever(
          () => repository.validateDirectory(
            path: any(named: 'path'),
            modsDir: any(named: 'modsDir'),
          ),
        );
      },
    );

    blocTest<SetupCubit, SetupState>(
      'validateManualDirectory surfaces error when archive validation fails',
      build: () {
        const invalidInstall = Ets2Installation(
          installDir: r'C:\Invalid',
          detectedVia: 'manual',
          isValid: false,
          dlcCount: 0,
          modCount: 0,
          archives: [],
        );
        when(
          () => repository.validateDirectory(
            path: r'C:\Invalid',
            modsDir: null,
          ),
        ).thenAnswer((_) async => invalidInstall);
        return SetupCubit(repository: repository);
      },
      act: (cubit) => cubit.validateManualDirectory(path: r'C:\Invalid'),
      expect: () => [
        const SetupState(status: SetupStatus.detecting),
        const SetupState(
          status: SetupStatus.error,
          installation: Ets2Installation(
            installDir: r'C:\Invalid',
            detectedVia: 'manual',
            isValid: false,
            dlcCount: 0,
            modCount: 0,
            archives: [],
          ),
          errorMessage: 'Selected directory is missing base.scs or def.scs',
        ),
      ],
    );

    blocTest<SetupCubit, SetupState>(
      'startIndexing streams progress and completes with stats',
      build: () {
        when(
          () => repository.buildIndex(
            ets2Dir: validInstall.installDir,
            modsDir: null,
            cachePath: null,
            forceRebuild: true,
          ),
        ).thenAnswer((_) {
          final controller = StreamController<IndexProgress>();
          scheduleMicrotask(() {
            controller.add(
              const IndexProgress(
                stage: 'indexing',
                currentArchive: 'def.scs',
                archivesDone: 1,
                archivesTotal: 2,
                itemsIndexed: 25,
              ),
            );
            controller.add(
              const IndexProgress(
                stage: 'done',
                currentArchive: '',
                archivesDone: 2,
                archivesTotal: 2,
                itemsIndexed: 42,
              ),
            );
            controller.close();
          });
          return controller.stream;
        });
        when(() => repository.loadStats(cachePath: null))
            .thenAnswer((_) async => sampleStats);
        return SetupCubit(repository: repository);
      },
      seed: () => const SetupState(
        status: SetupStatus.readyToIndex,
        installation: validInstall,
      ),
      act: (cubit) => cubit.startIndexing(forceRebuild: true),
      expect: () => const [
        SetupState(
          status: SetupStatus.indexing,
          installation: validInstall,
        ),
        SetupState(
          status: SetupStatus.indexing,
          installation: validInstall,
          progress: IndexProgress(
            stage: 'indexing',
            currentArchive: 'def.scs',
            archivesDone: 1,
            archivesTotal: 2,
            itemsIndexed: 25,
          ),
        ),
        SetupState(
          status: SetupStatus.indexing,
          installation: validInstall,
          progress: IndexProgress(
            stage: 'done',
            currentArchive: '',
            archivesDone: 2,
            archivesTotal: 2,
            itemsIndexed: 42,
          ),
        ),
        SetupState(
          status: SetupStatus.completed,
          installation: validInstall,
          progress: IndexProgress(
            stage: 'done',
            currentArchive: '',
            archivesDone: 2,
            archivesTotal: 2,
            itemsIndexed: 42,
          ),
          stats: sampleStats,
        ),
      ],
    );
  });
}
