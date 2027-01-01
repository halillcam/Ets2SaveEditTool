import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';

import '../../../../core/constants/app_strings.dart';
import '../../../catalog/cubit/catalog_cubit.dart';
import '../../../catalog/cubit/catalog_state.dart';
import '../../../catalog/data/catalog_models.dart';
import '../../../garage/cubit/garage_cubit.dart';
import '../../../garage/data/garage_models.dart';
import '../../../garage/presentation/widgets/vehicle_helpers.dart';
import '../../../profile/cubit/profile_cubit.dart';
import '../../../setup/cubit/setup_cubit.dart';
import '../../../setup/cubit/setup_state.dart';
import '../../../viewport/cubit/viewport_cubit.dart';
import '../../../viewport/data/viewport_repository.dart';
import '../../cubit/editor_cubit.dart';
import '../../cubit/editor_state.dart';
import '../../data/editor_models.dart';
import '../../data/truckersmp_advisor.dart';
import '../widgets/editor_right_panel.dart';
import '../widgets/editor_top_bar.dart';
import '../widgets/editor_viewport_pane.dart';
import '../widgets/mounted_slots_tree.dart';
import '../widgets/preset_dialogs.dart';
import '../widgets/snippet_dialog.dart';

/// Screen 4 — Main 3D Vehicle Editor Workspace tying Editor, Catalog, Setup, and Viewport together.
class EditorPage extends StatefulWidget {
  const EditorPage({super.key});

  @override
  State<EditorPage> createState() => _EditorPageState();
}

class _EditorPageState extends State<EditorPage> {
  static const String _previewUnitPrefix = '__tryon_preview__';
  static const Set<String> _wheelSlots = {
    'f_tire',
    'r_tire',
    'f_disc',
    'r_disc',
    'f_rim',
    'r_rim',
    'f_hub',
    'r_hub',
    'f_nuts',
    'r_nuts',
    'f_cover',
    'r_cover',
    't_wheel',
    'trailer_wheel',
  };

  static const Set<String> _interiorSlots = {
    'interior',
    'steering_w',
    'set_dashbrd',
    'set_lglass',
    'set_glass',
    'set_cuphold',
    'set_cabinet',
    'set_bed',
    'curtain_f',
    'drv_plate',
    'codrv_plate',
    'toyhang',
    'toyseat',
    'toybed',
    'toybig',
    'toystand',
    'toymirror',
    'toyac',
    'toytable',
    'flag_l',
    'flag_r',
    'flag_f_l',
    'flag_f_r',
    'l_pillow',
    'r_pillow',
    'f_int_panel',
    'f_int_trim',
    'dashbrd_col',
    'seats',
    'intlight_bck',
    'int_light',
  };

  static bool _isInteriorSlot(String slot) {
    final lower = slot.trim().toLowerCase();
    return _interiorSlots.contains(lower) || lower.startsWith('toy');
  }

  EditorInspectorTab _activeTab = EditorInspectorTab.parts;
  String? _selectedSlotCategory;
  String? _selectedAccessoryId;
  int _previewSeq = 0;
  final TextEditingController _searchController = TextEditingController();

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) {
        return;
      }
      _ensureCatalogLoaded();
    });
  }

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  Future<void> _ensureCatalogLoaded() async {
    final catalogCubit = context.read<CatalogCubit>();
    if (catalogCubit.state.status == CatalogStatus.initial ||
        catalogCubit.state.status == CatalogStatus.error) {
      await catalogCubit.initialize();
    }
    if (!mounted) {
      return;
    }
    final editorState = context.read<EditorCubit>().state;
    if (editorState.vehicle != null &&
        catalogCubit.state.status == CatalogStatus.ready) {
      await _applySmartCatalogQuery(
        mode: editorState.mode,
        slot: _selectedSlotCategory,
        vehicle: editorState.vehicle,
      );
    }
  }

  AccessorySummary? _findAccessoryById(
    VehicleSummary? vehicle,
    String? unitId,
  ) {
    if (vehicle == null || unitId == null) {
      return null;
    }
    for (final acc in vehicle.accessories) {
      if (acc.unitId == unitId) {
        return acc;
      }
    }
    return null;
  }

  String? _extractBrandToken(VehicleSummary? vehicle) {
    if (vehicle == null) {
      return null;
    }
    final rootKey = vehicle.isTrailer ? 'trailer_owned' : 'truck';
    for (final acc in vehicle.accessories) {
      if (acc.slotCategory == 'chassis' ||
          acc.slotCategory == 'cabin' ||
          acc.slotCategory == 'data') {
        final segs = acc.dataPath.replaceAll('\\', '/').split('/');
        var idx = segs.indexOf(rootKey);
        if (idx < 0 && vehicle.isTrailer) {
          idx = segs.indexOf('trailer');
        }
        if (idx >= 0 && idx + 1 < segs.length) {
          final candidate = segs[idx + 1];
          if (candidate.isNotEmpty && !candidate.endsWith('.sii')) {
            return candidate;
          }
        }
      }
    }
    if (vehicle.brand != null && vehicle.brand!.isNotEmpty) {
      return vehicle.brand;
    }
    return null;
  }

  CatalogQuery _buildCatalogQuery({
    required EditorMode mode,
    required String? slot,
    required VehicleSummary? vehicle,
    String? brandOverride,
    String? searchOverride,
  }) {
    final normalizedSlot = slot?.trim().toLowerCase();
    final isWheel = normalizedSlot != null && _wheelSlots.contains(normalizedSlot);
    final isHookup = normalizedSlot == 'addon_hookup';

    final String? vehicleKind;
    final String? category;
    final String? compatibleBrand;
    if (isHookup) {
      vehicleKind = null;
      category = 'addon_hookup';
      compatibleBrand = null;
    } else if (isWheel) {
      vehicleKind = 'wheel';
      category = null;
      compatibleBrand = null;
    } else if (vehicle?.isTrailer == true) {
      vehicleKind = 'trailer_any';
      category = null;
      compatibleBrand = mode == EditorMode.compatible
          ? _extractBrandToken(vehicle)
          : null;
    } else {
      vehicleKind = 'truck';
      category = null;
      compatibleBrand = mode == EditorMode.compatible
          ? _extractBrandToken(vehicle)
          : null;
    }

    final search = searchOverride?.trim();
    return CatalogQuery(
      vehicleKind: vehicleKind,
      category: category,
      slot: (normalizedSlot == null || normalizedSlot.isEmpty)
          ? null
          : normalizedSlot,
      brand: brandOverride,
      compatibleBrand: compatibleBrand,
      search: (search == null || search.isEmpty) ? null : search,
      limit: 50,
      offset: 0,
    );
  }

  Future<void> _applySmartCatalogQuery({
    required EditorMode mode,
    required String? slot,
    required VehicleSummary? vehicle,
    String? brandOverride,
  }) async {
    final catalogCubit = context.read<CatalogCubit>();
    if (catalogCubit.state.status == CatalogStatus.error) {
      await catalogCubit.initialize();
      if (!mounted || catalogCubit.state.status == CatalogStatus.error) {
        return;
      }
    }
    await catalogCubit.applyQuery(
      _buildCatalogQuery(
        mode: mode,
        slot: slot,
        vehicle: vehicle,
        brandOverride: brandOverride,
        searchOverride: _searchController.text,
      ),
    );
  }

  Future<void> _handleBuildIndexNow() async {
    final setupCubit = context.read<SetupCubit>();
    if (setupCubit.state.installation == null ||
        !setupCubit.state.installation!.isValid) {
      await setupCubit.detectInstallation();
    }
    if (!mounted) {
      return;
    }
    await setupCubit.startIndexing();
    if (!mounted) {
      return;
    }
    if (setupCubit.state.status == SetupStatus.completed) {
      await context.read<CatalogCubit>().initialize();
      if (!mounted) {
        return;
      }
      final editorState = context.read<EditorCubit>().state;
      await _applySmartCatalogQuery(
        mode: editorState.mode,
        slot: _selectedSlotCategory,
        vehicle: editorState.vehicle,
      );
    }
  }

  Future<void> _handleSlotPinTap(ViewportSlotPin pin) async {
    final editorCubit = context.read<EditorCubit>();
    final viewportCubit = context.read<ViewportCubit>();
    if (editorCubit.state.isEditingHookups) {
      await _handleExitHookupMode();
      if (!mounted) {
        return;
      }
    }
    final slot = pin.slotCategory;
    setState(() {
      _selectedSlotCategory = slot;
      _activeTab = EditorInspectorTab.parts;
      final vehicle = editorCubit.state.vehicle;
      if (vehicle != null) {
        final matching = vehicle.accessories
            .where((a) => a.slotCategory.toLowerCase() == slot.toLowerCase());
        _selectedAccessoryId = matching.isNotEmpty ? matching.first.unitId : null;
      }
    });
    viewportCubit.selectSlotCategory(slot);
    await _applySmartCatalogQuery(
      mode: editorCubit.state.mode,
      slot: slot,
      vehicle: editorCubit.state.vehicle,
    );
  }

  Future<void> _handleTreeSelectSlot(String slotCategory) async {
    final editorCubit = context.read<EditorCubit>();
    final viewportCubit = context.read<ViewportCubit>();
    if (editorCubit.state.isEditingHookups) {
      await _handleExitHookupMode();
      if (!mounted) {
        return;
      }
    }
    setState(() => _selectedSlotCategory = slotCategory);
    viewportCubit.selectSlotCategory(slotCategory);
    await _applySmartCatalogQuery(
      mode: editorCubit.state.mode,
      slot: slotCategory,
      vehicle: editorCubit.state.vehicle,
    );
  }

  void _handleTreeSelectAccessory(AccessorySummary acc) {
    setState(() {
      _selectedAccessoryId = acc.unitId;
      _selectedSlotCategory = acc.slotCategory;
    });
    context.read<ViewportCubit>().selectSlotCategory(acc.slotCategory);
  }

  Future<void> _handleEditHookups(AccessorySummary acc) async {
    await _cancelPendingPreviewIfAny();
    if (!mounted) {
      return;
    }
    final editorCubit = context.read<EditorCubit>();
    final viewportCubit = context.read<ViewportCubit>();
    setState(() {
      _selectedAccessoryId = acc.unitId;
      _selectedSlotCategory = acc.slotCategory;
      _activeTab = EditorInspectorTab.parts;
    });
    editorCubit.enterHookupEditMode(acc.unitId);
    await viewportCubit.enterHookupEditMode(acc.unitId);
    if (!mounted) {
      return;
    }
    if (viewportCubit.state.hookupPins.isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text(AppStrings.editorHookupNoPins)),
      );
    }
    await _applySmartCatalogQuery(
      mode: EditorMode.freeSaveEdit,
      slot: 'addon_hookup',
      vehicle: editorCubit.state.vehicle,
    );
  }

  Future<void> _handleHookupPinTap(ViewportHookupPin pin) async {
    context.read<EditorCubit>().selectHookupSlot(pin.slotName);
    context.read<ViewportCubit>().selectHookupSlot(pin.slotName);
    setState(() => _activeTab = EditorInspectorTab.parts);
    await _applySmartCatalogQuery(
      mode: EditorMode.freeSaveEdit,
      slot: 'addon_hookup',
      vehicle: context.read<EditorCubit>().state.vehicle,
    );
  }

  Future<void> _handleExitHookupMode() async {
    context.read<EditorCubit>().exitHookupEditMode();
    await context.read<ViewportCubit>().exitHookupEditMode();
    if (!mounted) {
      return;
    }
    final editorState = context.read<EditorCubit>().state;
    await _applySmartCatalogQuery(
      mode: editorState.mode,
      slot: _selectedSlotCategory,
      vehicle: editorState.vehicle,
    );
  }

  Future<void> _handleAttachHookup(CatalogItem item) async {
    final editorCubit = context.read<EditorCubit>();
    final viewportCubit = context.read<ViewportCubit>();
    final garageCubit = context.read<GarageCubit>();
    final unitId = editorCubit.state.editingHookupUnitId;
    final slotName = editorCubit.state.editingHookupSlotName;
    if (unitId == null || slotName == null || slotName.isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text(AppStrings.editorHookupPickHint)),
      );
      return;
    }
    final acc = _findAccessoryById(editorCubit.state.vehicle, unitId);
    if (acc == null) {
      return;
    }

    final hookupId = item.unitName.endsWith('.addon_hookup')
        ? item.unitName
        : '${item.unitName}.addon_hookup';
    final nextSlots = acc.slots
        .where((s) => s.slotName.toLowerCase() != slotName.toLowerCase())
        .toList();
    nextSlots.add(
      SlotHookupPair(
        index: nextSlots.length,
        slotName: slotName,
        slotHookup: hookupId,
      ),
    );
    final reindexed = [
      for (var i = 0; i < nextSlots.length; i++)
        SlotHookupPair(
          index: i,
          slotName: nextSlots[i].slotName,
          slotHookup: nextSlots[i].slotHookup,
        ),
    ];

    await editorCubit.updateAccessory(
      accessoryId: acc.unitId,
      hookups: reindexed,
    );
    await viewportCubit.replaceAccessory(
      oldUnitId: acc.unitId,
      newAccessory: _toViewportInput(
        acc.unitId,
        acc.slotCategory,
        acc.dataPath,
        isInterior: acc.isInterior,
        paintColor: acc.paintColor,
        slots: reindexed,
      ),
    );
    await viewportCubit.refreshHookupPins();
    final latest = editorCubit.state.vehicle;
    if (mounted && latest != null) {
      garageCubit.applyUpdatedVehicle(latest);
    }
  }

  Future<void> _handleRemoveHookup() async {
    final editorCubit = context.read<EditorCubit>();
    final viewportCubit = context.read<ViewportCubit>();
    final garageCubit = context.read<GarageCubit>();
    final unitId = editorCubit.state.editingHookupUnitId;
    final slotName = editorCubit.state.editingHookupSlotName;
    if (unitId == null || slotName == null) {
      return;
    }
    final acc = _findAccessoryById(editorCubit.state.vehicle, unitId);
    if (acc == null) {
      return;
    }

    final filtered = acc.slots
        .where((s) => s.slotName.toLowerCase() != slotName.toLowerCase())
        .toList();
    final reindexed = [
      for (var i = 0; i < filtered.length; i++)
        SlotHookupPair(
          index: i,
          slotName: filtered[i].slotName,
          slotHookup: filtered[i].slotHookup,
        ),
    ];

    await editorCubit.updateAccessory(
      accessoryId: acc.unitId,
      hookups: reindexed,
    );
    await viewportCubit.replaceAccessory(
      oldUnitId: acc.unitId,
      newAccessory: _toViewportInput(
        acc.unitId,
        acc.slotCategory,
        acc.dataPath,
        isInterior: acc.isInterior,
        paintColor: acc.paintColor,
        slots: reindexed,
      ),
    );
    await viewportCubit.refreshHookupPins();
    final latest = editorCubit.state.vehicle;
    if (mounted && latest != null) {
      garageCubit.applyUpdatedVehicle(latest);
    }
  }

  void _handleTreeTintAccessory(AccessorySummary acc) {
    setState(() {
      _selectedAccessoryId = acc.unitId;
      _selectedSlotCategory = acc.slotCategory;
      _activeTab = EditorInspectorTab.paint;
    });
    context.read<ViewportCubit>().selectSlotCategory(acc.slotCategory);
  }

  Future<void> _handleRemoveAccessory(AccessorySummary acc) async {
    final editorCubit = context.read<EditorCubit>();
    final viewportCubit = context.read<ViewportCubit>();
    if (editorCubit.state.editingHookupUnitId == acc.unitId) {
      editorCubit.exitHookupEditMode();
      await viewportCubit.exitHookupEditMode();
    }
    await editorCubit.removeAccessory(acc.unitId);
    await viewportCubit.removeAccessory(acc.unitId);
    final updated = editorCubit.state.vehicle;
    if (mounted && updated != null) {
      context.read<GarageCubit>().applyUpdatedVehicle(updated);
      if (_selectedAccessoryId == acc.unitId) {
        setState(() => _selectedAccessoryId = null);
      }
    }
  }

  Future<void> _handlePickCatalogPart(CatalogItem item) async {
    final editorCubit = context.read<EditorCubit>();
    if (editorCubit.state.isEditingHookups) {
      await _handleAttachHookup(item);
      return;
    }

    final vehicle = editorCubit.state.vehicle;
    if (vehicle == null) {
      return;
    }
    final viewportCubit = context.read<ViewportCubit>();
    final catalogCubit = context.read<CatalogCubit>();

    final slotCategory = item.slot.isNotEmpty
        ? item.slot
        : (_selectedSlotCategory ?? 'b_grill');

    await _cancelPendingPreviewIfAny();
    final matches = vehicle.accessories
        .where((a) => a.slotCategory.toLowerCase() == slotCategory.toLowerCase())
        .toList(growable: false);
    final replaceTarget = matches.any((m) => m.unitId == _selectedAccessoryId)
        ? _selectedAccessoryId
        : (matches.isNotEmpty ? matches.first.unitId : null);

    final previewUnitId = '$_previewUnitPrefix${++_previewSeq}';
    final isInteriorPart = (matches.isNotEmpty && matches.first.isInterior) ||
        _isInteriorSlot(slotCategory);
    await catalogCubit.selectItem(item.dataPath);
    await viewportCubit.mountAccessory(
      ViewportAccessoryInput(
        unitId: previewUnitId,
        slotCategory: slotCategory,
        dataPath: item.dataPath,
        isInterior: isInteriorPart,
      ),
    );
    editorCubit.setPendingPreview(
      TryOnPreview(
        item: item,
        slotCategory: slotCategory,
        tempPreviewUnitId: previewUnitId,
        replaceTargetUnitId: replaceTarget,
        hasExistingInSlot: matches.isNotEmpty,
      ),
    );
  }

  Future<void> _cancelPendingPreviewIfAny() async {
    final editorCubit = context.read<EditorCubit>();
    final pending = editorCubit.state.pendingPreview;
    if (pending == null) {
      return;
    }
    await context.read<ViewportCubit>().removeAccessory(
          pending.tempPreviewUnitId,
        );
    editorCubit.clearPendingPreview();
  }

  Future<void> _commitPreviewReplace() async {
    final editorCubit = context.read<EditorCubit>();
    final pending = editorCubit.state.pendingPreview;
    if (pending == null) {
      return;
    }
    final viewportCubit = context.read<ViewportCubit>();
    final garageCubit = context.read<GarageCubit>();

    await viewportCubit.removeAccessory(pending.tempPreviewUnitId);
    final item = pending.item;
    final unitType = item.unitType.isNotEmpty
        ? item.unitType
        : 'vehicle_addon_accessory';
    final targetId = pending.replaceTargetUnitId;

    if (targetId != null) {
      final existing = _findAccessoryById(editorCubit.state.vehicle, targetId);
      await editorCubit.updateAccessory(
        accessoryId: targetId,
        dataPath: item.dataPath,
      );
      await viewportCubit.replaceAccessory(
        oldUnitId: targetId,
        newAccessory: ViewportAccessoryInput(
          unitId: targetId,
          slotCategory: pending.slotCategory,
          dataPath: item.dataPath,
          isInterior: (existing?.isInterior ?? false) ||
              _isInteriorSlot(pending.slotCategory),
        ),
      );
    } else {
      await _addAndMountLayer(
        editorCubit: editorCubit,
        viewportCubit: viewportCubit,
        unitType: unitType,
        slotCategory: pending.slotCategory,
        dataPath: item.dataPath,
      );
    }

    editorCubit.clearPendingPreview();
    final latest = editorCubit.state.vehicle;
    if (mounted && latest != null) {
      garageCubit.applyUpdatedVehicle(latest);
    }
  }

  Future<void> _commitPreviewAddStackLayer() async {
    final editorCubit = context.read<EditorCubit>();
    final pending = editorCubit.state.pendingPreview;
    if (pending == null) {
      return;
    }
    final viewportCubit = context.read<ViewportCubit>();
    final garageCubit = context.read<GarageCubit>();

    await viewportCubit.removeAccessory(pending.tempPreviewUnitId);
    final item = pending.item;
    final unitType = item.unitType.isNotEmpty
        ? item.unitType
        : 'vehicle_addon_accessory';
    await _addAndMountLayer(
      editorCubit: editorCubit,
      viewportCubit: viewportCubit,
      unitType: unitType,
      slotCategory: pending.slotCategory,
      dataPath: item.dataPath,
    );

    editorCubit.clearPendingPreview();
    final latest = editorCubit.state.vehicle;
    if (mounted && latest != null) {
      garageCubit.applyUpdatedVehicle(latest);
    }
  }

  Future<void> _addAndMountLayer({
    required EditorCubit editorCubit,
    required ViewportCubit viewportCubit,
    required String unitType,
    required String slotCategory,
    required String dataPath,
  }) async {
    final vehicle = editorCubit.state.vehicle;
    if (vehicle == null) {
      return;
    }
    final beforeIds = vehicle.accessories.map((a) => a.unitId).toSet();
    await editorCubit.addAccessory(
      unitType: unitType,
      dataPath: dataPath,
    );
    final updated = editorCubit.state.vehicle;
    if (updated != null && updated.accessories.isNotEmpty) {
      final created = updated.accessories.firstWhere(
        (a) => !beforeIds.contains(a.unitId),
        orElse: () => updated.accessories.last,
      );
      await viewportCubit.mountAccessory(
        _toViewportInput(
          created.unitId,
          slotCategory.isNotEmpty ? slotCategory : created.slotCategory,
          created.dataPath,
          isInterior: created.isInterior || _isInteriorSlot(slotCategory),
          paintColor: created.paintColor,
          slots: created.slots,
        ),
      );
    }
  }

  Future<void> _handleModeChange(EditorMode mode) async {
    final editorCubit = context.read<EditorCubit>();
    editorCubit.setMode(mode);
    if (!editorCubit.state.isEditingHookups) {
      await _applySmartCatalogQuery(
        mode: mode,
        slot: _selectedSlotCategory,
        vehicle: editorCubit.state.vehicle,
      );
    }
  }

  Future<void> _handleApplyPaint({
    required RgbColor baseColor,
    required RgbColor flipColor,
    required RgbColor flakeColor,
    required RgbColor maskRColor,
    required RgbColor maskGColor,
    required RgbColor maskBColor,
  }) async {
    final editorCubit = context.read<EditorCubit>();
    final viewportCubit = context.read<ViewportCubit>();
    await editorCubit.updatePaintJob(
      baseColor: baseColor,
      flipColor: flipColor,
      flakeColor: flakeColor,
      maskRColor: maskRColor,
      maskGColor: maskGColor,
      maskBColor: maskBColor,
    );
    await viewportCubit.updatePaint(
      ViewportPaintUpdate(
        baseColor: [baseColor.r, baseColor.g, baseColor.b],
        flipColor: [flipColor.r, flipColor.g, flipColor.b],
        flakeColor: [flakeColor.r, flakeColor.g, flakeColor.b],
        maskRColor: [maskRColor.r, maskRColor.g, maskRColor.b],
        maskGColor: [maskGColor.r, maskGColor.g, maskGColor.b],
        maskBColor: [maskBColor.r, maskBColor.g, maskBColor.b],
      ),
    );
  }

  Future<void> _handleApplyCompanySkin(CompanyInfo company) async {
    final catalog = context.read<CatalogCubit>();
    final editorCubit = context.read<EditorCubit>();
    final viewportCubit = context.read<ViewportCubit>();
    final vehicle = editorCubit.state.vehicle;

    final match = await catalog.findCompanyPaintItem(
      companyId: company.companyId,
      vehicleKind: vehicle?.isTrailer == true ? 'trailer_any' : 'truck',
      brandHint: _extractBrandToken(vehicle),
    );
    if (match != null && vehicle != null) {
      await editorCubit.updatePaintJob(dataPath: match.dataPath);
      await viewportCubit.updatePaint(
        ViewportPaintUpdate(paintDataPath: match.dataPath),
      );
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(
              '${AppStrings.editorCompanySkinApplied}: ${company.name.isNotEmpty ? company.name : company.companyId}',
            ),
          ),
        );
      }
      return;
    }

    await catalog.applyQuery(
      CatalogQuery(
        companyId: company.companyId,
        companyPaintOnly: true,
      ),
    );
    if (mounted) {
      setState(() => _activeTab = EditorInspectorTab.parts);
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text(AppStrings.editorCompanySkinFallback)),
      );
    }
  }

  Future<void> _handleApplyAccessoryTint(RgbColor color) async {
    final accId = _selectedAccessoryId;
    if (accId == null) {
      return;
    }
    final editorCubit = context.read<EditorCubit>();
    final viewportCubit = context.read<ViewportCubit>();
    await editorCubit.updateAccessory(
      accessoryId: accId,
      paintColor: color,
    );
    await viewportCubit.updateAccessoryTint(
      unitId: accId,
      paintColor: [color.r, color.g, color.b],
    );
  }

  Future<void> _handleClearAccessoryTint() async {
    final accId = _selectedAccessoryId;
    if (accId == null) {
      return;
    }
    final editorCubit = context.read<EditorCubit>();
    final viewportCubit = context.read<ViewportCubit>();
    await editorCubit.updateAccessory(
      accessoryId: accId,
      clearPaintColor: true,
    );
    await viewportCubit.updateAccessoryTint(
      unitId: accId,
      paintColor: null,
    );
  }

  Future<void> _handleApplyPreset(HybridPreset preset) async {
    final editorCubit = context.read<EditorCubit>();
    final viewportCubit = context.read<ViewportCubit>();
    final garageCubit = context.read<GarageCubit>();

    for (final part in preset.parts) {
      await _addAndMountLayer(
        editorCubit: editorCubit,
        viewportCubit: viewportCubit,
        unitType: 'vehicle_addon_accessory',
        slotCategory: part.slot,
        dataPath: part.dataPath,
      );
    }
    if (preset.paintDataPath != null && preset.paintDataPath!.isNotEmpty) {
      await editorCubit.updatePaintJob(dataPath: preset.paintDataPath);
      await viewportCubit.updatePaint(
        ViewportPaintUpdate(paintDataPath: preset.paintDataPath),
      );
    }

    final latest = editorCubit.state.vehicle;
    if (mounted && latest != null) {
      garageCubit.applyUpdatedVehicle(latest);
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text('${AppStrings.editorPresetAppliedPrefix} ${preset.name}'),
        ),
      );
    }
  }

  Future<void> _handleExportCombo() async {
    final vehicle = context.read<EditorCubit>().state.vehicle;
    if (vehicle == null) {
      return;
    }
    final catalogCubit = context.read<CatalogCubit>();
    final savedPath = await showDialog<String>(
      context: context,
      builder: (_) => ExportPresetDialog(
        vehicle: vehicle,
        onSavePresetFile: ({required fileName, required jsonText}) =>
            catalogCubit.savePresetJson(
              fileName: fileName,
              jsonText: jsonText,
            ),
      ),
    );
    if (savedPath != null && mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text('${AppStrings.editorPresetSavedPrefix} $savedPath')),
      );
    }
  }

  Future<void> _handleImportCombo() async {
    final catalogCubit = context.read<CatalogCubit>();
    await showDialog<bool>(
      context: context,
      builder: (_) => ImportPresetDialog(
        onImportAndApply: (jsonText) async {
          final presets = await catalogCubit.parsePresetJson(jsonText);
          for (final preset in presets) {
            await _handleApplyPreset(preset);
          }
        },
      ),
    );
  }

  Future<void> _handleOpenSnippetDialog() async {
    final editorCubit = context.read<EditorCubit>();
    final viewportCubit = context.read<ViewportCubit>();
    final garageCubit = context.read<GarageCubit>();
    final gameSiiPath = garageCubit.state.session?.gameSiiPath;

    final imported = await showDialog<bool>(
      context: context,
      builder: (_) => SnippetDialog(
        onImportSnippet: (snippet) async {
          await editorCubit.importSnippet(snippet);
          final updated = editorCubit.state.vehicle;
          if (updated != null) {
            garageCubit.applyUpdatedVehicle(updated);
            if (gameSiiPath != null) {
              await viewportCubit.loadVehicleFromSave(
                gameSiiPath: gameSiiPath,
                vehicleUnitId: updated.unitId,
              );
            }
          }
        },
        onExportSnippet: () => editorCubit.exportSnippet(),
      ),
    );

    if (imported == true && mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text(AppStrings.snippetImportSuccess)),
      );
    }
  }

  Future<void> _handleSelectVehicle(VehicleSummary vehicle) async {
    final garageState = context.read<GarageCubit>().state;
    final session = garageState.session;
    if (session == null) {
      return;
    }
    await _cancelPendingPreviewIfAny();
    if (!mounted) {
      return;
    }
    context.read<GarageCubit>().selectVehicle(vehicle);
    context.read<EditorCubit>().attachVehicle(
          sessionId: session.sessionId,
          vehicle: vehicle,
        );
    setState(() {
      _selectedSlotCategory = null;
      _selectedAccessoryId = null;
    });
    context.read<ViewportCubit>().selectSlotCategory(null);
    await context.read<ViewportCubit>().loadVehicleFromSave(
          gameSiiPath: session.gameSiiPath,
          vehicleUnitId: vehicle.unitId,
        );
    if (!mounted) {
      return;
    }
    await _applySmartCatalogQuery(
      mode: context.read<EditorCubit>().state.mode,
      slot: null,
      vehicle: vehicle,
    );
  }

  Future<void> _handleBackupAndSave() async {
    final profileState = context.read<ProfileCubit>().state;
    final editorCubit = context.read<EditorCubit>();
    final profileId = profileState.selectedProfile?.id ?? 'default_profile';
    final saveId = profileState.selectedSlot?.slotId ?? 'quicksave';

    await editorCubit.saveChanges(
      profileId: profileId,
      saveId: saveId,
    );
    if (!mounted) {
      return;
    }
    final state = editorCubit.state;
    if (state.status == EditorStatus.error && state.errorMessage != null) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(state.errorMessage!)),
      );
    } else if (state.lastCommit != null) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text(AppStrings.editorSaveSuccess)),
      );
    }
  }

  ViewportAccessoryInput _toViewportInput(
    String unitId,
    String slotCategory,
    String dataPath, {
    bool isInterior = false,
    RgbColor? paintColor,
    List<SlotHookupPair> slots = const [],
  }) {
    return ViewportAccessoryInput(
      unitId: unitId,
      slotCategory: slotCategory,
      dataPath: dataPath,
      isInterior: isInterior,
      paintColor: paintColor == null
          ? null
          : [paintColor.r, paintColor.g, paintColor.b],
      slots: slots
          .map(
            (s) => ViewportHookupInput(
              slotName: s.slotName,
              slotHookup: s.slotHookup,
            ),
          )
          .toList(growable: false),
    );
  }

  @override
  Widget build(BuildContext context) {
    final profileName = context.select<ProfileCubit, String?>(
      (c) => c.state.selectedProfile?.displayName,
    );
    final slotName = context.select<ProfileCubit, String?>(
      (c) => c.state.selectedSlot?.displayName,
    );
    final isIndexing = context.select<SetupCubit, bool>(
      (c) => c.state.status == SetupStatus.indexing,
    );

    return BlocConsumer<EditorCubit, EditorState>(
      listenWhen: (prev, curr) =>
          prev.errorMessage != curr.errorMessage && curr.errorMessage != null,
      listener: (context, state) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(state.errorMessage!)),
        );
      },
      builder: (context, editorState) {
        final garageState = context.watch<GarageCubit>().state;
        final catalogState = context.watch<CatalogCubit>().state;
        final vehicles = <VehicleSummary>[
          ...garageState.trucks,
          ...garageState.trailers,
        ];
        final selectedAccessory = _findAccessoryById(
          editorState.vehicle,
          _selectedAccessoryId,
        );
        final hookupAcc = _findAccessoryById(
          editorState.vehicle,
          editorState.editingHookupUnitId,
        );
        final hookupLayerLabel = hookupAcc == null
            ? null
            : '${hookupAcc.slotCategory} (${VehicleDisplayHelper.leafName(hookupAcc.dataPath)})';
        final hasAttachedHookup = hookupAcc != null &&
            editorState.editingHookupSlotName != null &&
            hookupAcc.slots.any(
              (s) =>
                  s.slotName.toLowerCase() ==
                  editorState.editingHookupSlotName!.toLowerCase(),
            );
        final tmpWarnings = TruckersMpAdvisor.analyze(editorState.vehicle);

        return Column(
          children: [
            EditorTopBar(
              profileName: profileName,
              slotName: slotName,
              vehicles: vehicles,
              activeVehicle: editorState.vehicle,
              dirty: editorState.dirty,
              undoCount: editorState.undoCount,
              canUndo: editorState.canUndo,
              canRedo: editorState.canRedo,
              isSaving: editorState.status == EditorStatus.saving,
              isMutating: editorState.status == EditorStatus.mutating,
              tmpWarnings: tmpWarnings,
              onSelectVehicle: _handleSelectVehicle,
              onUndo: context.read<EditorCubit>().undo,
              onRedo: context.read<EditorCubit>().redo,
              onOpenSnippetDialog: _handleOpenSnippetDialog,
              onBackupAndSave: _handleBackupAndSave,
            ),
            Expanded(
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  MountedSlotsTree(
                    vehicle: editorState.vehicle,
                    selectedSlotCategory: _selectedSlotCategory,
                    selectedAccessoryId: _selectedAccessoryId,
                    editingHookupUnitId: editorState.editingHookupUnitId,
                    onSelectSlot: _handleTreeSelectSlot,
                    onSelectAccessory: _handleTreeSelectAccessory,
                    onEditHookups: _handleEditHookups,
                    onTintAccessory: _handleTreeTintAccessory,
                    onRemoveAccessory: _handleRemoveAccessory,
                  ),
                  Expanded(
                    child: EditorViewportPane(
                      onSlotPinTap: _handleSlotPinTap,
                      onHookupPinTap: _handleHookupPinTap,
                      pendingPreview: editorState.pendingPreview,
                      onPreviewReplace: _commitPreviewReplace,
                      onPreviewAddStackLayer: _commitPreviewAddStackLayer,
                      onPreviewCancel: _cancelPendingPreviewIfAny,
                    ),
                  ),
                  EditorRightPanel(
                    activeTab: _activeTab,
                    editorMode: editorState.mode,
                    catalogState: catalogState,
                    searchController: _searchController,
                    selectedAccessory: selectedAccessory,
                    isIndexing: isIndexing,
                    previewDataPath: editorState.pendingPreview?.item.dataPath,
                    editingHookupLayerLabel: hookupLayerLabel,
                    editingHookupSlotName: editorState.editingHookupSlotName,
                    hasAttachedHookup: hasAttachedHookup,
                    loadIconPng: context.read<CatalogCubit>().loadIconPng,
                    canExportPreset: editorState.vehicle != null,
                    onSelectTab: (tab) => setState(() => _activeTab = tab),
                    onSelectMode: _handleModeChange,
                    onSearchSubmitted: context.read<CatalogCubit>().setSearch,
                    onClearSlot: () {
                      setState(() => _selectedSlotCategory = null);
                      context.read<ViewportCubit>().selectSlotCategory(null);
                      _applySmartCatalogQuery(
                        mode: editorState.mode,
                        slot: null,
                        vehicle: editorState.vehicle,
                      );
                    },
                    onSelectBrand: context.read<CatalogCubit>().setBrand,
                    onPickPart: _handlePickCatalogPart,
                    onLoadMore: context.read<CatalogCubit>().loadMore,
                    onBuildIndexNow: _handleBuildIndexNow,
                    onExitHookupMode: _handleExitHookupMode,
                    onRemoveHookup: _handleRemoveHookup,
                    onApplyPaint: _handleApplyPaint,
                    onApplyCompanySkin: _handleApplyCompanySkin,
                    onApplyAccessoryTint: _handleApplyAccessoryTint,
                    onClearAccessoryTint: _handleClearAccessoryTint,
                    onApplyPreset: _handleApplyPreset,
                    onExportCombo: _handleExportCombo,
                    onImportCombo: _handleImportCombo,
                  ),
                ],
              ),
            ),
          ],
        );
      },
    );
  }
}
