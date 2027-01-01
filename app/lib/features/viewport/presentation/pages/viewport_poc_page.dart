import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../cubit/viewport_cubit.dart';
import '../../cubit/viewport_state.dart';
import '../widgets/viewport_camera_toolbar.dart';
import '../widgets/viewport_controls_hint.dart';
import '../widgets/viewport_gesture_layer.dart';
import '../widgets/viewport_metrics_bar.dart';
import '../widgets/viewport_status_view.dart';
import '../widgets/viewport_texture_view.dart';

/// Minimal technical proof-of-concept page hosting the 3D texture.
class ViewportPocPage extends StatelessWidget {
  const ViewportPocPage({super.key});

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: AppColors.background,
      body: LayoutBuilder(
        builder: (context, constraints) {
          final pixelRatio = MediaQuery.devicePixelRatioOf(context);
          final width = constraints.maxWidth.isFinite
              ? (constraints.maxWidth * pixelRatio).round()
              : 0;
          final height = constraints.maxHeight.isFinite
              ? (constraints.maxHeight * pixelRatio).round()
              : 0;

          return BlocBuilder<ViewportCubit, ViewportState>(
            builder: (context, state) {
              final cubit = context.read<ViewportCubit>();

              WidgetsBinding.instance.addPostFrameCallback((_) {
                if (state.status == ViewportStatus.initial) {
                  cubit.initialize(width: width, height: height);
                } else if (state.status == ViewportStatus.ready) {
                  cubit.resize(width: width, height: height);
                }
              });

              return switch (state.status) {
                ViewportStatus.initial ||
                ViewportStatus.initializing =>
                  const ViewportLoadingView(),
                ViewportStatus.error => ViewportErrorView(
                    message: state.errorMessage ?? AppStrings.statusUnknownError,
                    onRetry: () => cubit.retry(width: width, height: height),
                  ),
                ViewportStatus.ready => _ReadyViewportStack(
                    state: state,
                    cubit: cubit,
                  ),
              };
            },
          );
        },
      ),
    );
  }
}

class _ReadyViewportStack extends StatelessWidget {
  const _ReadyViewportStack({
    required this.state,
    required this.cubit,
  });

  final ViewportState state;
  final ViewportCubit cubit;

  @override
  Widget build(BuildContext context) {
    final textureId = state.textureId;

    return Stack(
      fit: StackFit.expand,
      children: [
        if (textureId != null)
          ViewportGestureLayer(
            onOrbit: (dx, dy) => cubit.orbit(deltaX: dx, deltaY: dy),
            onPan: (dx, dy) => cubit.pan(deltaX: dx, deltaY: dy),
            onZoom: (delta) => cubit.zoom(scrollDelta: delta),
            child: ViewportTextureView(textureId: textureId),
          ),
        Positioned(
          top: AppSpacing.md,
          left: AppSpacing.md,
          right: AppSpacing.md,
          child: Align(
            alignment: Alignment.topLeft,
            child: ViewportMetricsBar(
              textureId: textureId,
              metrics: state.metrics,
              sceneStats: state.sceneStats,
              onResetCamera: cubit.resetCamera,
            ),
          ),
        ),
        Positioned(
          bottom: AppSpacing.md,
          left: AppSpacing.md,
          right: AppSpacing.md,
          child: Wrap(
            spacing: AppSpacing.sm,
            runSpacing: AppSpacing.sm,
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              const ViewportControlsHint(),
              ViewportCameraToolbar(
                activePreset: state.activePreset,
                cameraMode: state.cameraMode,
                showLocators: state.showLocators,
                onSelectPreset: cubit.setCameraPreset,
                onToggleCameraMode: cubit.toggleCameraMode,
                onToggleLocators: cubit.toggleLocators,
              ),
            ],
          ),
        ),
      ],
    );
  }
}
