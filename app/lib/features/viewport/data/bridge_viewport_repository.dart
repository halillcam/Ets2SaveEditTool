import 'package:irondash_engine_context/irondash_engine_context.dart';

import '../../../bridge/api/viewport.dart' as frb;
import 'viewport_repository.dart';

/// Production [ViewportRepository] backed by `flutter_rust_bridge` v2 and `wgpu` DX12.
class BridgeViewportRepository implements ViewportRepository {
  const BridgeViewportRepository();

  @override
  Future<int> initialize({required int width, required int height}) async {
    final engineHandle = await EngineContext.instance.getEngineHandle();
    final textureId = frb.initViewport(
      engineHandle: engineHandle,
      width: width,
      height: height,
    );
    return textureId;
  }

  @override
  Future<void> resize({required int width, required int height}) async {
    frb.resizeViewport(width: width, height: height);
  }

  @override
  Future<void> orbit({required double deltaX, required double deltaY}) async {
    frb.orbitCamera(deltaX: deltaX, deltaY: deltaY);
  }

  @override
  Future<void> pan({required double deltaX, required double deltaY}) async {
    frb.panCamera(deltaX: deltaX, deltaY: deltaY);
  }

  @override
  Future<void> zoom({required double scrollDelta}) async {
    frb.zoomCamera(scrollDelta: scrollDelta);
  }

  @override
  Future<void> resetCamera() async {
    frb.resetCamera();
  }

  @override
  Future<ViewportMetrics> tickAndGetMetrics() async {
    final dto = frb.tickViewportFrame();
    return ViewportMetrics(
      fps: dto.fps,
      frameTimeMs: dto.frameTimeMs,
      frameCount: dto.frameCount.toInt(),
      width: dto.width,
      height: dto.height,
      backendName: dto.backendName,
      adapterName: dto.adapterName,
    );
  }

  @override
  Future<void> dispose() async {
    frb.disposeViewport();
  }
}
