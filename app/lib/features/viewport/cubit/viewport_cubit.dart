import 'dart:async';

import 'package:flutter_bloc/flutter_bloc.dart';

import '../../../core/constants/app_sizes.dart';
import '../data/viewport_repository.dart';
import 'viewport_state.dart';

/// Coordinates the lifecycle, resize events, camera gestures, and telemetry
/// of the native 3D viewport.
class ViewportCubit extends Cubit<ViewportState> {
  ViewportCubit({
    required this._repository,
    this._frameInterval = const Duration(microseconds: 16667),
  }) : super(const ViewportState());

  final ViewportRepository _repository;
  final Duration _frameInterval;

  Timer? _frameTimer;
  bool _isTickInFlight = false;
  bool _isDisposed = false;

  /// Initializes the GPU renderer and starts the 60 FPS frame pump.
  Future<void> initialize({required int width, required int height}) async {
    if (state.status == ViewportStatus.initializing ||
        state.status == ViewportStatus.ready) {
      return;
    }

    final clampedWidth = _clampExtent(width);
    final clampedHeight = _clampExtent(height);

    emit(
      state.copyWith(
        status: ViewportStatus.initializing,
        width: clampedWidth,
        height: clampedHeight,
        clearError: true,
      ),
    );

    try {
      final textureId = await _repository.initialize(
        width: clampedWidth,
        height: clampedHeight,
      );
      if (isClosed || _isDisposed) {
        return;
      }

      emit(
        state.copyWith(
          status: ViewportStatus.ready,
          textureId: textureId,
          width: clampedWidth,
          height: clampedHeight,
        ),
      );
      _startFrameLoop();
    } catch (error) {
      if (isClosed || _isDisposed) {
        return;
      }
      emit(
        state.copyWith(
          status: ViewportStatus.error,
          errorMessage: error.toString(),
        ),
      );
    }
  }

  /// Retries renderer initialization after a failure.
  Future<void> retry({required int width, required int height}) async {
    _stopFrameLoop();
    emit(const ViewportState());
    await initialize(width: width, height: height);
  }

  /// Resizes the native render target when viewport dimensions change.
  Future<void> resize({required int width, required int height}) async {
    final clampedWidth = _clampExtent(width);
    final clampedHeight = _clampExtent(height);

    if (clampedWidth == state.width && clampedHeight == state.height) {
      return;
    }
    if (state.status != ViewportStatus.ready) {
      return;
    }

    emit(state.copyWith(width: clampedWidth, height: clampedHeight));

    try {
      await _repository.resize(width: clampedWidth, height: clampedHeight);
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Rotates the orbit camera around its target.
  Future<void> orbit({required double deltaX, required double deltaY}) async {
    if (state.status != ViewportStatus.ready) {
      return;
    }
    if (deltaX == 0 && deltaY == 0) {
      return;
    }

    try {
      await _repository.orbit(deltaX: deltaX, deltaY: deltaY);
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Pans the orbit camera target.
  Future<void> pan({required double deltaX, required double deltaY}) async {
    if (state.status != ViewportStatus.ready) {
      return;
    }
    if (deltaX == 0 && deltaY == 0) {
      return;
    }

    try {
      await _repository.pan(deltaX: deltaX, deltaY: deltaY);
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Zooms the orbit camera toward or away from its target.
  Future<void> zoom({required double scrollDelta}) async {
    if (state.status != ViewportStatus.ready || scrollDelta == 0) {
      return;
    }

    try {
      await _repository.zoom(scrollDelta: scrollDelta);
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Resets the camera back to its initial viewpoint.
  Future<void> resetCamera() async {
    if (state.status != ViewportStatus.ready) {
      return;
    }

    try {
      await _repository.resetCamera();
    } catch (error) {
      _emitErrorIfActive(error);
    }
  }

  /// Advances a single frame and updates telemetry metrics.
  Future<void> tickFrame() async {
    if (state.status != ViewportStatus.ready || _isTickInFlight || isClosed) {
      return;
    }

    _isTickInFlight = true;
    try {
      final metrics = await _repository.tickAndGetMetrics();
      if (!isClosed && !_isDisposed && state.status == ViewportStatus.ready) {
        emit(state.copyWith(metrics: metrics));
      }
    } catch (error) {
      _emitErrorIfActive(error);
    } finally {
      _isTickInFlight = false;
    }
  }

  void _startFrameLoop() {
    _stopFrameLoop();
    _frameTimer = Timer.periodic(_frameInterval, (_) {
      unawaited(tickFrame());
    });
  }

  void _stopFrameLoop() {
    _frameTimer?.cancel();
    _frameTimer = null;
  }

  void _emitErrorIfActive(Object error) {
    if (isClosed || _isDisposed) {
      return;
    }
    _stopFrameLoop();
    emit(
      state.copyWith(
        status: ViewportStatus.error,
        errorMessage: error.toString(),
      ),
    );
  }

  int _clampExtent(int value) {
    return value.clamp(
      AppSizes.minViewportExtent,
      AppSizes.maxViewportExtent,
    );
  }

  @override
  Future<void> close() async {
    _isDisposed = true;
    _stopFrameLoop();
    await _repository.dispose();
    return super.close();
  }
}
