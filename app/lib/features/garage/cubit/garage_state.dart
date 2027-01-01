import 'package:equatable/equatable.dart';

import '../data/garage_models.dart';

/// Lifecycle phase of loading and inspecting a save's garage vehicles and trailers.
enum GarageStatus {
  initial,
  loading,
  ready,
  error,
}

/// Immutable state owned by [GarageCubit].
class GarageState extends Equatable {
  const GarageState({
    this.status = GarageStatus.initial,
    this.session,
    this.selectedVehicle,
    this.errorMessage,
  });

  final GarageStatus status;
  final SaveSession? session;
  final VehicleSummary? selectedVehicle;
  final String? errorMessage;

  List<VehicleSummary> get trucks => session?.trucks ?? const [];
  List<VehicleSummary> get trailers => session?.trailers ?? const [];
  bool get hasOpenSession => session != null;

  GarageState copyWith({
    GarageStatus? status,
    SaveSession? session,
    bool clearSession = false,
    VehicleSummary? selectedVehicle,
    bool clearSelectedVehicle = false,
    String? errorMessage,
    bool clearError = false,
  }) {
    return GarageState(
      status: status ?? this.status,
      session: clearSession ? null : (session ?? this.session),
      selectedVehicle: clearSelectedVehicle
          ? null
          : (selectedVehicle ?? this.selectedVehicle),
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }

  @override
  List<Object?> get props => [
        status,
        session,
        selectedVehicle,
        errorMessage,
      ];
}
