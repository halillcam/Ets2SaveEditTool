import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';

import '../../../../core/constants/app_strings.dart';
import '../../../catalog/cubit/catalog_cubit.dart';
import '../../../catalog/data/catalog_models.dart';
import '../../../garage/cubit/garage_cubit.dart';
import '../../../garage/data/garage_models.dart';
import '../../../profile/cubit/profile_cubit.dart';
import '../../../viewport/cubit/viewport_cubit.dart';
import '../../../viewport/data/viewport_repository.dart';
import '../../cubit/editor_cubit.dart';
import '../../cubit/editor_state.dart';
import '../widgets/editor_right_panel.dart';
import '../widgets/editor_top_bar.dart';
import '../widgets/editor_viewport_pane.dart';
import '../widgets/mounted_slots_tree.dart';
import '../widgets/snippet_dialog.dart';

/// Screen 4 — Main 3D Vehicle Editor Workspace tying Editor, Catalog, and Viewport together.
class EditorPage extends StatefulWidget {
  const EditorPage({super.key});

  @override
  State<EditorPage> createState() => _EditorPageState();
}

class _EditorPageState extends State<EditorPage> {
  EditorInspectorTab _activeTab = EditorInspectorTab.parts;
  String? _selectedSlotCategory;
  String? _selectedAccessoryId;
  final TextEditingController _searchController = TextEditingController();

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  AccessorySummary? _findSelectedAccessory(VehicleSummary? vehicle) {
    if (vehicle == null || _selectedAccessoryId == null) {
      return null;
    }
    for (final acc in vehicle.accessories) {
      if (acc.unitId == _selectedAccessoryId) {
        return acc;
      }
    }
    return null;
  }

  String? _extractBrandToken(VehicleSummary? vehicle) {
    if (vehicle == null) {
      return null;
    }
    if (vehicle.brand != null && vehicle.brand!.isNotEmpty) {
      return vehicle.brand;
    }
    for (final acc in vehicle.accessories) {
      if (acc.slotCategory == 'chassis') {
        final segs = acc.dataPath.replaceAll('\\', '/').split('/');
        final idx = segs.indexOf(vehicle.isTrailer ? 'trailer_owned' : 'truck');
        if (idx >= 0 && idx + 1 < segs.length) {
          return segs[idx + 1];
        }
      }
    }
    return null;
  }

  Future<void> _handleSlotPinTap(ViewportSlotPin pin) async {
    final slot = pin.slotCategory;
    setState(() {
      _selectedSlotCategory = slot;
      _activeTab = EditorInspectorTab.parts;
      final vehicle = context.read<EditorCubit>().state.vehicle;
      if (vehicle != null) {
        final matching = vehicle.accessories
            .where((a) => a.slotCategory.toLowerCase() == slot.toLowerCase());
        _selectedAccessoryId = matching.isNotEmpty ? matching.first.unitId : null;
      }
    });
    context.read<ViewportCubit>().selectSlotCategory(slot);
    await context.read<CatalogCubit>().setSlot(slot);
  }

  Future<void> _handleTreeSelectSlot(String slotCategory) async {
    setState(() => _selectedSlotCategory = slotCategory);
    context.read<ViewportCubit>().selectSlotCategory(slotCategory);
    await context.read<CatalogCubit>().setSlot(slotCategory);
  }

  void _handleTreeSelectAccessory(AccessorySummary acc) {
    setState(() {
      _selectedAccessoryId = acc.unitId;
      _selectedSlotCategory = acc.slotCategory;
    });
    context.read<ViewportCubit>().selectSlotCategory(acc.slotCategory);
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
    final viewportCubit = context.read<ViewportCubit>();
    final catalogCubit = context.read<CatalogCubit>();
    final garageCubit = context.read<GarageCubit>();
    final vehicle = editorCubit.state.vehicle;
    if (vehicle == null) {
      return;
    }

    final slotCategory = item.slot.isNotEmpty
        ? item.slot
        : (_selectedSlotCategory ?? 'b_grill');
    final isFreeHybrid = editorCubit.state.isFreeSaveEdit;
    final unitType = item.unitType.isNotEmpty
        ? item.unitType
        : 'vehicle_addon_accessory';

    AccessorySummary? existingSingle;
    if (!isFreeHybrid) {
      final matches = vehicle.accessories
          .where((a) => a.slotCategory.toLowerCase() == slotCategory.toLowerCase())
          .toList(growable: false);
      if (matches.length == 1) {
        existingSingle = matches.first;
      }
    }

    await catalogCubit.selectItem(item.dataPath);

    if (existingSingle != null) {
      await editorCubit.updateAccessory(
        accessoryId: existingSingle.unitId,
        dataPath: item.dataPath,
      );
      await viewportCubit.replaceAccessory(
        oldUnitId: existingSingle.unitId,
        newAccessory: ViewportAccessoryInput(
          unitId: existingSingle.unitId,
          slotCategory: slotCategory,
          dataPath: item.dataPath,
          isInterior: existingSingle.isInterior,
        ),
      );
    } else {
      final beforeIds = vehicle.accessories.map((a) => a.unitId).toSet();
      await editorCubit.addAccessory(
        unitType: unitType,
        dataPath: item.dataPath,
      );
      final updated = editorCubit.state.vehicle;
      if (updated != null) {
        final created = updated.accessories.firstWhere(
          (a) => !beforeIds.contains(a.unitId),
          orElse: () => updated.accessories.last,
        );
        await viewportCubit.mountAccessory(
          ViewportAccessoryInput(
            unitId: created.unitId,
            slotCategory: created.slotCategory,
            dataPath: created.dataPath,
            isInterior: created.isInterior,
            slots: created.slots
                .map(
                  (s) => ViewportHookupInput(
                    slotName: s.slotName,
                    slotHookup: s.slotHookup,
                  ),
                )
                .toList(growable: false),
          ),
        );
      }
    }

    final latest = editorCubit.state.vehicle;
    if (mounted && latest != null) {
      garageCubit.applyUpdatedVehicle(latest);
    }
  }

  Future<void> _handleModeChange(EditorMode mode) async {
    final editorCubit = context.read<EditorCubit>();
    final catalogCubit = context.read<CatalogCubit>();
    editorCubit.setMode(mode);
    final brand = mode == EditorMode.compatible
        ? _extractBrandToken(editorCubit.state.vehicle)
        : null;
    await catalogCubit.setSuitableFor(brand);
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
    await catalog.applyQuery(
      CatalogQuery(
        companyId: company.companyId,
        companyPaintOnly: true,
      ),
    );
    if (mounted) {
      setState(() => _activeTab = EditorInspectorTab.parts);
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
      final beforeIds =
          editorCubit.state.vehicle?.accessories.map((a) => a.unitId).toSet() ??
          const <String>{};
      await editorCubit.addAccessory(
        unitType: 'vehicle_addon_accessory',
        dataPath: part.dataPath,
      );
      final updated = editorCubit.state.vehicle;
      if (updated != null && updated.accessories.isNotEmpty) {
        final created = updated.accessories.firstWhere(
          (a) => !beforeIds.contains(a.unitId),
          orElse: () => updated.accessories.last,
        );
        await viewportCubit.mountAccessory(
          ViewportAccessoryInput(
            unitId: created.unitId,
            slotCategory: part.slot.isNotEmpty ? part.slot : created.slotCategory,
            dataPath: created.dataPath,
            isInterior: created.isInterior,
          ),
        );
      }
    }

    final latest = editorCubit.state.vehicle;
    if (mounted && latest != null) {
      garageCubit.applyUpdatedVehicle(latest);
    }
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

  @override
  Widget build(BuildContext context) {
    final profileName = context.select<ProfileCubit, String?>(
      (c) => c.state.selectedProfile?.displayName,
    );
    final slotName = context.select<ProfileCubit, String?>(
      (c) => c.state.selectedSlot?.displayName,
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
        final selectedAccessory = _findSelectedAccessory(editorState.vehicle);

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
                    onSelectSlot: _handleTreeSelectSlot,
                    onSelectAccessory: _handleTreeSelectAccessory,
                    onTintAccessory: _handleTreeTintAccessory,
                    onRemoveAccessory: _handleRemoveAccessory,
                  ),
                  Expanded(
                    child: EditorViewportPane(
                      onSlotPinTap: _handleSlotPinTap,
                    ),
                  ),
                  EditorRightPanel(
                    activeTab: _activeTab,
                    editorMode: editorState.mode,
                    catalogState: catalogState,
                    searchController: _searchController,
                    selectedAccessory: selectedAccessory,
                    onSelectTab: (tab) => setState(() => _activeTab = tab),
                    onSelectMode: _handleModeChange,
                    onSearchSubmitted: context.read<CatalogCubit>().setSearch,
                    onClearSlot: () {
                      setState(() => _selectedSlotCategory = null);
                      context.read<ViewportCubit>().selectSlotCategory(null);
                      context.read<CatalogCubit>().setSlot(null);
                    },
                    onSelectBrand: context.read<CatalogCubit>().setBrand,
                    onPickPart: _handlePickCatalogPart,
                    onLoadMore: context.read<CatalogCubit>().loadMore,
                    onApplyPaint: _handleApplyPaint,
                    onApplyCompanySkin: _handleApplyCompanySkin,
                    onApplyAccessoryTint: _handleApplyAccessoryTint,
                    onClearAccessoryTint: _handleClearAccessoryTint,
                    onApplyPreset: _handleApplyPreset,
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
