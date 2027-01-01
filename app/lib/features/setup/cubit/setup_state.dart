import 'package:equatable/equatable.dart';

import '../data/setup_models.dart';

/// Lifecycle phase of ETS2 installation discovery and catalog indexing.
enum SetupStatus {
  initial,
  detecting,
  readyToIndex,
  indexing,
  completed,
  error,
}

/// Immutable state owned by [SetupCubit].
class SetupState extends Equatable {
  const SetupState({
    this.status = SetupStatus.initial,
    this.installation,
    this.modsDir,
    this.cacheStatus,
    this.progress,
    this.stats,
    this.errorMessage,
  });

  final SetupStatus status;
  final Ets2Installation? installation;
  final String? modsDir;
  final CacheStatus? cacheStatus;
  final IndexProgress? progress;
  final CatalogStats? stats;
  final String? errorMessage;

  SetupState copyWith({
    SetupStatus? status,
    Ets2Installation? installation,
    String? modsDir,
    bool clearModsDir = false,
    CacheStatus? cacheStatus,
    bool clearCacheStatus = false,
    IndexProgress? progress,
    bool clearProgress = false,
    CatalogStats? stats,
    bool clearStats = false,
    String? errorMessage,
    bool clearError = false,
  }) {
    return SetupState(
      status: status ?? this.status,
      installation: installation ?? this.installation,
      modsDir: clearModsDir ? null : (modsDir ?? this.modsDir),
      cacheStatus:
          clearCacheStatus ? null : (cacheStatus ?? this.cacheStatus),
      progress: clearProgress ? null : (progress ?? this.progress),
      stats: clearStats ? null : (stats ?? this.stats),
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }

  @override
  List<Object?> get props => [
        status,
        installation,
        modsDir,
        cacheStatus,
        progress,
        stats,
        errorMessage,
      ];
}
