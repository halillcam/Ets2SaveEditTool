import 'dart:async';

import 'package:flutter_bloc/flutter_bloc.dart';

import '../data/setup_models.dart';
import '../data/setup_repository.dart';
import 'setup_state.dart';

/// Coordinates ETS2 installation detection, manual validation, cache checks,
/// and streaming SQLite catalog indexing.
class SetupCubit extends Cubit<SetupState> {
  SetupCubit({required this._repository}) : super(const SetupState());

  final SetupRepository _repository;
  StreamSubscription<IndexProgress>? _indexSubscription;

  /// Automatically detects the local ETS2 installation and checks cache freshness.
  Future<void> detectInstallation({String? cachePath}) async {
    emit(
      state.copyWith(
        status: SetupStatus.detecting,
        clearError: true,
        clearProgress: true,
      ),
    );

    try {
      final install = await _repository.detectInstallation();
      final cache = await _repository.checkCacheStatus(
        ets2Dir: install.installDir,
        modsDir: state.modsDir,
        cachePath: cachePath,
      );
      CatalogStats? stats;
      if (cache.isValid) {
        stats = await _repository.loadStats(cachePath: cachePath);
      }

      if (isClosed) {
        return;
      }

      emit(
        state.copyWith(
          status: cache.isValid
              ? SetupStatus.completed
              : SetupStatus.readyToIndex,
          installation: install,
          cacheStatus: cache,
          stats: stats,
          clearStats: !cache.isValid,
        ),
      );
    } catch (error) {
      if (isClosed) {
        return;
      }
      emit(
        state.copyWith(
          status: SetupStatus.error,
          errorMessage: error.toString(),
        ),
      );
    }
  }

  /// Validates a manually selected ETS2 folder and optional mod directory.
  Future<void> validateManualDirectory({
    required String path,
    String? modsDir,
    String? cachePath,
  }) async {
    final normalizedPath = path.trim();
    if (normalizedPath.isEmpty) {
      emit(
        state.copyWith(
          status: SetupStatus.error,
          errorMessage: 'ETS2 directory path must not be empty',
        ),
      );
      return;
    }

    final normalizedMods = modsDir?.trim().isEmpty ?? true
        ? null
        : modsDir!.trim();

    emit(
      state.copyWith(
        status: SetupStatus.detecting,
        modsDir: normalizedMods,
        clearModsDir: normalizedMods == null,
        clearError: true,
        clearProgress: true,
      ),
    );

    try {
      final install = await _repository.validateDirectory(
        path: normalizedPath,
        modsDir: normalizedMods,
      );
      if (!install.isValid) {
        if (!isClosed) {
          emit(
            state.copyWith(
              status: SetupStatus.error,
              installation: install,
              errorMessage:
                  'Selected directory is missing base.scs or def.scs',
            ),
          );
        }
        return;
      }

      final cache = await _repository.checkCacheStatus(
        ets2Dir: install.installDir,
        modsDir: normalizedMods,
        cachePath: cachePath,
      );
      CatalogStats? stats;
      if (cache.isValid) {
        stats = await _repository.loadStats(cachePath: cachePath);
      }

      if (isClosed) {
        return;
      }

      emit(
        state.copyWith(
          status: cache.isValid
              ? SetupStatus.completed
              : SetupStatus.readyToIndex,
          installation: install,
          cacheStatus: cache,
          stats: stats,
          clearStats: !cache.isValid,
        ),
      );
    } catch (error) {
      if (isClosed) {
        return;
      }
      emit(
        state.copyWith(
          status: SetupStatus.error,
          errorMessage: error.toString(),
        ),
      );
    }
  }

  /// Starts building (or reusing) the SQLite catalog cache and streams progress.
  Future<void> startIndexing({
    String? cachePath,
    bool forceRebuild = false,
  }) async {
    final install = state.installation;
    if (install == null || !install.isValid) {
      emit(
        state.copyWith(
          status: SetupStatus.error,
          errorMessage: 'Valid ETS2 installation must be selected first',
        ),
      );
      return;
    }

    await _indexSubscription?.cancel();
    _indexSubscription = null;

    emit(
      state.copyWith(
        status: SetupStatus.indexing,
        clearError: true,
        clearProgress: true,
      ),
    );

    final completer = Completer<void>();

    _indexSubscription = _repository
        .buildIndex(
          ets2Dir: install.installDir,
          modsDir: state.modsDir,
          cachePath: cachePath,
          forceRebuild: forceRebuild,
        )
        .listen(
          (progress) {
            if (!isClosed) {
              emit(state.copyWith(progress: progress));
            }
          },
          onError: (Object error) {
            if (!isClosed) {
              emit(
                state.copyWith(
                  status: SetupStatus.error,
                  errorMessage: error.toString(),
                ),
              );
            }
            if (!completer.isCompleted) {
              completer.complete();
            }
          },
          onDone: () async {
            try {
              if (!isClosed && state.status == SetupStatus.indexing) {
                final stats = await _repository.loadStats(cachePath: cachePath);
                if (!isClosed) {
                  emit(
                    state.copyWith(
                      status: SetupStatus.completed,
                      stats: stats,
                    ),
                  );
                }
              }
            } catch (error) {
              if (!isClosed) {
                emit(
                  state.copyWith(
                    status: SetupStatus.error,
                    errorMessage: error.toString(),
                  ),
                );
              }
            } finally {
              if (!completer.isCompleted) {
                completer.complete();
              }
            }
          },
          cancelOnError: true,
        );

    await completer.future;
  }

  /// Cancels any active indexing progress subscription.
  Future<void> cancelIndexing() async {
    await _indexSubscription?.cancel();
    _indexSubscription = null;
    if (!isClosed && state.status == SetupStatus.indexing) {
      emit(state.copyWith(status: SetupStatus.readyToIndex));
    }
  }

  @override
  Future<void> close() async {
    await _indexSubscription?.cancel();
    _indexSubscription = null;
    return super.close();
  }
}
