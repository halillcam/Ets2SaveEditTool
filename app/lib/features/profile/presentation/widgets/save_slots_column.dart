import 'package:flutter/material.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';
import '../../data/profile_models.dart';

/// Center column listing save slots with ScsC/Plain/BSII format badges and Open Save CTA.
class SaveSlotsColumn extends StatelessWidget {
  const SaveSlotsColumn({
    super.key,
    required this.profile,
    required this.slots,
    required this.selectedSlot,
    required this.isLoading,
    required this.onSelectSlot,
    required this.onOpenSave,
  });

  final ProfileInfo? profile;
  final List<SaveSlotInfo> slots;
  final SaveSlotInfo? selectedSlot;
  final bool isLoading;
  final ValueChanged<SaveSlotInfo> onSelectSlot;
  final ValueChanged<SaveSlotInfo> onOpenSave;

  @override
  Widget build(BuildContext context) {
    final headerTitle = profile == null
        ? 'Save Slots'
        : 'Save Slots · ${profile!.displayName}';

    return Container(
      padding: AppPadding.lg,
      decoration: const BoxDecoration(
        color: AppColors.surface,
        border: Border(
          right: BorderSide(
            color: AppColors.outlineVariant,
            width: AppSizes.borderWidth,
          ),
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      headerTitle,
                      style: AppTypography.headlineMd,
                      overflow: TextOverflow.ellipsis,
                    ),
                    const SizedBox(height: AppSpacing.xxs),
                    const Text(
                      AppStrings.profilesSlotsSubtitle,
                      style: AppTypography.bodySm,
                    ),
                  ],
                ),
              ),
              Text(
                AppStrings.formatSlotCount(slots.length),
                style: AppTypography.monoSm,
              ),
            ],
          ),
          const SizedBox(height: AppSpacing.lg),
          Expanded(
            child: profile == null
                ? const Center(
                    child: Text(
                      AppStrings.profilesSelectProfileFirst,
                      style: AppTypography.bodySm,
                    ),
                  )
                : isLoading
                    ? const Center(
                        child: CircularProgressIndicator(
                          strokeWidth: AppSizes.loadingStrokeWidth,
                          color: AppColors.primaryContainer,
                        ),
                      )
                    : slots.isEmpty
                        ? const Center(
                            child: Text(
                              AppStrings.profilesNoSlots,
                              style: AppTypography.bodySm,
                            ),
                          )
                        : ListView.separated(
                            itemCount: slots.length,
                            separatorBuilder: (_, _) =>
                                const SizedBox(height: AppSpacing.md),
                            itemBuilder: (context, index) {
                              final slot = slots[index];
                              return _SaveSlotCard(
                                slot: slot,
                                selected: selectedSlot?.slotId == slot.slotId,
                                onSelect: () => onSelectSlot(slot),
                                onOpen: () => onOpenSave(slot),
                              );
                            },
                          ),
          ),
        ],
      ),
    );
  }
}

class _SaveSlotCard extends StatelessWidget {
  const _SaveSlotCard({
    required this.slot,
    required this.selected,
    required this.onSelect,
    required this.onOpen,
  });

  final SaveSlotInfo slot;
  final bool selected;
  final VoidCallback onSelect;
  final VoidCallback onOpen;

  CadBadgeTone _formatTone(String fmt) {
    final lower = fmt.toLowerCase();
    if (lower.contains('scsc')) {
      return CadBadgeTone.cyan;
    }
    if (lower.contains('bsii')) {
      return CadBadgeTone.warning;
    }
    return CadBadgeTone.neutral;
  }

  @override
  Widget build(BuildContext context) {
    return Material(
      color: selected
          ? AppColors.surfaceContainerHigh
          : AppColors.surfaceContainer,
      borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
      child: InkWell(
        onTap: onSelect,
        borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
        hoverColor: AppColors.surfaceContainerHighest,
        child: Container(
          padding: AppPadding.lg,
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
            border: Border.all(
              color: selected
                  ? AppColors.primaryContainer
                  : AppColors.outlineVariant,
              width: AppSizes.borderWidth,
            ),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Flexible(
                              child: Text(
                                slot.displayName,
                                style: AppTypography.titleMd,
                                overflow: TextOverflow.ellipsis,
                              ),
                            ),
                            const SizedBox(width: AppSpacing.sm),
                            CadBadge(
                              label: slot.gameSiiFormat,
                              tone: _formatTone(slot.gameSiiFormat),
                              monospace: true,
                              padding: AppPadding.chipTight,
                            ),
                          ],
                        ),
                        const SizedBox(height: AppSpacing.xs),
                        Text(
                          '${AppStrings.formatUnixTime(slot.savedAtUnixSecs)} · ${AppStrings.formatBytes(slot.gameSiiSizeBytes)}',
                          style: AppTypography.monoSm,
                        ),
                      ],
                    ),
                  ),
                  Text(
                    AppStrings.formatCurrency(slot.moneyAccount),
                    style: AppTypography.monoMd.copyWith(
                      color: selected ? AppColors.success : AppColors.onSurface,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ],
              ),
              const SizedBox(height: AppSpacing.md),
              const Divider(),
              const SizedBox(height: AppSpacing.sm),
              Row(
                children: [
                  Expanded(
                    child: Text(
                      '${slot.slotKind} · ${slot.slotId}',
                      style: AppTypography.monoSm,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  if (selected)
                    CadPrimaryButton(
                      label: AppStrings.profilesOpenSave,
                      trailingIcon: Icons.arrow_forward,
                      padding: AppPadding.buttonCompact,
                      onPressed: onOpen,
                    )
                  else
                    CadSecondaryButton(
                      label: AppStrings.profilesOpenSave,
                      padding: AppPadding.buttonCompact,
                      onPressed: onOpen,
                    ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}
