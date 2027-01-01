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

/// Parts tab inside the right 320px catalog inspector.
class CatalogPartsTab extends StatelessWidget {
  const CatalogPartsTab({
    super.key,
    required this.state,
    required this.searchController,
    required this.activeBrand,
    required this.isFreeHybrid,
    required this.onSearchSubmitted,
    required this.onClearSlot,
    required this.onSelectBrand,
    required this.onPickPart,
    required this.onLoadMore,
    required this.onOpenPaintTab,
  });

  final CatalogState state;
  final TextEditingController searchController;
  final String? activeBrand;
  final bool isFreeHybrid;
  final ValueChanged<String> onSearchSubmitted;
  final VoidCallback onClearSlot;
  final ValueChanged<String?> onSelectBrand;
  final ValueChanged<CatalogItem> onPickPart;
  final VoidCallback onLoadMore;
  final VoidCallback onOpenPaintTab;

  @override
  Widget build(BuildContext context) {
    final activeSlot = state.query.slot;
    final brands = state.facets?.brands ?? const <String>[];

    return Column(
      children: [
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
                  hintText: AppStrings.editorSearchPartsHint,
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
          child: state.status == CatalogStatus.loading
              ? const Center(
                  child: CircularProgressIndicator(
                    strokeWidth: AppSizes.loadingStrokeWidth,
                    color: AppColors.primaryContainer,
                  ),
                )
              : state.items.isEmpty
                  ? const Center(
                      child: Padding(
                        padding: AppPadding.lg,
                        child: Text(
                          AppStrings.editorNoCatalogItems,
                          style: AppTypography.bodySm,
                          textAlign: TextAlign.center,
                        ),
                      ),
                    )
                  : ListView.separated(
                      padding: AppPadding.sectionHorizontal,
                      itemCount: state.items.length + (state.hasMore ? 1 : 0),
                      separatorBuilder: (_, _) =>
                          const SizedBox(height: AppSpacing.sm),
                      itemBuilder: (context, index) {
                        if (index >= state.items.length) {
                          return Padding(
                            padding: AppPadding.bottomMd,
                            child: CadSecondaryButton(
                              label: AppStrings.editorLoadMore,
                              onPressed:
                                  state.status == CatalogStatus.loadingMore
                                      ? null
                                      : onLoadMore,
                            ),
                          );
                        }
                        final item = state.items[index];
                        return _CatalogPartCard(
                          item: item,
                          isSelected:
                              state.selectedItem?.dataPath == item.dataPath,
                          isFreeHybrid: isFreeHybrid,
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
        ? selectedBrand!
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
        for (final brand in brands.take(40))
          PopupMenuItem<String>(
            value: brand,
            child: Text(brand, style: AppTypography.monoSm),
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
    required this.isFreeHybrid,
    required this.onTap,
  });

  final CatalogItem item;
  final bool isSelected;
  final bool isFreeHybrid;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final badgeLabel = item.dlcName != null && item.dlcName!.isNotEmpty
        ? 'DLC'
        : isFreeHybrid
            ? AppStrings.editorPresetHybrid
            : 'Native';
    final badgeTone = isFreeHybrid
        ? CadBadgeTone.amber
        : CadBadgeTone.neutral;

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
              color: isSelected
                  ? AppColors.primaryContainer
                  : AppColors.outlineVariant,
              width: AppSizes.borderWidth,
            ),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(
                      item.name.isNotEmpty ? item.name : item.unitName,
                      style: AppTypography.titleSm,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  const SizedBox(width: AppSpacing.xs),
                  CadBadge(
                    label: badgeLabel,
                    tone: badgeTone,
                    monospace: true,
                    padding: AppPadding.chipTight,
                  ),
                ],
              ),
              const SizedBox(height: AppSpacing.xxs),
              Text(
                '${item.slot} · ${item.brand}',
                style: AppTypography.monoSm,
                overflow: TextOverflow.ellipsis,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
