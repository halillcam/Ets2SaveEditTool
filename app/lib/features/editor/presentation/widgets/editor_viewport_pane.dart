import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../viewport/cubit/viewport_cubit.dart';
import '../../../viewport/cubit/viewport_state.dart';
import '../../../viewport/data/viewport_repository.dart';
import '../../../viewport/presentation/widgets/viewport_gesture_layer.dart';
import '../../../viewport/presentation/widgets/viewport_hookup_pins_overlay.dart';
import '../../../viewport/presentation/widgets/viewport_hud_controls.dart';
import '../../../viewport/presentation/widgets/viewport_slot_pins_overlay.dart';
import '../../../viewport/presentation/widgets/viewport_status_view.dart';
import '../../../viewport/presentation/widgets/viewport_texture_view.dart';
import '../../data/editor_models.dart';
import 'try_on_action_bar.dart';

/// Central live DX12 3D viewport pane with fine-grained `BlocSelector` isolation.
///
/// 60 Hz frame ticks rebuild only the telemetry pill and (when pin coordinates
/// change) the lightweight [ViewportSlotPinsOverlay] layer.
class EditorViewportPane extends StatefulWidget {
  const EditorViewportPane({
    super.key,
    required this.onSlotPinTap,
    required this.onHookupPinTap,
    this.pendingPreview,
    required this.onPreviewReplace,
    required this.onPreviewAddStackLayer,
    required this.onPreviewCancel,
  });

  final ValueChanged<ViewportSlotPin> onSlotPinTap;
  final ValueChanged<ViewportHookupPin> onHookupPinTap;
  final TryOnPreview? pendingPreview;
  final VoidCallback onPreviewReplace;
  final VoidCallback onPreviewAddStackLayer;
  final VoidCallback onPreviewCancel;

  @override
  State<EditorViewportPane> createState() => _EditorViewportPaneState();
}

class _EditorViewportPaneState extends State<EditorViewportPane> {
  Size _lastReportedSize = Size.zero;

  void _syncViewportSize(Size logicalSize) {
    if (logicalSize.width <= 0 || logicalSize.height <= 0) {
      return;
    }
    if (logicalSize == _lastReportedSize) {
      return;
    }
    _lastReportedSize = logicalSize;

    final dpr = MediaQuery.devicePixelRatioOf(context);
    final physicalWidth = (logicalSize.width * dpr).round();
    final physicalHeight = (logicalSize.height * dpr).round();

    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) {
        return;
      }
      final cubit = context.read<ViewportCubit>();
      if (cubit.state.status == ViewportStatus.initial) {
        cubit.initialize(width: physicalWidth, height: physicalHeight);
      } else if (cubit.state.status == ViewportStatus.ready) {
        cubit.resize(width: physicalWidth, height: physicalHeight);
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    return ColoredBox(
      color: AppColors.surfaceContainerLowest,
      child: LayoutBuilder(
        builder: (context, constraints) {
          _syncViewportSize(constraints.biggest);
          final cubit = context.read<ViewportCubit>();

          return BlocBuilder<ViewportCubit, ViewportState>(
            buildWhen: (prev, curr) =>
                prev.status != curr.status ||
                prev.textureId != curr.textureId ||
                prev.errorMessage != curr.errorMessage ||
                prev.isSceneBusy != curr.isSceneBusy,
            builder: (context, state) {
              if (state.status == ViewportStatus.error) {
                return ViewportErrorView(
                  message:
                      state.errorMessage ?? AppStrings.statusUnknownError,
                  onRetry: () {
                    final dpr = MediaQuery.devicePixelRatioOf(context);
                    cubit.retry(
                      width: (constraints.maxWidth * dpr).round(),
                      height: (constraints.maxHeight * dpr).round(),
                    );
                  },
                );
              }
              if (state.status != ViewportStatus.ready ||
                  state.textureId == null) {
                return const ViewportLoadingView();
              }

              return Stack(
                fit: StackFit.expand,
                children: [
                  ViewportGestureLayer(
                    onOrbit: (dx, dy) => cubit.orbit(deltaX: dx, deltaY: dy),
                    onPan: (dx, dy) => cubit.pan(deltaX: dx, deltaY: dy),
                    onZoom: (delta) => cubit.zoom(scrollDelta: delta),
                    child: ViewportTextureView(textureId: state.textureId!),
                  ),
                  const _ViewfinderReticle(),
                  BlocSelector<
                    ViewportCubit,
                    ViewportState,
                    ({
                      bool show,
                      List<ViewportSlotPin> pins,
                      String? selected,
                      String? editingHookupUnitId,
                      List<ViewportHookupPin> hookupPins,
                      String? selectedHookupSlotName,
                    })
                  >(
                    selector: (s) => (
                      show: s.showSlotPins,
                      pins: s.slotPins,
                      selected: s.selectedSlotCategory,
                      editingHookupUnitId: s.editingHookupUnitId,
                      hookupPins: s.hookupPins,
                      selectedHookupSlotName: s.selectedHookupSlotName,
                    ),
                    builder: (_, slice) {
                      if (slice.editingHookupUnitId != null) {
                        return ViewportHookupPinsOverlay(
                          pins: slice.hookupPins,
                          selectedSlotName: slice.selectedHookupSlotName,
                          onPinTap: widget.onHookupPinTap,
                        );
                      }
                      if (!slice.show) {
                        return const SizedBox.shrink();
                      }
                      return ViewportSlotPinsOverlay(
                        pins: slice.pins,
                        selectedSlotCategory: slice.selected,
                        onPinTap: widget.onSlotPinTap,
                      );
                    },
                  ),
                  Positioned(
                    top: AppSizes.radiusLg + 2,
                    left: AppSizes.radiusLg + 2,
                    child: BlocSelector<
                      ViewportCubit,
                      ViewportState,
                      ({double fps, int? gpuBytes, int? partCount})
                    >(
                      selector: (s) => (
                        fps: s.metrics?.fps ?? 0,
                        gpuBytes: s.sceneStats?.totalGpuBytes,
                        partCount: s.sceneStats?.partCount,
                      ),
                      builder: (_, slice) => ViewportTelemetryPill(
                        fps: slice.fps,
                        gpuBytes: slice.gpuBytes,
                        partCount: slice.partCount,
                      ),
                    ),
                  ),
                  Positioned(
                    top: AppSizes.radiusLg + 2,
                    right: AppSizes.radiusLg + 2,
                    child: BlocSelector<
                      ViewportCubit,
                      ViewportState,
                      ({
                        ViewportCameraMode mode,
                        bool showPins,
                        bool showLocators,
                      })
                    >(
                      selector: (s) => (
                        mode: s.cameraMode,
                        showPins: s.showSlotPins,
                        showLocators: s.showLocators,
                      ),
                      builder: (_, slice) => ViewportModeBar(
                        cameraMode: slice.mode,
                        showSlotPins: slice.showPins,
                        showLocators: slice.showLocators,
                        onSelectMode: cubit.setCameraMode,
                        onToggleSlotPins: cubit.toggleSlotPins,
                        onToggleLocators: cubit.toggleLocators,
                      ),
                    ),
                  ),
                  Positioned(
                    bottom: AppSizes.radiusLg + 2,
                    left: 0,
                    right: 0,
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        if (widget.pendingPreview != null) ...[
                          TryOnActionBar(
                            preview: widget.pendingPreview!,
                            onReplace: widget.onPreviewReplace,
                            onAddAsStackLayer: widget.onPreviewAddStackLayer,
                            onCancel: widget.onPreviewCancel,
                          ),
                          const SizedBox(height: AppSpacing.sm),
                        ],
                        Center(
                          child: BlocSelector<
                            ViewportCubit,
                            ViewportState,
                            ({
                              ViewportCameraPreset preset,
                              ViewportCameraMode mode,
                              bool showPins,
                            })
                          >(
                            selector: (s) => (
                              preset: s.activePreset,
                              mode: s.cameraMode,
                              showPins: s.showSlotPins,
                            ),
                            builder: (_, slice) => ViewportPresetBar(
                              activePreset: slice.preset,
                              cameraMode: slice.mode,
                              showSlotPins: slice.showPins,
                              onSelectPreset: cubit.setCameraPreset,
                              onToggleSlotPins: cubit.toggleSlotPins,
                              onResetCamera: cubit.resetCamera,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                  if (state.isSceneBusy)
                    const ColoredBox(
                      color: AppColors.surfaceOverlay,
                      child: Center(
                        child: CircularProgressIndicator(
                          strokeWidth: AppSizes.loadingStrokeWidth,
                          color: AppColors.primaryContainer,
                        ),
                      ),
                    ),
                ],
              );
            },
          );
        },
      ),
    );
  }
}

class _ViewfinderReticle extends StatelessWidget {
  const _ViewfinderReticle();

  @override
  Widget build(BuildContext context) {
    return IgnorePointer(
      child: Padding(
        padding: AppPadding.viewportReticleInset,
        child: DecoratedBox(
          decoration: BoxDecoration(
            border: Border.all(
              color: AppColors.reticleBorder,
              width: AppSizes.borderWidth,
            ),
          ),
        ),
      ),
    );
  }
}
