import 'package:bloc_test/bloc_test.dart';
import 'package:ets2_save_editor/features/editor/cubit/editor_cubit.dart';
import 'package:ets2_save_editor/features/editor/cubit/editor_state.dart';
import 'package:ets2_save_editor/features/garage/data/garage_models.dart';
import 'package:ets2_save_editor/features/garage/data/save_repository.dart';
import 'package:ets2_save_editor/features/profile/data/profile_models.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

class _MockSaveRepository extends Mock implements SaveRepository {}

void main() {
  late _MockSaveRepository repo;

  const baseVehicle = VehicleSummary(
    unitId: '_nameless.1.1.2',
    unitType: 'vehicle',
    isTrailer: false,
    isAssigned: true,
    isPlayerVehicle: true,
    brand: 'volvo',
    model: 'fh16',
  );

  const stackedAccessory = AccessorySummary(
    accessoryIndex: 0,
    unitId: '_nameless.2a0.1000.0010',
    unitType: 'vehicle_addon_accessory',
    slotCategory: 'b_grill',
    dataPath: '/def/vehicle/truck/daf.xf_euro6/accessory/b_grill/shape1.sii',
    isInterior: false,
    stackIndex: 0,
    stackCount: 2,
    paintColor: RgbColor(r: 1, g: 1, b: 1),
    paintColorRaw: '(&3c809d49, &3c809d49, &3c809d49)',
    refund: 2520,
    slots: [
      SlotHookupPair(
        index: 0,
        slotName: 'slot_2',
        slotHookup: 'smalllight7.addon_hookup',
      ),
    ],
  );

  const editedVehicle = VehicleSummary(
    unitId: '_nameless.1.1.2',
    unitType: 'vehicle',
    isTrailer: false,
    isAssigned: true,
    isPlayerVehicle: true,
    brand: 'volvo',
    model: 'fh16',
    accessories: [stackedAccessory],
  );

  const mutationAfterImport = SaveMutation(
    vehicle: editedVehicle,
    dirty: true,
    canUndo: true,
    canRedo: false,
    undoCount: 1,
    redoCount: 0,
    lastActionLabel: 'import_snippet',
  );

  const mutationAfterUndo = SaveMutation(
    vehicle: baseVehicle,
    dirty: false,
    canUndo: false,
    canRedo: true,
    undoCount: 0,
    redoCount: 1,
  );

  setUp(() {
    repo = _MockSaveRepository();
  });

  group('EditorCubit', () {
    blocTest<EditorCubit, EditorState>(
      'switches mode, imports snippet with stacked slot report, undoes and redoes',
      build: () {
        when(
          () => repo.importSnippet(
            sessionId: 'save_1',
            vehicleId: baseVehicle.unitId,
            snippetText: 'vehicle_addon_accessory : _nameless.1 {}',
          ),
        ).thenAnswer(
          (_) async => const SnippetImportResult(
            mutation: mutationAfterImport,
            importedUnitIds: ['_nameless.2a0.1000.0010'],
            oldIds: ['_nameless.1'],
            slotCategories: ['b_grill'],
            stackedSlots: ['b_grill'],
          ),
        );
        when(() => repo.undoEdit(sessionId: 'save_1'))
            .thenAnswer((_) async => mutationAfterUndo);
        when(() => repo.redoEdit(sessionId: 'save_1'))
            .thenAnswer((_) async => mutationAfterImport);
        return EditorCubit(repository: repo);
      },
      act: (cubit) async {
        cubit.attachVehicle(sessionId: 'save_1', vehicle: baseVehicle);
        cubit.setMode(EditorMode.freeSaveEdit);
        await cubit.importSnippet('vehicle_addon_accessory : _nameless.1 {}');
        await cubit.undo();
        await cubit.redo();
      },
      verify: (cubit) {
        expect(cubit.state.isFreeSaveEdit, isTrue);
        expect(cubit.state.dirty, isTrue);
        expect(cubit.state.canUndo, isTrue);
        expect(cubit.state.canRedo, isFalse);
        expect(cubit.state.lastImportStackedSlots, ['b_grill']);
        expect(cubit.state.vehicle?.accessories.length, 1);
      },
    );

    blocTest<EditorCubit, EditorState>(
      'exports snippet and commits backup+save clearing dirty flag',
      build: () {
        when(
          () => repo.exportSnippet(
            sessionId: 'save_1',
            vehicleId: editedVehicle.unitId,
            accessoryIds: const [],
          ),
        ).thenAnswer((_) async => 'vehicle_addon_accessory : _nameless.x {}');
        when(
          () => repo.backupAndSave(
            sessionId: 'save_1',
            backupRoot: null,
            profileId: 'profA',
            saveId: 'quicksave',
            reason: 'editor_save',
          ),
        ).thenAnswer(
          (_) async => const SaveCommitResult(
            backup: BackupEntry(
              backupId: '20270101_120000_000',
              profileId: 'profA',
              saveId: 'quicksave',
              backupDir: r'C:\backups\1',
              createdAtUnixSecs: 1800000000,
              createdAtMs: 0,
              reason: 'editor_save',
              files: ['game.sii', 'info.sii'],
              totalBytes: 100,
              gameSiiSizeBytes: 80,
            ),
            integrity: IntegrityReport(
              ok: true,
              vehiclesChecked: 1,
              trailersChecked: 0,
              accessoriesChecked: 1,
            ),
            targetGameSii: r'C:\tmp\game.sii',
          ),
        );
        return EditorCubit(repository: repo);
      },
      seed: () => const EditorState(
        status: EditorStatus.ready,
        sessionId: 'save_1',
        vehicle: editedVehicle,
        dirty: true,
        canUndo: true,
        undoCount: 1,
      ),
      act: (cubit) async {
        await cubit.exportSnippet();
        await cubit.saveChanges(profileId: 'profA', saveId: 'quicksave');
      },
      verify: (cubit) {
        expect(
          cubit.state.lastExportedSnippet,
          'vehicle_addon_accessory : _nameless.x {}',
        );
        expect(cubit.state.dirty, isFalse);
        expect(cubit.state.lastCommit?.integrity.ok, isTrue);
      },
    );
  });
}
