import 'package:equatable/equatable.dart';

/// Frame timing and backend status snapshot returned by the native renderer.
class ViewportMetrics extends Equatable {
  const ViewportMetrics({
    required this.fps,
    required this.frameTimeMs,
    required this.frameCount,
    required this.width,
    required this.height,
    required this.backendName,
    required this.adapterName,
  });

  final double fps;
  final double frameTimeMs;
  final int frameCount;
  final int width;
  final int height;
  final String backendName;
  final String adapterName;

  @override
  List<Object?> get props => [
        fps,
        frameTimeMs,
        frameCount,
        width,
        height,
        backendName,
        adapterName,
      ];
}

/// Abstract gateway between [ViewportCubit] and the Rust 3D rendering backend.
abstract class ViewportRepository {
  /// Initializes the native renderer and registers a shared Flutter texture.
  ///
  /// Returns the Flutter external texture ID to display in a `Texture` widget.
  Future<int> initialize({required int width, required int height});

  /// Resizes the GPU render target in physical pixels.
  Future<void> resize({required int width, required int height});

  /// Rotates the orbit camera by normalized pointer deltas.
  Future<void> orbit({required double deltaX, required double deltaY});

  /// Pans the orbit camera target along the camera plane.
  Future<void> pan({required double deltaX, required double deltaY});

  /// Zooms the orbit camera toward or away from its target.
  Future<void> zoom({required double scrollDelta});

  /// Restores the camera to its default framing.
  Future<void> resetCamera();

  /// Renders a frame when requested or fetches the latest telemetry snapshot.
  Future<ViewportMetrics> tickAndGetMetrics();

  /// Releases native GPU resources and unregisters the Flutter texture.
  Future<void> dispose();
}
