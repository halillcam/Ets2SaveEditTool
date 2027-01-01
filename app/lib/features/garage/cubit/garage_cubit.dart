import 'package:flutter_bloc/flutter_bloc.dart';

import '../data/garage_models.dart';
import '../data/save_repository.dart';
import 'garage_state.dart';

/// Manages opening/closing a save session and selecting trucks or trailers.
class GarageCubit extends Cubit<GarageState> {
  GarageCubit({required this._repository}) : super(const GarageState());

  final SaveRepository _repository;

  /// Opens `game.sii`, closes any prior session, and selects the assigned truck when present.
  Future<void> openSave(String gameSiiPath) async {
    final previousId = state.session?.sessionId;
    emit(state.copyWith(status: GarageStatus.loading, clearError: true));

    try {
      if (previousId != null) {
        await _repository.closeSaveSession(sessionId: previousId);
      }
      final session = await _repository.openSave(gameSiiPath: gameSiiPath);
      if (isClosed) {
        await _repository.closeSaveSession(sessionId: session.sessionId);
        return;
      }
      final defaultVehicle = _pickInitialVehicle(session);
      emit(
        state.copyWith(
          status: GarageStatus.ready,
          session: session,
          selectedVehicle: defaultVehicle,
          clearSelectedVehicle: defaultVehicle == null,
        ),
      );
    } catch (error) {
      if (!isClosed) {
        emit(
          state.copyWith(
            status: GarageStatus.error,
            errorMessage: error.toString(),
          ),
        );
      }
    }
  }

  /// Selects a truck or trailer from the active garage session.
  void selectVehicle(VehicleSummary vehicle) {
    emit(state.copyWith(selectedVehicle: vehicle, clearError: true));
  }

  /// Replaces an updated vehicle summary inside the active session after an editor mutation.
  void applyUpdatedVehicle(VehicleSummary updated) {
    final session = state.session;
    if (session == null) {
      return;
    }
    final nextTrucks = updated.isTrailer
        ? session.trucks
        : session.trucks
            .map((t) => t.unitId == updated.unitId ? updated : t)
            .toList(growable: false);
    final nextTrailers = updated.isTrailer
        ? session.trailers
            .map((t) => t.unitId == updated.unitId ? updated : t)
            .toList(growable: false)
        : session.trailers;

    emit(
      state.copyWith(
        session: SaveSession(
          sessionId: session.sessionId,
          gameSiiPath: session.gameSiiPath,
          sourceFormat: session.sourceFormat,
          playerUnitId: session.playerUnitId,
          assignedTruckId: session.assignedTruckId,
          myTruckId: session.myTruckId,
          myTrailerId: session.myTrailerId,
          trucks: nextTrucks,
          trailers: nextTrailers,
          totalUnits: session.totalUnits,
          integrity: session.integrity,
        ),
        selectedVehicle: state.selectedVehicle?.unitId == updated.unitId
            ? updated
            : state.selectedVehicle,
      ),
    );
  }

  /// Closes the active save session and clears garage state.
  Future<void> closeSession() async {
    final id = state.session?.sessionId;
    if (id != null) {
      await _repository.closeSaveSession(sessionId: id);
    }
    if (!isClosed) {
      emit(const GarageState());
    }
  }

  VehicleSummary? _pickInitialVehicle(SaveSession session) {
    if (session.assignedTruckId != null) {
      for (final truck in session.trucks) {
        if (truck.unitId == session.assignedTruckId) {
          return truck;
        }
      }
    }
    if (session.myTruckId != null) {
      for (final truck in session.trucks) {
        if (truck.unitId == session.myTruckId) {
          return truck;
        }
      }
    }
    if (session.trucks.isNotEmpty) {
      return session.trucks.first;
    }
    if (session.trailers.isNotEmpty) {
      return session.trailers.first;
    }
    return null;
  }

  @override
  Future<void> close() async {
    final id = state.session?.sessionId;
    if (id != null) {
      await _repository.closeSaveSession(sessionId: id);
    }
    return super.close();
  }
}
