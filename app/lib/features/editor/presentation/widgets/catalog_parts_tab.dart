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
import '../../../shell/presentation/widgets/cad_primitives.dart';
import 'catalog_icon_thumbnail.dart';

/// Parts & Addon Hookups tab inside the right 320px catalog inspector.
class CatalogPartsTab extends StatelessWidget {
  const CatalogPartsTab({
    super.key,
    required this.state,
    required this.searchController,
    required this.activeBrand,
    required this.isFreeHybrid,
    required this.isIndexing,
    this.previewDataPath,
    this.editingHookupLayerLabel,
    this.editingHookupSlotName,
    this.hasAttachedHookup = false,
    this.loadIconPng,
    required this.onSearchSubmitted,
    required this.onClearSlot,
    required this.onSelectBrand,
    required this.onPickPart,
    required this.onLoadMore,
    required this.onBuildIndexNow,
    required this.onOpenPaintTab,
    required this.onExitHookupMode,
    required this.onRemoveHookup,
  });

  final CatalogState state;
  final TextEditingController searchController;
  final String? activeBrand;
  final bool isFreeHybrid;
  final bool isIndexing;
  final String? previewDataPath;
  final String? editingHookupLayerLabel;
  final String? editingHookupSlotName;
  final bool hasAttachedHookup;
  final Future<Uint8List?> Function(String iconName)? loadIconPng;
  final ValueChanged<String> onSearchSubmitted;
  final VoidCallback onClearSlot;
  final ValueChanged<String?> onSelectBrand;
  final ValueChanged<CatalogItem> onPickPart;
  final VoidCallback onLoadMore;
  final VoidCallback onBuildIndexNow;
  final VoidCallback onOpenPaintTab;
  final VoidCallback onExitHookupMode;
  final VoidCallback onRemoveHookup;

  bool get _isHookupMode => editingHookupLayerLabel != null;

  @override
  Widget build(BuildContext context) {
    final activeSlot = state.query.slot;
    final brands = state.facets?.brands ?? const <String>[];
    final cacheError = state.status == CatalogStatus.error;

    return Column(
      children: [
        if (_isHookupMode)
          _HookupModeBanner(
            layerLabel: editingHookupLayerLabel!,
            slotName: editingHookupSlotName,
            hasAttachedHookup: hasAttachedHookup,
            onRemoveHookup: onRemoveHookup,
            onExitHookupMode: onExitHookupMode,
          ),
        Padding(
          padding: AppPadding.md,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              TextField(
                controller: searchController,
                style: AppTypography.bodySm.copyWith(
                  color: AppColors.onSurface,
                ),
                decoration: cadInputDecoration(
                  hintText: _isHookupMode
                      ? 'Search Lumen, Light2, Hella, Bibendum...'
                      : AppStrings.editorSearchPartsHint,
                  prefixIcon: Icons.search,
                  dense: true,
                  suffixIcon: searchController.text.isNotEmpty
                      ? IconButton(
                          icon: const Icon(Icons.close, size: AppSizes.iconXs),
                          onPressed: () {
                            searchController.clear();
                            onSearchSubmitted('');
                          },
                        )
                      : null,
                ),
                onSubmitted: onSearchSubmitted,
              ),
              const SizedBox(height: AppSpacing.sm),
              if (!_isHookupMode)
                Wrap(
                  spacing: AppSpacing.xs,
                  runSpacing: AppSpacing.xs,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    if (activeSlot != null && activeSlot.isNotEmpty)
                      InkWell(
                        onTap: onClearSlot,
                        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
                        child: CadBadge(
                          label: '${AppStrings.formatSlotFilter(activeSlot)} ×',
                          tone: CadBadgeTone.cyan,
                          monospace: true,
                        ),
                      )
                    else
                      const CadBadge(
                        label: AppStrings.editorAllSlots,
                        tone: CadBadgeTone.neutral,
                        monospace: true,
                      ),
                    _BrandFilterDropdown(
                      brands: brands,
                      selectedBrand: activeBrand,
                      onChanged: onSelectBrand,
                    ),
                  ],
                ),
            ],
          ),
        ),
        Expanded(
          child: isIndexing
              ? const _IndexingPlaceholder()
              : cacheError
                  ? _CacheMissingCard(
                      errorMessage: state.errorMessage,
                      onBuildIndexNow: onBuildIndexNow,
                    )
                  : state.status == CatalogStatus.loading
                      ? const Center(
                          child: CircularProgressIndicator(
                            strokeWidth: AppSizes.loadingStrokeWidth,
                            color: AppColors.primaryContainer,
                          ),
                        )
                      : state.items.isEmpty
                          ? _EmptyResultsCard(
                              isHookupMode: _isHookupMode,
                              onBuildIndexNow: onBuildIndexNow,
                            )
                          : ListView.separated(
                              padding: AppPadding.sectionHorizontal,
                              itemCount:
                                  state.items.length + (state.hasMore ? 1 : 0),
                              separatorBuilder: (_, _) =>
                                  const SizedBox(height: AppSpacing.sm),
                              itemBuilder: (context, index) {
                                if (index >= state.items.length) {
                                  return Padding(
                                    padding: AppPadding.bottomMd,
                                    child: CadSecondaryButton(
                                      label: AppStrings.editorLoadMore,
                                      onPressed:
                                          state.status ==
                                                  CatalogStatus.loadingMore
                                              ? null
                                              : onLoadMore,
                                    ),
                                  );
                                }
                                final item = state.items[index];
                                return _CatalogPartCard(
                                  item: item,
                                  isSelected:
                                      state.selectedItem?.dataPath ==
                                          item.dataPath,
                                  isPreviewing:
                                      previewDataPath == item.dataPath,
                                  isFreeHybrid: isFreeHybrid,
                                  isHookupMode: _isHookupMode,
                                  loadIconPng: loadIconPng,
                                  onTap: () => onPickPart(item),
                                );
                              },
                            ),
        ),
        const Divider(),
        Padding(
          padding: AppPadding.sm,
          child: Row(
            children: [
              const Expanded(
                child: Text(
                  AppStrings.editorPaintBaseSection,
                  style: AppTypography.labelSm,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              TextButton(
                onPressed: onOpenPaintTab,
                style: TextButton.styleFrom(
                  foregroundColor: AppColors.tertiary,
                  padding: AppPadding.chip,
                  minimumSize: Size.zero,
                  tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                ),
                child: const Text(
                  AppStrings.editorPaintFullControls,
                  style: AppTypography.labelSm,
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}

class _HookupModeBanner extends StatelessWidget {
  const _HookupModeBanner({
    required this.layerLabel,
    required this.slotName,
    required this.hasAttachedHookup,
    required this.onRemoveHookup,
    required this.onExitHookupMode,
  });

  final String layerLabel;
  final String? slotName;
  final bool hasAttachedHookup;
  final VoidCallback onRemoveHookup;
  final VoidCallback onExitHookupMode;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: double.infinity,
      padding: AppPadding.panelHeader,
      decoration: const BoxDecoration(
        color: AppColors.warningContainer,
        border: Border(
          bottom: BorderSide(
            color: AppColors.primaryContainer,
            width: AppSizes.borderWidth,
          ),
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              const Icon(
                Icons.hub_outlined,
                size: AppSizes.iconSm,
                color: AppColors.primaryContainer,
              ),
              const SizedBox(width: AppSpacing.xs),
              Expanded(
                child: Text(
                  slotName != null
                      ? '$layerLabel -> $slotName'
                      : '${AppStrings.editorHookupModeLabel}: $layerLabel',
                  style: AppTypography.monoSm.copyWith(
                    color: AppColors.onWarningContainer,
                  ),
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              CadIconButton(
                icon: Icons.close,
                tooltip: AppStrings.editorHookupExit,
                size: 24,
                onPressed: onExitHookupMode,
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.xs),
          Text(
            slotName != null
                ? 'Pick an addon hookup below to attach it to $slotName.'
                : AppStrings.editorHookupPickHint,
            style: AppTypography.monoXs.copyWith(
              color: AppColors.onWarningContainer,
            ),
          ),
          if (slotName != null && hasAttachedHookup) ...[
            const SizedBox(height: AppSpacing.xs),
            CadSecondaryButton(
              label: AppStrings.editorHookupRemove,
              icon: Icons.delete_outline,
              danger: true,
              padding: AppPadding.buttonCompact,
              onPressed: onRemoveHookup,
            ),
          ],
        ],
      ),
    );
  }
}

class _IndexingPlaceholder extends StatelessWidget {
  const _IndexingPlaceholder();

  @override
  Widget build(BuildContext context) {
    return const Center(
      child: Padding(
        padding: AppPadding.lg,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            CircularProgressIndicator(
              strokeWidth: AppSizes.loadingStrokeWidth,
              color: AppColors.primaryContainer,
            ),
            SizedBox(height: AppSpacing.md),
            Text(
              AppStrings.editorIndexingNow,
              style: AppTypography.bodySm,
              textAlign: TextAlign.center,
            ),
          ],
        ),
      ),
    );
  }
}

class _CacheMissingCard extends StatelessWidget {
  const _CacheMissingCard({
    this.errorMessage,
    required this.onBuildIndexNow,
  });

  final String? errorMessage;
  final VoidCallback onBuildIndexNow;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: Padding(
        padding: AppPadding.lg,
        child: CadCard(
          padding: AppPadding.md,
          color: AppColors.surfaceContainer,
          borderColor: AppColors.warning,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Icon(
                Icons.storage_outlined,
                size: AppSizes.iconLg,
                color: AppColors.warning,
              ),
              const SizedBox(height: AppSpacing.sm),
              const Text(
                AppStrings.editorCacheMissingTitle,
                style: AppTypography.titleSm,
                textAlign: TextAlign.center,
              ),
              const SizedBox(height: AppSpacing.xs),
              const Text(
                AppStrings.editorCacheMissingBody,
                style: AppTypography.bodySm,
                textAlign: TextAlign.center,
              ),
              if (errorMessage != null && errorMessage!.isNotEmpty) ...[
                const SizedBox(height: AppSpacing.xs),
                Text(
                  errorMessage!,
                  style: AppTypography.monoXs,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  textAlign: TextAlign.center,
                ),
              ],
              const SizedBox(height: AppSpacing.md),
              CadPrimaryButton(
                label: AppStrings.editorBuildIndexNow,
                icon: Icons.bolt,
                expanded: true,
                onPressed: onBuildIndexNow,
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _EmptyResultsCard extends StatelessWidget {
  const _EmptyResultsCard({
    required this.isHookupMode,
    required this.onBuildIndexNow,
  });

  final bool isHookupMode;
  final VoidCallback onBuildIndexNow;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: Padding(
        padding: AppPadding.lg,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              isHookupMode
                  ? 'No addon hookups matched your search.'
                  : AppStrings.editorNoCatalogItems,
              style: AppTypography.bodySm,
              textAlign: TextAlign.center,
            ),
            const SizedBox(height: AppSpacing.md),
            CadSecondaryButton(
              label: AppStrings.editorBuildIndexNow,
              icon: Icons.refresh,
              padding: AppPadding.buttonCompact,
              onPressed: onBuildIndexNow,
            ),
          ],
        ),
      ),
    );
  }
}

class _BrandFilterDropdown extends StatelessWidget {
  const _BrandFilterDropdown({
    required this.brands,
    required this.selectedBrand,
    required this.onChanged,
  });

  final List<String> brands;
  final String? selectedBrand;
  final ValueChanged<String?> onChanged;

  @override
  Widget build(BuildContext context) {
    final label = (selectedBrand != null && selectedBrand!.isNotEmpty)
        ? AppStrings.formatBrandBadge(selectedBrand!)
        : AppStrings.editorAllBrands;
    return PopupMenuButton<String>(
      tooltip: 'Filter by brand',
      color: AppColors.surfaceContainerLow,
      onSelected: (value) => onChanged(value.isEmpty ? null : value),
      itemBuilder: (context) => [
        const PopupMenuItem<String>(
          value: '',
          child: Text(AppStrings.editorAllBrands, style: AppTypography.monoSm),
        ),
        for (final brand in brands.take(60))
          PopupMenuItem<String>(
            value: brand,
            child: Text(
              AppStrings.formatBrandBadge(brand),
              style: AppTypography.monoSm,
            ),
          ),
      ],
      child: CadBadge(
        label: label,
        tone: selectedBrand != null && selectedBrand!.isNotEmpty
            ? CadBadgeTone.amber
            : CadBadgeTone.neutral,
        monospace: true,
      ),
    );
  }
}

class _CatalogPartCard extends StatelessWidget {
  const _CatalogPartCard({
    required this.item,
    required this.isSelected,
    required this.isPreviewing,
    required this.isFreeHybrid,
    required this.isHookupMode,
    required this.loadIconPng,
    required this.onTap,
  });

  final CatalogItem item;
  final bool isSelected;
  final bool isPreviewing;
  final bool isFreeHybrid;
  final bool isHookupMode;
  final Future<Uint8List?> Function(String iconName)? loadIconPng;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final displayName = AppStrings.formatCatalogName(
      item.name,
      fallbackUnitName: item.unitName,
    );
    final brandLabel = isHookupMode
        ? 'Hookup'
        : AppStrings.formatBrandBadge(item.brand);
    final brandTone = isHookupMode
        ? CadBadgeTone.cyan
        : isFreeHybrid
            ? CadBadgeTone.amber
            : CadBadgeTone.neutral;
    final hasDlc = item.dlcName != null && item.dlcName!.isNotEmpty;
    final borderColor = isPreviewing
        ? AppColors.primaryContainer
        : isSelected
            ? AppColors.tertiary
            : AppColors.outlineVariant;

    return Material(
      color: AppColors.surfaceContainer,
      borderRadius: BorderRadius.circular(AppSizes.radiusSm),
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        hoverColor: AppColors.surfaceContainerHigh,
        child: Container(
          padding: AppPadding.sm,
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(AppSizes.radiusSm),
            border: Border.all(
              color: borderColor,
              width: isPreviewing
                  ? AppSizes.borderWidthSelected
                  : AppSizes.borderWidth,
            ),
          ),
          child: Row(
            children: [
              CatalogIconThumbnail(
                iconName: item.icon,
                slotCategory: isHookupMode ? 'addon_hookup' : item.slot,
                loadIconPng: loadIconPng,
              ),
              const SizedBox(width: AppSpacing.sm),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: Text(
                            displayName,
                            style: AppTypography.titleSm,
                            overflow: TextOverflow.ellipsis,
                          ),
                        ),
                        const SizedBox(width: AppSpacing.xs),
                        CadBadge(
                          label: brandLabel,
                          tone: brandTone,
                          monospace: true,
                          padding: AppPadding.chipTight,
                        ),
                      ],
                    ),
                    const SizedBox(height: AppSpacing.xxs),
                    Row(
                      children: [
                        Expanded(
                          child: Text(
                            isHookupMode
                                ? item.unitName.replaceAll('.addon_hookup', '')
                                : '${item.slot} · ${item.unitName}',
                            style: AppTypography.monoXs,
                            overflow: TextOverflow.ellipsis,
                          ),
                        ),
                        if (hasDlc) ...[
                          const SizedBox(width: AppSpacing.xs),
                          const CadBadge(
                            label: 'DLC',
                            tone: CadBadgeTone.neutral,
                            monospace: true,
                            padding: AppPadding.chipTight,
                          ),
                        ],
                        if (isPreviewing) ...[
                          const SizedBox(width: AppSpacing.xs),
                          const CadBadge(
                            label: '3D',
                            tone: CadBadgeTone.amber,
                            monospace: true,
                            padding: AppPadding.chipTight,
                          ),
                        ],
                      ],
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
