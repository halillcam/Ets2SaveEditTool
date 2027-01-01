import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../garage/data/garage_models.dart';
import '../../../garage/presentation/widgets/vehicle_helpers.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';

/// Left 280px panel listing mounted slot groups, stacked duplicates (2x b_grill, etc.),
/// expandable `slot_0..N` hookup chains, and tint/remove actions.
class MountedSlotsTree extends StatefulWidget {
  const MountedSlotsTree({
    super.key,
    required this.vehicle,
    required this.selectedSlotCategory,
    required this.selectedAccessoryId,
    required this.editingHookupUnitId,
    required this.onSelectSlot,
    required this.onSelectAccessory,
    required this.onEditHookups,
    required this.onTintAccessory,
    required this.onRemoveAccessory,
  });

  final VehicleSummary? vehicle;
  final String? selectedSlotCategory;
  final String? selectedAccessoryId;
  final String? editingHookupUnitId;
  final ValueChanged<String> onSelectSlot;
  final ValueChanged<AccessorySummary> onSelectAccessory;
  final ValueChanged<AccessorySummary> onEditHookups;
  final ValueChanged<AccessorySummary> onTintAccessory;
  final ValueChanged<AccessorySummary> onRemoveAccessory;

  @override
  State<MountedSlotsTree> createState() => _MountedSlotsTreeState();
}

class _MountedSlotsTreeState extends State<MountedSlotsTree> {
  final Set<String> _expandedSlots = {};
  String? _lastAutoExpandedSlot;

  Map<String, List<AccessorySummary>> _groupBySlot(VehicleSummary vehicle) {
    final map = <String, List<AccessorySummary>>{};
    for (final acc in vehicle.accessories) {
      if (acc.unitType == 'vehicle_paint_job_accessory' ||
          acc.slotCategory == 'paint_job') {
        continue;
      }
      final key = acc.slotCategory.toLowerCase();
      map.putIfAbsent(key, () => []).add(acc);
    }
    return map;
  }

  @override
  Widget build(BuildContext context) {
    final vehicle = widget.vehicle;
    final selectedSlot = widget.selectedSlotCategory?.toLowerCase();
    if (selectedSlot != null && selectedSlot != _lastAutoExpandedSlot) {
      _lastAutoExpandedSlot = selectedSlot;
      _expandedSlots.add(selectedSlot);
    }

    final groups = vehicle == null
        ? const <String, List<AccessorySummary>>{}
        : _groupBySlot(vehicle);
    final entries = groups.entries.toList(growable: false)
      ..sort((a, b) {
        final stackCmp = b.value.length.compareTo(a.value.length);
        if (stackCmp != 0 && (a.value.length > 1 || b.value.length > 1)) {
          return stackCmp;
        }
        return a.key.compareTo(b.key);
      });
    final totalParts = vehicle?.accessories.length ?? 0;

    return Container(
      width: AppSizes.editorLeftPanelWidth,
      decoration: const BoxDecoration(
        color: AppColors.surfaceContainerLow,
        border: Border(
          right: BorderSide(
            color: AppColors.outlineVariant,
            width: AppSizes.borderWidth,
          ),
        ),
      ),
      child: Column(
        children: [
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
            child: Row(
              children: [
                const Expanded(
                  child: Text(
                    AppStrings.editorTreeTitle,
                    style: AppTypography.titleSm,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                Text(
                  AppStrings.formatPartsCount(totalParts),
                  style: AppTypography.monoSm,
                ),
              ],
            ),
          ),
          Expanded(
            child: vehicle == null
                ? const Center(
                    child: Padding(
                      padding: AppPadding.lg,
                      child: Text(
                        AppStrings.editorNoParts,
                        style: AppTypography.bodySm,
                        textAlign: TextAlign.center,
                      ),
                    ),
                  )
                : ListView.separated(
                    padding: AppPadding.sm,
                    itemCount: entries.length,
                    separatorBuilder: (_, _) =>
                        const SizedBox(height: AppSpacing.xs),
                    itemBuilder: (context, index) {
                      final entry = entries[index];
                      final slotKey = entry.key;
                      final items = entry.value;
                      final isSelected = selectedSlot == slotKey;
                      final isExpanded = _expandedSlots.contains(slotKey);

                      return _SlotGroupCard(
                        key: ValueKey('tree_slot_$slotKey'),
                        slotCategory: slotKey,
                        items: items,
                        selected: isSelected,
                        expanded: isExpanded,
                        selectedAccessoryId: widget.selectedAccessoryId,
                        editingHookupUnitId: widget.editingHookupUnitId,
                        onToggleExpand: () {
                          setState(() {
                            if (isExpanded) {
                              _expandedSlots.remove(slotKey);
                            } else {
                              _expandedSlots.add(slotKey);
                            }
                          });
                          widget.onSelectSlot(slotKey);
                        },
                        onSelectAccessory: widget.onSelectAccessory,
                        onEditHookups: widget.onEditHookups,
                        onTintAccessory: widget.onTintAccessory,
                        onRemoveAccessory: widget.onRemoveAccessory,
                      );
                    },
                  ),
          ),
        ],
      ),
    );
  }
}

class _SlotGroupCard extends StatelessWidget {
  const _SlotGroupCard({
    super.key,
    required this.slotCategory,
    required this.items,
    required this.selected,
    required this.expanded,
    required this.selectedAccessoryId,
    required this.editingHookupUnitId,
    required this.onToggleExpand,
    required this.onSelectAccessory,
    required this.onEditHookups,
    required this.onTintAccessory,
    required this.onRemoveAccessory,
  });

  final String slotCategory;
  final List<AccessorySummary> items;
  final bool selected;
  final bool expanded;
  final String? selectedAccessoryId;
  final String? editingHookupUnitId;
  final VoidCallback onToggleExpand;
  final ValueChanged<AccessorySummary> onSelectAccessory;
  final ValueChanged<AccessorySummary> onEditHookups;
  final ValueChanged<AccessorySummary> onTintAccessory;
  final ValueChanged<AccessorySummary> onRemoveAccessory;

  @override
  Widget build(BuildContext context) {
    final isStacked = items.length > 1;
    final hasHookups = items.any((a) => a.slots.isNotEmpty);
    final single = items.length == 1 ? items.first : null;

    return Container(
      decoration: BoxDecoration(
        color: AppColors.surfaceContainer,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        border: Border.all(
          color: selected ? AppColors.tertiary : AppColors.outlineVariant,
          width: AppSizes.borderWidth,
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          InkWell(
            onTap: onToggleExpand,
            borderRadius: BorderRadius.circular(AppSizes.radiusSm),
            child: Padding(
              padding: AppPadding.sm,
              child: Row(
                children: [
                  Icon(
                    expanded ? Icons.expand_more : Icons.chevron_right,
                    size: AppSizes.iconSm,
                    color: selected
                        ? AppColors.tertiary
                        : AppColors.onSurfaceVariant,
                  ),
                  const SizedBox(width: AppSpacing.xs),
                  Expanded(
                    child: Text(
                      slotCategory,
                      style: AppTypography.monoMd,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  if (isStacked) ...[
                    CadBadge(
                      label: '${items.length}x',
                      tone: CadBadgeTone.cyan,
                      monospace: true,
                      padding: AppPadding.chipTight,
                    ),
                    const SizedBox(width: AppSpacing.xs),
                  ] else if (hasHookups) ...[
                    const CadBadge(
                      label: 'slots',
                      tone: CadBadgeTone.neutral,
                      monospace: true,
                      padding: AppPadding.chipTight,
                    ),
                    const SizedBox(width: AppSpacing.xs),
                  ] else if (single != null) ...[
                    Flexible(
                      child: Text(
                        VehicleDisplayHelper.leafName(single.dataPath),
                        style: AppTypography.monoSm,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ],
                  if (single != null && !single.isInterior && isStacked)
                    _TinyActionIcon(
                      icon: Icons.palette_outlined,
                      tooltip: 'Tint accessory',
                      onTap: () => onTintAccessory(single),
                    ),
                ],
              ),
            ),
          ),
          if (expanded)
            Padding(
              padding: AppPadding.treeGroupBody,
              child: Container(
                padding: AppPadding.treeIndent,
                decoration: const BoxDecoration(
                  border: Border(
                    left: BorderSide(
                      color: AppColors.outlineVariant,
                      width: AppSizes.borderWidth,
                    ),
                  ),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    for (var i = 0; i < items.length; i++)
                      _AccessoryTreeItem(
                        accessory: items[i],
                        index: i,
                        isStacked: isStacked,
                        selected: selectedAccessoryId == items[i].unitId,
                        isEditingHookups: editingHookupUnitId == items[i].unitId,
                        onSelect: () => onSelectAccessory(items[i]),
                        onEditHookups: () => onEditHookups(items[i]),
                        onTint: () => onTintAccessory(items[i]),
                        onRemove: () => onRemoveAccessory(items[i]),
                      ),
                  ],
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class _AccessoryTreeItem extends StatelessWidget {
  const _AccessoryTreeItem({
    required this.accessory,
    required this.index,
    required this.isStacked,
    required this.selected,
    required this.isEditingHookups,
    required this.onSelect,
    required this.onEditHookups,
    required this.onTint,
    required this.onRemove,
  });

  final AccessorySummary accessory;
  final int index;
  final bool isStacked;
  final bool selected;
  final bool isEditingHookups;
  final VoidCallback onSelect;
  final VoidCallback onEditHookups;
  final VoidCallback onTint;
  final VoidCallback onRemove;

  bool get _isCoreSlot =>
      accessory.slotCategory == 'chassis' ||
      accessory.slotCategory == 'cabin' ||
      accessory.slotCategory == 'body' ||
      accessory.slotCategory == 'engine' ||
      accessory.slotCategory == 'transmission';

  @override
  Widget build(BuildContext context) {
    final label = isStacked
        ? '${VehicleDisplayHelper.leafName(accessory.dataPath)} #${index + 1}'
        : VehicleDisplayHelper.leafName(accessory.dataPath);

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        InkWell(
          onTap: onSelect,
          borderRadius: BorderRadius.circular(AppSizes.radiusSm),
          child: Padding(
            padding: AppPadding.verticalXxs,
            child: Row(
              children: [
                if (accessory.paintColor != null) ...[
                  Container(
                    width: AppSizes.statusDotSize,
                    height: AppSizes.statusDotSize,
                    decoration: BoxDecoration(
                      color: VehicleDisplayHelper.rgbToColor(
                        accessory.paintColor!,
                      ),
                      shape: BoxShape.circle,
                    ),
                  ),
                  const SizedBox(width: AppSpacing.xs),
                ],
                Expanded(
                  child: Text(
                    label,
                    style: AppTypography.monoSm.copyWith(
                      color: selected
                          ? AppColors.primaryContainer
                          : AppColors.onSurface,
                    ),
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                if (!_isCoreSlot)
                  _TinyActionIcon(
                    key: ValueKey('edit_hookups_${accessory.unitId}'),
                    icon: Icons.hub_outlined,
                    tooltip: AppStrings.editorEditHookups,
                    hoverColor: isEditingHookups
                        ? AppColors.primaryContainer
                        : AppColors.tertiary,
                    onTap: onEditHookups,
                  ),
                _TinyActionIcon(
                  icon: Icons.palette_outlined,
                  tooltip: 'Tint part',
                  onTap: onTint,
                ),
                if (!_isCoreSlot)
                  _TinyActionIcon(
                    icon: Icons.close,
                    tooltip: 'Remove part',
                    hoverColor: AppColors.error,
                    onTap: onRemove,
                  ),
              ],
            ),
          ),
        ),
        if (accessory.slots.isNotEmpty)
          Padding(
            padding: AppPadding.hookupList,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                for (final hook in accessory.slots)
                  Padding(
                    padding: AppPadding.verticalXxs,
                    child: Row(
                      children: [
                        Container(
                          width: AppSizes.statusDotSmall,
                          height: AppSizes.statusDotSmall,
                          decoration: const BoxDecoration(
                            color: AppColors.tertiaryContainer,
                            shape: BoxShape.circle,
                          ),
                        ),
                        const SizedBox(width: AppSpacing.xs),
                        Expanded(
                          child: Text(
                            '${hook.slotName} -> ${hook.slotHookup.replaceAll('.addon_hookup', '')}',
                            style: AppTypography.monoXs.copyWith(
                              color: AppColors.onSurfaceVariant,
                            ),
                            overflow: TextOverflow.ellipsis,
                          ),
                        ),
                      ],
                    ),
                  ),
              ],
            ),
          ),
      ],
    );
  }
}

class _TinyActionIcon extends StatelessWidget {
  const _TinyActionIcon({
    super.key,
    required this.icon,
    required this.tooltip,
    required this.onTap,
    this.hoverColor,
  });

  final IconData icon;
  final String tooltip;
  final VoidCallback onTap;
  final Color? hoverColor;

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: tooltip,
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(AppSizes.radiusSm),
        child: Padding(
          padding: AppPadding.xxs,
          child: Icon(
            icon,
            size: AppSizes.iconXs,
            color: hoverColor ?? AppColors.onSurfaceVariant,
          ),
        ),
      ),
    );
  }
}
