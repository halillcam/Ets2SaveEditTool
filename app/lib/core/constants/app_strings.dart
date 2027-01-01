/// Centralized UI strings ready for future localization.
abstract final class AppStrings {
  static const String appTitle = 'ETS2 3D Save Editing Tool (Phase 3 PoC)';
  static const String viewportBadge = 'wgpu DX12 · Zero-Copy Texture';

  static const String statusInitializing = 'Initializing DX12 renderer...';
  static const String statusErrorTitle = '3D Viewport Error';
  static const String statusUnknownError = 'Unknown renderer error';
  static const String actionRetry = 'Retry';
  static const String actionResetCamera = 'Reset Camera';

  static const String presetFront = 'Front';
  static const String presetRear = 'Rear';
  static const String presetLeft = 'Left';
  static const String presetRight = 'Right';
  static const String presetTop = 'Top';
  static const String presetIsometric = 'Iso';

  static const String modeExterior = 'Exterior';
  static const String modeInterior = 'Interior';
  static const String toggleLocators = 'Locators';

  static const String hintOrbit = 'Left Drag: Orbit';
  static const String hintPan = 'Right Drag: Pan';
  static const String hintZoom = 'Scroll: Zoom';

  static String formatFps(double fps) => '${fps.toStringAsFixed(1)} FPS';
  static String formatFrameTime(double ms) => '${ms.toStringAsFixed(2)} ms';
  static String formatResolution(int width, int height) => '${width}x$height';
  static String formatTextureId(int id) => 'Tex #$id';
  static String formatSceneCounts(int parts, int drawCalls, int locators) =>
      '$parts parts · $drawCalls draws · $locators loc';
  static String formatCacheMemory(int gpuBytes, int cpuBytes) {
    final gpuMb = gpuBytes / (1024 * 1024);
    final cpuMb = cpuBytes / (1024 * 1024);
    return 'VRAM ${gpuMb.toStringAsFixed(1)} MB · Cache ${cpuMb.toStringAsFixed(1)} MB';
  }
}
