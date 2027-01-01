/// Centralized UI strings ready for future localization.
abstract final class AppStrings {
  static const String appTitle = 'ETS2 3D Save Editing Tool (Phase 0 PoC)';
  static const String viewportBadge = 'wgpu DX12 · Zero-Copy Texture';

  static const String statusInitializing = 'Initializing DX12 renderer...';
  static const String statusErrorTitle = '3D Viewport Error';
  static const String statusUnknownError = 'Unknown renderer error';
  static const String actionRetry = 'Retry';
  static const String actionResetCamera = 'Reset Camera';

  static const String hintOrbit = 'Left Drag: Orbit';
  static const String hintPan = 'Right Drag: Pan';
  static const String hintZoom = 'Scroll: Zoom';

  static String formatFps(double fps) => '${fps.toStringAsFixed(1)} FPS';
  static String formatFrameTime(double ms) => '${ms.toStringAsFixed(2)} ms';
  static String formatResolution(int width, int height) => '${width}x$height';
  static String formatTextureId(int id) => 'Tex #$id';
}
