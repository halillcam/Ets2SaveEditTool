import 'package:equatable/equatable.dart';

import '../data/viewport_repository.dart';

/// Lifecycle phase of the 3D viewport.
enum ViewportStatus {
  initial,
  initializing,
  ready,
  error,
}

/// Immutable state owned by [ViewportCubit].
class ViewportState extends Equatable {
  const ViewportState({
    this.status = ViewportStatus.initial,
    this.textureId,
    this.width = 0,
    this.height = 0,
    this.metrics,
    this.sceneStats,
    this.cameraMode = ViewportCameraMode.exterior,
    this.activePreset = ViewportCameraPreset.isometric,
    this.showLocators = false,
    this.showSlotPins = true,
    this.slotPins = const [],
    this.selectedSlotCategory,
    this.isSceneBusy = false,
    this.lastAssemblyReport,
    this.lastPartMountReport,
    this.errorMessage,
  });

  final ViewportStatus status;
  final int? textureId;
  final int width;
  final int height;
  final ViewportMetrics? metrics;
  final ViewportSceneStats? sceneStats;
  final ViewportCameraMode cameraMode;
  final ViewportCameraPreset activePreset;
  final bool showLocators;
  final bool showSlotPins;
  final List<ViewportSlotPin> slotPins;
  final String? selectedSlotCategory;
  final bool isSceneBusy;
  final ViewportAssemblyReport? lastAssemblyReport;
  final ViewportPartMountReport? lastPartMountReport;
  final String? errorMessage;

  ViewportState copyWith({
    ViewportStatus? status,
    int? textureId,
    int? width,
    int? height,
    ViewportMetrics? metrics,
    ViewportSceneStats? sceneStats,
    ViewportCameraMode? cameraMode,
    ViewportCameraPreset? activePreset,
    bool? showLocators,
    bool? showSlotPins,
    List<ViewportSlotPin>? slotPins,
    String? selectedSlotCategory,
    bool clearSelectedSlot = false,
    bool? isSceneBusy,
    ViewportAssemblyReport? lastAssemblyReport,
    ViewportPartMountReport? lastPartMountReport,
    String? errorMessage,
    bool clearError = false,
    bool clearSceneReports = false,
  }) {
    return ViewportState(
      status: status ?? this.status,
      textureId: textureId ?? this.textureId,
      width: width ?? this.width,
      height: height ?? this.height,
      metrics: metrics ?? this.metrics,
      sceneStats: sceneStats ?? this.sceneStats,
      cameraMode: cameraMode ?? this.cameraMode,
      activePreset: activePreset ?? this.activePreset,
      showLocators: showLocators ?? this.showLocators,
      showSlotPins: showSlotPins ?? this.showSlotPins,
      slotPins: slotPins ?? this.slotPins,
      selectedSlotCategory: clearSelectedSlot
          ? null
          : (selectedSlotCategory ?? this.selectedSlotCategory),
      isSceneBusy: isSceneBusy ?? this.isSceneBusy,
      lastAssemblyReport: clearSceneReports
          ? null
          : (lastAssemblyReport ?? this.lastAssemblyReport),
      lastPartMountReport: clearSceneReports
          ? null
          : (lastPartMountReport ?? this.lastPartMountReport),
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }

  @override
  List<Object?> get props => [
        status,
        textureId,
        width,
        height,
        metrics,
        sceneStats,
        cameraMode,
        activePreset,
        showLocators,
        showSlotPins,
        slotPins,
        selectedSlotCategory,
        isSceneBusy,
        lastAssemblyReport,
        lastPartMountReport,
        errorMessage,
      ];
}
