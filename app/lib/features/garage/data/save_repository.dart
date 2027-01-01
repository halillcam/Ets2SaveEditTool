import 'garage_models.dart';

/// Abstract gateway for opening, editing, validating, and atomically saving `game.sii`.
abstract class SaveRepository {
  /// Opens and decodes `game.sii` into an in-memory backend editing session.
  Future<SaveSession> openSave({required String gameSiiPath});

  /// Releases an open backend session to free RAM.
  Future<void> closeSaveSession({required String sessionId});

  /// Adds an accessory block (supports stacked duplicate slots).
  Future<SaveMutation> addAccessory({
    required String sessionId,
    required String vehicleId,
    required String unitType,
    required String dataPath,
    RgbColor? paintColor,
    String? paintColorRaw,
    int? refund,
    List<SlotHookupPair> hookups = const [],
  });

  /// Updates fields on an existing accessory block.
  Future<SaveMutation> updateAccessory({
    required String sessionId,
    required String vehicleId,
    required String accessoryId,
    String? dataPath,
    RgbColor? paintColor,
    bool clearPaintColor = false,
    int? refund,
    bool clearRefund = false,
    List<SlotHookupPair>? hookups,
  });

  /// Removes an accessory reference and cleans up unreferenced unit blocks.
  Future<SaveMutation> removeAccessory({
    required String sessionId,
    required String vehicleId,
    required String accessoryId,
  });

  /// Updates paint job path and/or color channels.
  Future<SaveMutation> updatePaintJob({
    required String sessionId,
    required String vehicleId,
    String? dataPath,
    RgbColor? baseColor,
    RgbColor? flipColor,
    RgbColor? flakeColor,
    RgbColor? maskRColor,
    RgbColor? maskGColor,
    RgbColor? maskBColor,
  });

  /// Parses and imports pasted community SII accessory snippet blocks.
  Future<SnippetImportResult> importSnippet({
    required String sessionId,
    required String vehicleId,
    required String snippetText,
  });

  /// Exports selected (or all addon) accessories as clean standalone SII snippet text.
  Future<String> exportSnippet({
    required String sessionId,
    required String vehicleId,
    List<String> accessoryIds = const [],
  });

  /// Undoes the last edit inside the backend session.
  Future<SaveMutation> undoEdit({required String sessionId});

  /// Redoes the last undone edit inside the backend session.
  Future<SaveMutation> redoEdit({required String sessionId});

  /// Verifies save reference integrity.
  Future<IntegrityReport> verifyIntegrity({required String sessionId});

  /// Creates a timestamped full slot backup, then atomically writes and re-validates `game.sii`.
  Future<SaveCommitResult> backupAndSave({
    required String sessionId,
    String? backupRoot,
    required String profileId,
    required String saveId,
    String reason = 'editor_save',
  });
}
