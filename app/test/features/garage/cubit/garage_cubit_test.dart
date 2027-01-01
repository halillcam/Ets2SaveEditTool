import 'package:bloc_test/bloc_test.dart';
import 'package:ets2_save_editor/features/garage/cubit/garage_cubit.dart';
import 'package:ets2_save_editor/features/garage/cubit/garage_state.dart';
import 'package:ets2_save_editor/features/garage/data/garage_models.dart';
import 'package:ets2_save_editor/features/garage/data/save_repository.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

class _MockSaveRepository extends Mock implements SaveRepository {}

void main() {
  late _MockSaveRepository repo;

  const truck1 = VehicleSummary(
    unitId: '_nameless.1.1.1',
    unitType: 'vehicle',
    isTrailer: false,
    isAssigned: false,
    isPlayerVehicle: false,
    brand: 'scania',
    model: 's_2016',
  );

  const assignedTruck = VehicleSummary(
    unitId: '_nameless.1.1.2',
    unitType: 'vehicle',
    isTrailer: false,
    isAssigned: true,
    isPlayerVehicle: true,
    brand: 'volvo',
    model: 'fh16',
  );

  const trailer1 = VehicleSummary(
    unitId: '_nameless.2.1.1',
    unitType: 'trailer',
    isTrailer: true,
    isAssigned: false,
    isPlayerVehicle: false,
    brand: 'krone',
    model: 'profilinerhd',
  );

  const session = SaveSession(
    sessionId: 'save_1',
    gameSiiPath: r'C:\tmp\game.sii',
    sourceFormat: 'text',
    playerUnitId: '_nameless.0.0.1',
    assignedTruckId: '_nameless.1.1.2',
    myTruckId: '_nameless.1.1.2',
    trucks: [truck1, assignedTruck],
    trailers: [trailer1],
    totalUnits: 120,
    integrity: IntegrityReport(
      ok: true,
      vehiclesChecked: 2,
      trailersChecked: 1,
      accessoriesChecked: 40,
    ),
  );

  setUp(() {
    repo = _MockSaveRepository();
    when(() => repo.closeSaveSession(sessionId: any(named: 'sessionId')))
        .thenAnswer((_) async {});
  });

  group('GarageCubit', () {
    blocTest<GarageCubit, GarageState>(
      'opens save session and auto-selects assigned truck',
      build: () {
        when(() => repo.openSave(gameSiiPath: session.gameSiiPath))
            .thenAnswer((_) async => session);
        return GarageCubit(repository: repo);
      },
      act: (cubit) => cubit.openSave(session.gameSiiPath),
      expect: () => [
        const GarageState(status: GarageStatus.loading),
        const GarageState(
          status: GarageStatus.ready,
          session: session,
          selectedVehicle: assignedTruck,
        ),
      ],
    );

    blocTest<GarageCubit, GarageState>(
      'selects trailer and closes session cleanly',
      build: () => GarageCubit(repository: repo),
      seed: () => const GarageState(
        status: GarageStatus.ready,
        session: session,
        selectedVehicle: assignedTruck,
      ),
      act: (cubit) async {
        cubit.selectVehicle(trailer1);
        await cubit.closeSession();
      },
      expect: () => [
        const GarageState(
          status: GarageStatus.ready,
          session: session,
          selectedVehicle: trailer1,
        ),
        const GarageState(),
      ],
    );
  });
}
