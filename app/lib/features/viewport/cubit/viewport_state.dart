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
    this.errorMessage,
  });

  final ViewportStatus status;
  final int? textureId;
  final int width;
  final int height;
  final ViewportMetrics? metrics;
  final String? errorMessage;

  ViewportState copyWith({
    ViewportStatus? status,
    int? textureId,
    int? width,
    int? height,
    ViewportMetrics? metrics,
    String? errorMessage,
    bool clearError = false,
  }) {
    return ViewportState(
      status: status ?? this.status,
      textureId: textureId ?? this.textureId,
      width: width ?? this.width,
      height: height ?? this.height,
      metrics: metrics ?? this.metrics,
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
        errorMessage,
      ];
}
