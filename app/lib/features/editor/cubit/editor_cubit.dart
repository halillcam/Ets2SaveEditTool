import 'package:flutter_bloc/flutter_bloc.dart';

import '../../garage/data/garage_models.dart';
import '../../garage/data/save_repository.dart';
import '../data/editor_models.dart';
import 'editor_state.dart';

/// Manages accessory editing, paint jobs, hookups, stacked slots, snippet
/// import/export, Compatible vs Free Save-Edit mode, Undo/Redo, and backup+save.
class EditorCubit extends Cubit<EditorState> {
  EditorCubit({required this._repository}) : super(const EditorState());

  final SaveRepository _repository;

  /// Binds the editor to an open save session and target truck or trailer.
  void attachVehicle({
    required String sessionId,
    required VehicleSummary vehicle,
  }) {
    emit(
      state.copyWith(
        status: EditorStatus.ready,
        sessionId: sessionId,
        vehicle: vehicle,
        dirty: false,
        canUndo: false,
        canRedo: false,
        undoCount: 0,
        redoCount: 0,
        clearLastActionLabel: true,
        clearLastExportedSnippet: true,
        lastImportStackedSlots: const [],
        clearPendingPreview: true,
        clearHookupEdit: true,
        clearLastCommit: true,
        clearError: true,
      ),
    );
  }

  /// Stores a pending 3D try-on preview before the user commits Replace / Stack Layer.
  void setPendingPreview(TryOnPreview preview) {
    emit(state.copyWith(pendingPreview: preview, clearError: true));
  }

  /// Clears any pending try-on preview without mutating the save AST.
  void clearPendingPreview() {
    if (state.pendingPreview != null) {
      emit(state.copyWith(clearPendingPreview: true));
    }
  }

  /// Enters per-layer sub-slot (`slot_0..N`) hookup editing mode for one accessory `unitId`.
  void enterHookupEditMode(String unitId) {
    emit(
      state.copyWith(
        editingHookupUnitId: unitId,
        editingHookupSlotName: null,
        clearPendingPreview: true,
        clearError: true,
      ),
    );
  }

  /// Selects a specific `slot_N` pin inside the active hookup editing layer.
  void selectHookupSlot(String? slotName) {
    emit(state.copyWith(editingHookupSlotName: slotName));
  }

  /// Exits per-layer hookup editing mode back to main vehicle slot pins.
  void exitHookupEditMode() {
    if (state.editingHookupUnitId != null || state.editingHookupSlotName != null) {
      emit(state.copyWith(clearHookupEdit: true));
    }
  }

  /// Switches between Compatible Mode and Free Save-Edit Mode.
  void setMode(EditorMode mode) {
    emit(state.copyWith(mode: mode, clearError: true));
  }

  /// Adds an accessory block (stacked duplicates are permitted in Free Save-Edit Mode).
  Future<void> addAccessory({
    required String unitType,
    required String dataPath,
    RgbColor? paintColor,
    String? paintColorRaw,
    int? refund,
    List<SlotHookupPair> hookups = const [],
  }) async {
    final sessionId = state.sessionId;
    final vehicle = state.vehicle;
    if (sessionId == null || vehicle == null) {
      _emitNoVehicleError();
      return;
    }

    emit(
      state.copyWith(
        status: EditorStatus.mutating,
        clearError: true,
        clearLastCommit: true,
      ),
    );
    try {
      final mutation = await _repository.addAccessory(
        sessionId: sessionId,
        vehicleId: vehicle.unitId,
        unitType: unitType,
        dataPath: dataPath,
        paintColor: paintColor,
        paintColorRaw: paintColorRaw,
        refund: refund,
        hookups: hookups,
      );
      _applyMutation(mutation);
    } catch (error) {
      _emitError(error);
    }
  }

  /// Updates an existing accessory's `data_path`, optional paint color, refund, or hookups.
  Future<void> updateAccessory({
    required String accessoryId,
    String? dataPath,
    RgbColor? paintColor,
    bool clearPaintColor = false,
    int? refund,
    bool clearRefund = false,
    List<SlotHookupPair>? hookups,
  }) async {
    final sessionId = state.sessionId;
    final vehicle = state.vehicle;
    if (sessionId == null || vehicle == null) {
      _emitNoVehicleError();
      return;
    }

    emit(
      state.copyWith(
        status: EditorStatus.mutating,
        clearError: true,
        clearLastCommit: true,
      ),
    );
    try {
      final mutation = await _repository.updateAccessory(
        sessionId: sessionId,
        vehicleId: vehicle.unitId,
        accessoryId: accessoryId,
        dataPath: dataPath,
        paintColor: paintColor,
        clearPaintColor: clearPaintColor,
        refund: refund,
        clearRefund: clearRefund,
        hookups: hookups,
      );
      _applyMutation(mutation);
    } catch (error) {
      _emitError(error);
    }
  }

  /// Removes an accessory from the currently selected vehicle or trailer.
  Future<void> removeAccessory(String accessoryId) async {
    final sessionId = state.sessionId;
    final vehicle = state.vehicle;
    if (sessionId == null || vehicle == null) {
      _emitNoVehicleError();
      return;
    }

    emit(
      state.copyWith(
        status: EditorStatus.mutating,
        clearError: true,
        clearLastCommit: true,
      ),
    );
    try {
      final mutation = await _repository.removeAccessory(
        sessionId: sessionId,
        vehicleId: vehicle.unitId,
        accessoryId: accessoryId,
      );
      _applyMutation(mutation);
    } catch (error) {
      _emitError(error);
    }
  }

  /// Updates the active vehicle's paint job path and/or color channels.
  Future<void> updatePaintJob({
    String? dataPath,
    RgbColor? baseColor,
    RgbColor? flipColor,
    RgbColor? flakeColor,
    RgbColor? maskRColor,
    RgbColor? maskGColor,
    RgbColor? maskBColor,
  }) async {
    final sessionId = state.sessionId;
    final vehicle = state.vehicle;
    if (sessionId == null || vehicle == null) {
      _emitNoVehicleError();
      return;
    }

    emit(
      state.copyWith(
        status: EditorStatus.mutating,
        clearError: true,
        clearLastCommit: true,
      ),
    );
    try {
      final mutation = await _repository.updatePaintJob(
        sessionId: sessionId,
        vehicleId: vehicle.unitId,
        dataPath: dataPath,
        baseColor: baseColor,
        flipColor: flipColor,
        flakeColor: flakeColor,
        maskRColor: maskRColor,
        maskGColor: maskGColor,
        maskBColor: maskBColor,
      );
      _applyMutation(mutation);
    } catch (error) {
      _emitError(error);
    }
  }

  /// Imports pasted SII snippet blocks onto the active vehicle (stacked/cross-brand safe).
  Future<void> importSnippet(String snippetText) async {
    final sessionId = state.sessionId;
    final vehicle = state.vehicle;
    if (sessionId == null || vehicle == null) {
      _emitNoVehicleError();
      return;
    }
    if (snippetText.trim().isEmpty) {
      emit(
        state.copyWith(
          status: EditorStatus.error,
          errorMessage: 'Snippet text must not be empty',
        ),
      );
      return;
    }

    emit(
      state.copyWith(
        status: EditorStatus.mutating,
        clearError: true,
        clearLastCommit: true,
      ),
    );
    try {
      final result = await _repository.importSnippet(
        sessionId: sessionId,
        vehicleId: vehicle.unitId,
        snippetText: snippetText,
      );
      if (!isClosed) {
        emit(
          state.copyWith(
            status: EditorStatus.ready,
            vehicle: result.mutation.vehicle,
            dirty: result.mutation.dirty,
            canUndo: result.mutation.canUndo,
            canRedo: result.mutation.canRedo,
            undoCount: result.mutation.undoCount,
            redoCount: result.mutation.redoCount,
            lastActionLabel: result.mutation.lastActionLabel,
            clearLastActionLabel: result.mutation.lastActionLabel == null,
            lastImportStackedSlots: result.stackedSlots,
          ),
        );
      }
    } catch (error) {
      _emitError(error);
    }
  }

  /// Exports selected (or all addon) accessories as standalone SII snippet text.
  Future<String?> exportSnippet({List<String> accessoryIds = const []}) async {
    final sessionId = state.sessionId;
    final vehicle = state.vehicle;
    if (sessionId == null || vehicle == null) {
      _emitNoVehicleError();
      return null;
    }

    try {
      final snippet = await _repository.exportSnippet(
        sessionId: sessionId,
        vehicleId: vehicle.unitId,
        accessoryIds: accessoryIds,
      );
      if (!isClosed) {
        emit(
          state.copyWith(
            status: EditorStatus.ready,
            lastExportedSnippet: snippet,
            clearError: true,
          ),
        );
      }
      return snippet;
    } catch (error) {
      _emitError(error);
      return null;
    }
  }

  /// Undoes the last vehicle mutation via the backend's compact delta snapshot stack.
  Future<void> undo() async {
    final sessionId = state.sessionId;
    if (sessionId == null || !state.canUndo) {
      return;
    }

    emit(state.copyWith(status: EditorStatus.mutating, clearError: true));
    try {
      final mutation = await _repository.undoEdit(sessionId: sessionId);
      _applyMutation(mutation);
    } catch (error) {
      _emitError(error);
    }
  }

  /// Redoes the last undone mutation via the backend's compact delta snapshot stack.
  Future<void> redo() async {
    final sessionId = state.sessionId;
    if (sessionId == null || !state.canRedo) {
      return;
    }

    emit(state.copyWith(status: EditorStatus.mutating, clearError: true));
    try {
      final mutation = await _repository.redoEdit(sessionId: sessionId);
      _applyMutation(mutation);
    } catch (error) {
      _emitError(error);
    }
  }

  /// Takes a full slot backup and atomically writes + re-validates `game.sii`.
  Future<void> saveChanges({
    String? backupRoot,
    required String profileId,
    required String saveId,
    String reason = 'editor_save',
  }) async {
    final sessionId = state.sessionId;
    if (sessionId == null) {
      _emitNoVehicleError();
      return;
    }

    emit(state.copyWith(status: EditorStatus.saving, clearError: true));
    try {
      final commit = await _repository.backupAndSave(
        sessionId: sessionId,
        backupRoot: backupRoot,
        profileId: profileId,
        saveId: saveId,
        reason: reason,
      );
      if (!isClosed) {
        emit(
          state.copyWith(
            status: EditorStatus.ready,
            dirty: false,
            lastCommit: commit,
          ),
        );
      }
    } catch (error) {
      _emitError(error);
    }
  }

  void _applyMutation(SaveMutation mutation) {
    if (!isClosed) {
      emit(
        state.copyWith(
          status: EditorStatus.ready,
          vehicle: mutation.vehicle,
          dirty: mutation.dirty,
          canUndo: mutation.canUndo,
          canRedo: mutation.canRedo,
          undoCount: mutation.undoCount,
          redoCount: mutation.redoCount,
          lastActionLabel: mutation.lastActionLabel,
          clearLastActionLabel: mutation.lastActionLabel == null,
        ),
      );
    }
  }

  void _emitNoVehicleError() {
    emit(
      state.copyWith(
        status: EditorStatus.error,
        errorMessage: 'Open a save and select a vehicle before editing',
      ),
    );
  }

  void _emitError(Object error) {
    if (!isClosed) {
      emit(
        state.copyWith(
          status: EditorStatus.error,
          errorMessage: error.toString(),
        ),
      );
    }
  }
}
