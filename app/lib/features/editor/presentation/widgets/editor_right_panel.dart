import 'dart:typed_data';

import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../catalog/cubit/catalog_state.dart';
import '../../../catalog/data/catalog_models.dart';
import '../../../garage/data/garage_models.dart';
import '../../cubit/editor_state.dart';
import 'catalog_parts_tab.dart';
import 'paint_controls_tab.dart';
import 'presets_tab.dart';

/// Active tab index inside [EditorRightPanel].
enum EditorInspectorTab {
  parts,
  paint,
  presets,
}

/// Right 320px catalog, paint/company skins, and presets panel.
class EditorRightPanel extends StatelessWidget {
  const EditorRightPanel({
    super.key,
    required this.activeTab,
    required this.editorMode,
    required this.catalogState,
    required this.searchController,
    required this.selectedAccessory,
    required this.isIndexing,
    this.previewDataPath,
    this.editingHookupLayerLabel,
    this.editingHookupSlotName,
    this.hasAttachedHookup = false,
    this.loadIconPng,
    required this.canExportPreset,
    required this.onSelectTab,
    required this.onSelectMode,
    required this.onSearchSubmitted,
    required this.onClearSlot,
    required this.onSelectBrand,
    required this.onPickPart,
    required this.onLoadMore,
    required this.onBuildIndexNow,
    required this.onExitHookupMode,
    required this.onRemoveHookup,
    required this.onApplyPaint,
    required this.onApplyCompanySkin,
    required this.onApplyAccessoryTint,
    required this.onClearAccessoryTint,
    required this.onApplyPreset,
    required this.onExportCombo,
    required this.onImportCombo,
  });

  final EditorInspectorTab activeTab;
  final EditorMode editorMode;
  final CatalogState catalogState;
  final TextEditingController searchController;
  final AccessorySummary? selectedAccessory;
  final bool isIndexing;
  final String? previewDataPath;
  final String? editingHookupLayerLabel;
  final String? editingHookupSlotName;
  final bool hasAttachedHookup;
  final Future<Uint8List?> Function(String iconName)? loadIconPng;
  final bool canExportPreset;
  final ValueChanged<EditorInspectorTab> onSelectTab;
  final ValueChanged<EditorMode> onSelectMode;
  final ValueChanged<String> onSearchSubmitted;
  final VoidCallback onClearSlot;
  final ValueChanged<String?> onSelectBrand;
  final ValueChanged<CatalogItem> onPickPart;
  final VoidCallback onLoadMore;
  final VoidCallback onBuildIndexNow;
  final VoidCallback onExitHookupMode;
  final VoidCallback onRemoveHookup;
  final void Function({
    required RgbColor baseColor,
    required RgbColor flipColor,
    required RgbColor flakeColor,
    required RgbColor maskRColor,
    required RgbColor maskGColor,
    required RgbColor maskBColor,
  }) onApplyPaint;
  final ValueChanged<CompanyInfo> onApplyCompanySkin;
  final ValueChanged<RgbColor> onApplyAccessoryTint;
  final VoidCallback onClearAccessoryTint;
  final ValueChanged<HybridPreset> onApplyPreset;
  final VoidCallback onExportCombo;
  final VoidCallback onImportCombo;

  @override
  Widget build(BuildContext context) {
    final isFreeHybrid = editorMode == EditorMode.freeSaveEdit;

    return Container(
      width: AppSizes.editorRightPanelWidth,
      decoration: const BoxDecoration(
        color: AppColors.surfaceContainerLow,
        border: Border(
          left: BorderSide(
            color: AppColors.outlineVariant,
            width: AppSizes.borderWidth,
          ),
        ),
      ),
      child: Column(
        children: [
          Container(
            padding: AppPadding.sm,
            decoration: const BoxDecoration(
              border: Border(
                bottom: BorderSide(
                  color: AppColors.outlineVariant,
                  width: AppSizes.borderWidth,
                ),
              ),
            ),
            child: Container(
              padding: AppPadding.xs,
              decoration: BoxDecoration(
                color: AppColors.surfaceContainerLowest,
                borderRadius: BorderRadius.circular(AppSizes.radiusSm),
                border: Border.all(
                  color: AppColors.outlineVariant,
                  width: AppSizes.borderWidth,
                ),
              ),
              child: Row(
                children: [
                  Expanded(
                    child: _RightPanelTab(
                      label: AppStrings.editorTabParts,
                      selected: activeTab == EditorInspectorTab.parts,
                      onTap: () => onSelectTab(EditorInspectorTab.parts),
                    ),
                  ),
                  const SizedBox(width: AppSpacing.xs),
                  Expanded(
                    child: _RightPanelTab(
                      label: AppStrings.editorTabPaint,
                      selected: activeTab == EditorInspectorTab.paint,
                      onTap: () => onSelectTab(EditorInspectorTab.paint),
                    ),
                  ),
                  const SizedBox(width: AppSpacing.xs),
                  Expanded(
                    child: _RightPanelTab(
                      label: AppStrings.editorTabPresets,
                      selected: activeTab == EditorInspectorTab.presets,
                      onTap: () => onSelectTab(EditorInspectorTab.presets),
                    ),
                  ),
                ],
              ),
            ),
          ),
          Container(
            padding: AppPadding.panelHeader,
            decoration: const BoxDecoration(
              border: Border(
                bottom: BorderSide(
                  color: AppColors.outlineVariant,
                  width: AppSizes.borderWidth,
                ),
              ),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Text(
                  AppStrings.editorCatalogModeLabel,
                  style: AppTypography.labelSm,
                ),
                const SizedBox(height: AppSpacing.xs),
                Container(
                  padding: AppPadding.xs,
                  decoration: BoxDecoration(
                    color: AppColors.surfaceContainerLowest,
                    borderRadius: BorderRadius.circular(AppSizes.radiusSm),
                    border: Border.all(
                      color: AppColors.outlineVariant,
                      width: AppSizes.borderWidth,
                    ),
                  ),
                  child: Row(
                    children: [
                      Expanded(
                        child: _ModeOption(
                          label: AppStrings.editorModeCompatible,
                          selected: !isFreeHybrid,
                          amber: false,
                          onTap: () => onSelectMode(EditorMode.compatible),
                        ),
                      ),
                      const SizedBox(width: AppSpacing.xs),
                      Expanded(
                        child: _ModeOption(
                          label: AppStrings.editorModeFreeHybrid,
                          selected: isFreeHybrid,
                          amber: true,
                          onTap: () => onSelectMode(EditorMode.freeSaveEdit),
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
          Expanded(
            child: switch (activeTab) {
              EditorInspectorTab.parts => CatalogPartsTab(
                  state: catalogState,
                  searchController: searchController,
                  activeBrand: catalogState.query.brand,
                  isFreeHybrid: isFreeHybrid,
                  isIndexing: isIndexing,
                  previewDataPath: previewDataPath,
                  editingHookupLayerLabel: editingHookupLayerLabel,
                  editingHookupSlotName: editingHookupSlotName,
                  hasAttachedHookup: hasAttachedHookup,
                  loadIconPng: loadIconPng,
                  onSearchSubmitted: onSearchSubmitted,
                  onClearSlot: onClearSlot,
                  onSelectBrand: onSelectBrand,
                  onPickPart: onPickPart,
                  onLoadMore: onLoadMore,
                  onBuildIndexNow: onBuildIndexNow,
                  onOpenPaintTab: () => onSelectTab(EditorInspectorTab.paint),
                  onExitHookupMode: onExitHookupMode,
                  onRemoveHookup: onRemoveHookup,
                ),
              EditorInspectorTab.paint => PaintControlsTab(
                  selectedAccessory: selectedAccessory,
                  companies: catalogState.companies,
                  loadIconPng: loadIconPng,
                  onApplyPaint: onApplyPaint,
                  onApplyCompanySkin: onApplyCompanySkin,
                  onApplyAccessoryTint: onApplyAccessoryTint,
                  onClearAccessoryTint: onClearAccessoryTint,
                ),
              EditorInspectorTab.presets => PresetsTab(
                  presets: catalogState.presets,
                  canExport: canExportPreset,
                  onApplyPreset: onApplyPreset,
                  onExportCombo: onExportCombo,
                  onImportCombo: onImportCombo,
                ),
            },
          ),
        ],
      ),
    );
  }
}

class _RightPanelTab extends StatelessWidget {
  const _RightPanelTab({
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final String label;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: selected
          ? AppColors.surfaceContainerHigh
          : AppColors.transparent,
      borderRadius: BorderRadius.circular(AppSizes.radiusSm),
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        child: Padding(
          padding: AppPadding.chip,
          child: Center(
            child: Text(
              label,
              style: AppTypography.labelSm.copyWith(
                color: selected
                    ? AppColors.onSurface
                    : AppColors.onSurfaceVariant,
              ),
              overflow: TextOverflow.ellipsis,
            ),
          ),
        ),
      ),
    );
  }
}

class _ModeOption extends StatelessWidget {
  const _ModeOption({
    required this.label,
    required this.selected,
    required this.amber,
    required this.onTap,
  });

  final String label;
  final bool selected;
  final bool amber;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final bg = !selected
        ? AppColors.transparent
        : amber
            ? AppColors.primaryContainer
            : AppColors.surfaceContainerHigh;
    final fg = !selected
        ? AppColors.onSurfaceVariant
        : amber
            ? AppColors.onPrimaryContainer
            : AppColors.onSurface;

    return Material(
      color: bg,
      borderRadius: BorderRadius.circular(AppSizes.radiusSm),
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        child: Padding(
          padding: AppPadding.chip,
          child: Center(
            child: Text(
              label,
              style: AppTypography.labelSm.copyWith(color: fg),
              overflow: TextOverflow.ellipsis,
            ),
          ),
        ),
      ),
    );
  }
}
