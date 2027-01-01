/// Centralized UI strings and formatters ready for future localization.
abstract final class AppStrings {
  // Application shell & navigation
  static const String appTitle = 'Ets2 Save Edit Tool';
  static const String appShortLabel = 'ETS2';
  static const String runtimeBadge = 'wgpu DX12';
  static const String dx12Tag = 'DX12';
  static const String viewportBadge = 'wgpu DX12 · Zero-Copy Texture';

  static const String navSetup = 'Setup & Indexer';
  static const String navProfiles = 'Profiles & Saves';
  static const String navGarage = 'Garage Fleet';
  static const String navEditor = '3D Editor';
  static const String navSettings = 'Refresh & Diagnostics';

  static const String screenSetupTitle = 'Setup & Local Game Indexer';
  static const String screenProfilesTitle = 'Profiles, Saves & Backup Manager';
  static const String screenGarageTitle = 'Garage Fleet';
  static const String screenEditorTitle = '3D Vehicle Editor';

  // Common actions
  static const String actionRetry = 'Retry';
  static const String actionCancel = 'Cancel';
  static const String actionClose = 'Close';
  static const String actionApply = 'Apply';
  static const String actionConfirm = 'Confirm';
  static const String actionRefresh = 'Refresh';
  static const String actionCopy = 'Copy';
  static const String actionCopied = 'Copied to clipboard';
  static const String actionClear = 'Clear';

  // Screen 1 — Setup & Local Game Indexer
  static const String setupHeading = 'Local Game Setup';
  static const String setupSubtitle =
      'Point the indexer to your local Euro Truck Simulator 2 installation to '
      'unlock 3D vehicle meshes, paint masks, and SII part definitions.';
  static const String setupInstallTitle = 'ETS2 Installation Directory';
  static const String setupAutoDetect = 'Auto-Detect';
  static const String setupChangeFolder = 'Apply Folder';
  static const String setupFolderHint =
      r'C:\Program Files (x86)\Steam\steamapps\common\Euro Truck Simulator 2';
  static const String setupModsTitle = 'Optional Mods Folder (SCS / ZIP)';
  static const String setupModsHint =
      r'C:\Users\...\Documents\Euro Truck Simulator 2\mod';
  static const String setupModsApply = 'Apply';
  static const String setupCopyrightTitle =
      'Local-Only Asset Processing & Copyright';
  static const String setupCopyrightBody =
      'All 3D models, textures, and SII definitions are read strictly locally '
      'from your own Euro Truck Simulator 2 installation and cached on disk. '
      'No proprietary SCS Software assets are bundled, redistributed, or '
      'uploaded.';
  static const String setupCacheEyebrow = 'SQLITE CATALOG CACHE';
  static const String setupCacheTitle = 'Local Index Status';
  static const String setupCacheHit = 'Cache Valid';
  static const String setupCacheMissing = 'Index Required';
  static const String setupDetecting = 'Scanning...';
  static const String setupIndexing = 'Indexing...';
  static const String setupMetricArchives = 'SCS Archives';
  static const String setupMetricCatalog = 'Indexed Catalog';
  static const String setupBreakdownTrucks = 'Trucks & Chassis Parts';
  static const String setupBreakdownTrailers = 'Trailers & Wheel Parts';
  static const String setupBreakdownPaints = 'Paint Jobs & Company Skins';
  static const String setupVerificationLabel = 'INDEX VERIFICATION';
  static const String setupBuildIndex = 'Build Index';
  static const String setupRebuildIndex = 'Rebuild Index';
  static const String setupCancelIndex = 'Cancel';
  static const String setupContinueProfiles = 'Continue to Profiles & Saves';
  static const String setupNoInstall = 'No ETS2 installation detected yet.';

  // Screen 2 — Profiles, Saves & Backup Manager
  static const String profilesHeading = 'Profiles';
  static const String profilesDocsHint = 'Documents folder override (optional)';
  static const String profilesLocalBadge = 'Local';
  static const String profilesCloudBadge = 'Steam Cloud';
  static const String profilesEmpty = 'No ETS2 profiles found.';
  static const String profilesCloudTitle = 'Steam Cloud Warning';
  static const String profilesCloudBody =
      'Steam Cloud overwrites local game.sii edits on game launch. In ETS2 '
      'Profile Settings, uncheck Use Steam Cloud to convert a profile to Local '
      'before editing.';
  static const String profilesCloudAction = 'How to Disable Cloud Sync';
  static const String profilesCloudGuideTitle =
      'Convert a Steam Cloud Profile to Local';
  static const String profilesCloudGuideBody =
      '1. Launch Euro Truck Simulator 2.\n'
      '2. Open Manage Profiles and select the target profile.\n'
      '3. Click Edit Profile and uncheck "Use Steam Cloud".\n'
      '4. Save changes and return here, then press Refresh.\n'
      'Note: Your save files remain safe locally after disabling Cloud Sync.';
  static const String profilesSlotsSubtitle =
      'Select a save slot to inspect backups or launch the 3D editor.';
  static const String profilesNoSlots = 'No save slots found in this profile.';
  static const String profilesSelectProfileFirst =
      'Select a profile on the left to inspect its save slots.';
  static const String profilesOpenSave = 'Open Save';
  static const String backupsHeading = 'Backup History';
  static const String backupsCreate = 'Create Backup';
  static const String backupsRestore = 'Restore Backup';
  static const String backupsEmpty = 'No backups recorded for this slot yet.';
  static const String backupsSelectSlot =
      'Select a save slot to inspect backup snapshots.';
  static const String backupsRestoreTitle = 'Restore Save Backup?';
  static const String backupsRestoreWarning =
      'A pre-restore safety backup will be created automatically before '
      'overwriting the selected save slot.';
  static const String backupsRestoredToast = 'Backup restored safely';
  static const String backupsCreatedToast = 'Backup created';

  // Screen 3 — Garage Fleet
  static const String garageTabTrucks = 'Trucks';
  static const String garageTabTrailers = 'Trailers';
  static const String garageSearchHint =
      'Filter by model, brand, plate, or unit ID...';
  static const String garageHybridOnly = 'Hybrid Only';
  static const String garageActiveTruck = 'Active Truck';
  static const String garageActiveTrailer = 'Active Trailer';
  static const String garageHybridBadge = 'Hybrid';
  static const String garageEditIn3D = 'Edit in 3D';
  static const String garageOpenIn3D = 'Open in 3D Editor';
  static const String garageSelectedLabel = 'SELECTED VEHICLE';
  static const String garageNoSessionTitle = 'No Save Opened';
  static const String garageNoSessionBody =
      'Open a save slot from Profiles & Saves to browse your trucks and '
      'trailers.';
  static const String garageGoToProfiles = 'Go to Profiles & Saves';
  static const String garageNoMatches = 'No vehicles match the active filter.';
  static const String garageSpecType = 'Unit Type';
  static const String garageSpecBrand = 'Brand';
  static const String garageSpecModel = 'Model';
  static const String garageSpecPlate = 'License Plate';
  static const String garageSpecOdometer = 'Odometer';
  static const String garageSpecChassis = 'Chassis';
  static const String garageSpecCabin = 'Cabin';
  static const String garageSpecEngine = 'Engine';
  static const String garageSpecTransmission = 'Transmission';
  static const String garageSpecPaint = 'Paint Job';
  static const String garageStackedTitle = 'Stacked & Cross-Slot Parts';

  // Screen 4 — 3D Vehicle Editor Workspace
  static const String editorNoVehicle = 'Select a Vehicle';
  static const String editorUnsaved = 'Unsaved changes';
  static const String editorSaved = 'All changes saved';
  static const String editorUndo = 'Undo';
  static const String editorRedo = 'Redo';
  static const String editorSnippetButton = 'Import / Export SII Snippet';
  static const String editorBackupAndSave = 'Backup & Save';
  static const String editorSaveSuccess = 'Backup created and save committed';
  static const String editorTreeTitle = 'Mounted Slots & Part Tree';
  static const String editorNoParts = 'No vehicle loaded from save.';
  static const String editorTabParts = 'Parts';
  static const String editorTabPaint = 'Paint & Skins';
  static const String editorTabPresets = 'Presets';
  static const String editorCatalogModeLabel = 'CATALOG MODE';
  static const String editorModeCompatible = 'Compatible';
  static const String editorModeFreeHybrid = 'Free Save-Edit (Hybrid)';
  static const String editorSearchPartsHint = 'Search parts or .sii paths...';
  static const String editorAllSlots = 'All Slots';
  static const String editorAllBrands = 'All Brands';
  static const String editorLoadMore = 'Load More';
  static const String editorNoCatalogItems =
      'No catalog items match your filters. Run Setup Indexer first if empty.';
  static const String editorCacheMissingTitle = 'Catalog Index Not Loaded';
  static const String editorCacheMissingBody =
      'Local catalog.sqlite cache is missing or outdated. Build the index now '
      'to browse all 27 truck brands, trailers, and addon hookups.';
  static const String editorBuildIndexNow = 'Build Index Now';
  static const String editorIndexingNow = 'Indexing local ETS2 files...';
  static const String editorNoPresets = 'No hybrid JSON presets loaded.';
  static const String editorPreviewPrefix = '3D Preview';
  static const String editorTryOnReplace = 'Replace';
  static const String editorTryOnMount = 'Mount';
  static const String editorTryOnAddLayer = '+ Add as Stack Layer';
  static const String editorTryOnCancel = 'Cancel Preview';
  static const String editorEditHookups = 'Edit Hookups';
  static const String editorHookupModeLabel = 'Hookup Editor';
  static const String editorHookupExit = 'Exit Hookups';
  static const String editorHookupRemove = 'Remove Hookup';
  static const String editorHookupPickHint =
      'Click a slot_N pin on the 3D layer to attach or remove hookups.';
  static const String editorHookupNoPins =
      'This part has no slot_0..N hookup locators.';
  static const String editorCompanySkinApplied = 'Company paint applied to 3D';
  static const String editorCompanySkinFallback =
      'Filtered catalog for company paint';
  static const String editorPresetExport = 'Export Combo';
  static const String editorPresetImport = 'Import & Apply';
  static const String editorPresetExportTitle = 'Export Combo as JSON Preset';
  static const String editorPresetImportTitle = 'Import & Apply JSON Preset';
  static const String editorPresetSaveJson = 'Save JSON File';
  static const String editorPresetNameHint = 'Preset name';
  static const String editorPresetDescHint = 'Short description (optional)';
  static const String editorPresetImportHint =
      'Paste a schema_version 1 PresetCollection JSON document to validate '
      'and apply onto the active vehicle.';
  static const String editorPresetSavedPrefix = 'Preset saved:';
  static const String editorPresetAppliedPrefix = 'Applied preset:';
  static const String editorTmpSafe = 'TMP Safe';
  static const String editorTmpWarningTitle = 'TruckersMP Advisory';
  static const String editorPaintBaseSection =
      'Base Color & Metallic Flip/Flake';
  static const String editorPaintMaskSection = '3-Channel Mask (R / G / B)';
  static const String editorPaintCompanySection = 'Company Paint Jobs';
  static const String editorPaintTintSection = 'Selected Accessory Tint';
  static const String editorPaintNoSelection =
      'Select an accessory in the Mounted Tree or click a 3D pin to tint it.';
  static const String editorPaintApply = 'Apply Paint';
  static const String editorPaintBase = 'Base';
  static const String editorPaintFlip = 'Flip';
  static const String editorPaintFlake = 'Flake';
  static const String editorPaintMaskR = 'Mask R';
  static const String editorPaintMaskG = 'Mask G';
  static const String editorPaintMaskB = 'Mask B';
  static const String editorPaintFullControls = 'Full Controls';
  static const String editorClearTint = 'Clear Tint';
  static const String editorApplyTint = 'Apply Tint';
  static const String editorApplyPreset = 'Apply Preset';
  static const String editorPresetTmpSafe = 'TMP Safe';
  static const String editorPresetHybrid = 'Hybrid';

  // Snippet Import / Export Dialog
  static const String snippetDialogTitle = 'Import / Export SII Snippet';
  static const String snippetTabImport = 'Import Snippet';
  static const String snippetTabExport = 'Export Snippet';
  static const String snippetImportHint =
      'Paste vehicle_addon_accessory { ... } blocks from Discord or preset '
      'guides. Duplicate slots (2x b_grill, r_grill, sunshld) are preserved '
      'with fresh _nameless IDs.';
  static const String snippetImportAction = 'Import & Preview in 3D';
  static const String snippetGenerateExport = 'Refresh Export';
  static const String snippetImportSuccess = 'Snippet imported into vehicle';

  // Viewport & Interactive 3D Slot Pins
  static const String statusInitializing = 'Initializing DX12 renderer...';
  static const String statusErrorTitle = '3D Viewport Error';
  static const String statusUnknownError = 'Unknown renderer error';
  static const String actionResetCamera = 'Reset';
  static const String presetFront = 'Front';
  static const String presetRear = 'Rear';
  static const String presetLeft = 'Left';
  static const String presetRight = 'Right';
  static const String presetTop = 'Top';
  static const String presetIsometric = 'Iso';
  static const String modeExterior = 'Exterior';
  static const String modeInterior = 'Interior';
  static const String toggleLocators = 'Locators';
  static const String toggleSlotPins = 'Slot Pins';
  static const String hintOrbit = 'Left Drag: Orbit';
  static const String hintPan = 'Right Drag: Pan';
  static const String hintZoom = 'Scroll: Zoom';

  // Formatters
  static String formatFps(double fps) => '${fps.toStringAsFixed(0)} FPS';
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

  static String formatTelemetryPill(double fps, int? gpuBytes) {
    final fpsPart = '${fps.toStringAsFixed(0)} FPS';
    if (gpuBytes == null) {
      return '$fpsPart · DX12';
    }
    final mb = gpuBytes / (1024 * 1024);
    return '$fpsPart · ${mb.toStringAsFixed(1)} MB VRAM · DX12';
  }

  static String formatBytes(int bytes) {
    if (bytes >= 1024 * 1024 * 1024) {
      return '${(bytes / (1024 * 1024 * 1024)).toStringAsFixed(2)} GB';
    }
    if (bytes >= 1024 * 1024) {
      return '${(bytes / (1024 * 1024)).toStringAsFixed(2)} MB';
    }
    if (bytes >= 1024) {
      return '${(bytes / 1024).toStringAsFixed(1)} KB';
    }
    return '$bytes B';
  }

  static String formatCount(int count) {
    final digits = count.toString();
    final buffer = StringBuffer();
    for (var i = 0; i < digits.length; i++) {
      final remaining = digits.length - i;
      buffer.write(digits[i]);
      if (remaining > 1 && remaining % 3 == 1) {
        buffer.write(',');
      }
    }
    return buffer.toString();
  }

  static String formatCurrency(int? value) {
    if (value == null) {
      return '—';
    }
    return '€${formatCount(value)}';
  }

  static String formatUnixTime(int? unixSecs) {
    if (unixSecs == null || unixSecs <= 0) {
      return 'Unknown time';
    }
    final dt = DateTime.fromMillisecondsSinceEpoch(unixSecs * 1000).toLocal();
    final y = dt.year.toString().padLeft(4, '0');
    final m = dt.month.toString().padLeft(2, '0');
    final d = dt.day.toString().padLeft(2, '0');
    final h = dt.hour.toString().padLeft(2, '0');
    final min = dt.minute.toString().padLeft(2, '0');
    return '$y-$m-$d $h:$min';
  }

  static String formatSaveSlotCount(int count) =>
      count == 1 ? '1 save' : '$count saves';

  static String formatSlotCount(int count) =>
      count == 1 ? '1 slot' : '$count slots';

  static String formatFoundCount(int count) => '$count found';

  static String formatAccessoryCount(int count) =>
      count == 1 ? '1 accessory' : '$count accessories';

  static String formatPartsCount(int count) =>
      count == 1 ? '1 part' : '$count parts';

  static String formatStackedTotal(int count) => '$count total';

  static String formatSlotFilter(String slot) => 'slot: $slot';

  static String formatTabCount(String label, int count) => '$label ($count)';

  static String formatPinTooltip({
    required String slotCategory,
    required String locatorName,
    required int mountedCount,
  }) {
    if (mountedCount > 1) {
      return '$slotCategory (${mountedCount}x stacked) · $locatorName';
    }
    if (mountedCount == 1) {
      return '$slotCategory (mounted) · $locatorName';
    }
    return '$slotCategory (empty) · $locatorName';
  }

  static String formatHexRgb(double r, double g, double b) {
    final ri = (r.clamp(0.0, 1.0) * 255).round().toRadixString(16).padLeft(2, '0');
    final gi = (g.clamp(0.0, 1.0) * 255).round().toRadixString(16).padLeft(2, '0');
    final bi = (b.clamp(0.0, 1.0) * 255).round().toRadixString(16).padLeft(2, '0');
    return '#${(ri + gi + bi).toUpperCase()}';
  }

  static String formatBrandBadge(String rawBrand) {
    final clean = rawBrand.trim();
    if (clean.isEmpty) {
      return 'Shared';
    }
    return clean
        .replaceAll('.', ' ')
        .replaceAll('_', ' ')
        .split(RegExp(r'\s+'))
        .where((w) => w.isNotEmpty)
        .map((w) {
          final lower = w.toLowerCase();
          if (lower == 'daf' ||
              lower == 'man' ||
              lower == 'xf' ||
              lower == 'xg' ||
              lower == 'tgx' ||
              lower == 'tga' ||
              lower == 'tgs' ||
              lower == 'fh' ||
              lower == 'fh16' ||
              lower == 'mp4' ||
              lower == 's' ||
              lower == 'r' ||
              lower == 't') {
            return w.toUpperCase();
          }
          return '${w[0].toUpperCase()}${w.substring(1)}';
        })
        .join(' ');
  }

  /// Cleans raw ETS2 localization tokens such as `@@bumper_low_led@@` or
  /// `@@steering_w_black_leather@@` into readable display names.
  static String formatCatalogName(
    String rawName, {
    String? fallbackUnitName,
  }) {
    final trimmed = rawName.trim();
    final source = trimmed.isNotEmpty ? trimmed : (fallbackUnitName ?? '').trim();
    if (source.isEmpty) {
      return 'Unnamed Part';
    }

    var text = source;
    if (text.startsWith('@@') && text.endsWith('@@') && text.length > 4) {
      text = text.substring(2, text.length - 2);
    } else if (text.contains('@@')) {
      text = text.replaceAll('@@', '');
    }

    // Strip common technical prefixes/suffixes before humanizing.
    const prefixes = ['pj_', 'pt_', 'tr_', 'acc_'];
    for (final prefix in prefixes) {
      if (text.startsWith(prefix) && text.length > prefix.length) {
        text = text.substring(prefix.length);
      }
    }
    if (text.endsWith('.addon_hookup')) {
      text = text.substring(0, text.length - '.addon_hookup'.length);
    }

    const tokenMap = <String, String>{
      'led': 'LED',
      'gps': 'GPS',
      'usb': 'USB',
      'rgb': 'RGB',
      'hd': 'HD',
      'v8': 'V8',
      'xl': 'XL',
      'xxl': 'XXL',
      'dlc': 'DLC',
      'eu': 'EU',
      'uk': 'UK',
      'lhd': 'LHD',
      'rhd': 'RHD',
      'fh': 'FH',
      'fh16': 'FH16',
      'xf': 'XF',
      'xg': 'XG',
      'tgx': 'TGX',
      'tga': 'TGA',
      'tgs': 'TGS',
      'man': 'MAN',
      'daf': 'DAF',
      'mp4': 'MP4',
      'h4': 'H4',
      'h7': 'H7',
      'blk': 'Black',
      'chr': 'Chrome',
      'pnt': 'Painted',
      'plstc': 'Plastic',
      'st': 'Standard',
      'std': 'Standard',
      'ext': 'Exterior',
      'int': 'Interior',
      'drv': 'Driver',
      'codrv': 'Co-Driver',
      'swheel': 'Steering Wheel',
      'sunshld': 'Sunshield',
      'dashbrd': 'Dashboard',
      'b_grill': 'Lower Grill',
      'r_grill': 'Roof Grill',
      'f_grill': 'Front Grill',
    };

    // Expand compound ETS2 prefixes cleanly.
    text = text
        .replaceAll('steering_w_', 'steering_wheel_')
        .replaceAll('set_dashbrd', 'dashboard_set')
        .replaceAll('set_lglass', 'left_window_set')
        .replaceAll('set_glass', 'windshield_set')
        .replaceAll('drv_plate', 'driver_plate')
        .replaceAll('codrv_plate', 'co_driver_plate')
        .replaceAll('curtain_f', 'front_curtain')
        .replaceAll('.', ' ')
        .replaceAll('_', ' ');

    final words = text
        .split(RegExp(r'\s+'))
        .where((w) => w.isNotEmpty)
        .map((w) {
          final lower = w.toLowerCase();
          final mapped = tokenMap[lower];
          if (mapped != null) {
            return mapped;
          }
          if (lower.length == 1) {
            return w.toUpperCase();
          }
          return '${w[0].toUpperCase()}${w.substring(1)}';
        })
        .toList(growable: false);

    return words.isEmpty ? source : words.join(' ');
  }

  static String formatHookupPinTooltip({
    required String slotName,
    required String? attachedHookup,
  }) {
    if (attachedHookup == null || attachedHookup.isEmpty) {
      return '$slotName (empty hookup)';
    }
    final shortName = attachedHookup.replaceAll('.addon_hookup', '');
    return '$slotName -> $shortName';
  }
}
