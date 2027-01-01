import 'package:equatable/equatable.dart';

import '../../garage/data/garage_models.dart';
import '../data/editor_models.dart';

/// Editing compatibility mode.
enum EditorMode {
  compatible,
  freeSaveEdit,
}

/// Lifecycle phase of vehicle/trailer accessory editing and save commits.
enum EditorStatus {
  idle,
  mutating,
  saving,
  ready,
  error,
}

/// Immutable state owned by [EditorCubit].
class EditorState extends Equatable {
  const EditorState({
    this.status = EditorStatus.idle,
    this.sessionId,
    this.vehicle,
    this.mode = EditorMode.compatible,
    this.dirty = false,
    this.canUndo = false,
    this.canRedo = false,
    this.undoCount = 0,
    this.redoCount = 0,
    this.lastActionLabel,
    this.lastExportedSnippet,
    this.lastImportStackedSlots = const [],
    this.pendingPreview,
    this.editingHookupUnitId,
    this.editingHookupSlotName,
    this.lastCommit,
    this.errorMessage,
  });

  final EditorStatus status;
  final String? sessionId;
  final VehicleSummary? vehicle;
  final EditorMode mode;
  final bool dirty;
  final bool canUndo;
  final bool canRedo;
  final int undoCount;
  final int redoCount;
  final String? lastActionLabel;
  final String? lastExportedSnippet;
  final List<String> lastImportStackedSlots;
  final TryOnPreview? pendingPreview;
  final String? editingHookupUnitId;
  final String? editingHookupSlotName;
  final SaveCommitResult? lastCommit;
  final String? errorMessage;

  bool get isFreeSaveEdit => mode == EditorMode.freeSaveEdit;
  bool get isEditingHookups => editingHookupUnitId != null;

  EditorState copyWith({
    EditorStatus? status,
    String? sessionId,
    bool clearSessionId = false,
    VehicleSummary? vehicle,
    bool clearVehicle = false,
    EditorMode? mode,
    bool? dirty,
    bool? canUndo,
    bool? canRedo,
    int? undoCount,
    int? redoCount,
    String? lastActionLabel,
    bool clearLastActionLabel = false,
    String? lastExportedSnippet,
    bool clearLastExportedSnippet = false,
    List<String>? lastImportStackedSlots,
    TryOnPreview? pendingPreview,
    bool clearPendingPreview = false,
    String? editingHookupUnitId,
    String? editingHookupSlotName,
    bool clearHookupEdit = false,
    SaveCommitResult? lastCommit,
    bool clearLastCommit = false,
    String? errorMessage,
    bool clearError = false,
  }) {
    return EditorState(
      status: status ?? this.status,
      sessionId: clearSessionId ? null : (sessionId ?? this.sessionId),
      vehicle: clearVehicle ? null : (vehicle ?? this.vehicle),
      mode: mode ?? this.mode,
      dirty: dirty ?? this.dirty,
      canUndo: canUndo ?? this.canUndo,
      canRedo: canRedo ?? this.canRedo,
      undoCount: undoCount ?? this.undoCount,
      redoCount: redoCount ?? this.redoCount,
      lastActionLabel: clearLastActionLabel
          ? null
          : (lastActionLabel ?? this.lastActionLabel),
      lastExportedSnippet: clearLastExportedSnippet
          ? null
          : (lastExportedSnippet ?? this.lastExportedSnippet),
      lastImportStackedSlots:
          lastImportStackedSlots ?? this.lastImportStackedSlots,
      pendingPreview: clearPendingPreview
          ? null
          : (pendingPreview ?? this.pendingPreview),
      editingHookupUnitId: clearHookupEdit
          ? null
          : (editingHookupUnitId ?? this.editingHookupUnitId),
      editingHookupSlotName: clearHookupEdit
          ? null
          : (editingHookupSlotName ?? this.editingHookupSlotName),
      lastCommit: clearLastCommit ? null : (lastCommit ?? this.lastCommit),
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }

  @override
  List<Object?> get props => [
        status,
        sessionId,
        vehicle,
        mode,
        dirty,
        canUndo,
        canRedo,
        undoCount,
        redoCount,
        lastActionLabel,
        lastExportedSnippet,
        lastImportStackedSlots,
        pendingPreview,
        editingHookupUnitId,
        editingHookupSlotName,
        lastCommit,
        errorMessage,
      ];
}
