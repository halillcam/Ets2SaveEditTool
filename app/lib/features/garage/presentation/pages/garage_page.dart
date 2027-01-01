import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';

import '../../../../core/constants/app_colors.dart';
import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../profile/cubit/profile_cubit.dart';
import '../../../profile/cubit/profile_state.dart';
import '../../../shell/presentation/widgets/app_top_bar.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';
import '../../cubit/garage_cubit.dart';
import '../../cubit/garage_state.dart';
import '../../data/garage_models.dart';
import '../widgets/garage_summary_panel.dart';
import '../widgets/garage_vehicle_card.dart';
import '../widgets/vehicle_helpers.dart';

/// Screen 3 — Garage Fleet (Trucks & Trailers tabs, search, hybrid filter).
class GaragePage extends StatefulWidget {
  const GaragePage({
    super.key,
    required this.onEditIn3D,
    required this.onGoToProfiles,
  });

  final ValueChanged<VehicleSummary> onEditIn3D;
  final VoidCallback onGoToProfiles;

  @override
  State<GaragePage> createState() => _GaragePageState();
}

class _GaragePageState extends State<GaragePage> {
  bool _showTrailers = false;
  bool _hybridOnly = false;
  String _searchQuery = '';
  final TextEditingController _searchController = TextEditingController();

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  List<VehicleSummary> _filterVehicles(List<VehicleSummary> source) {
    final query = _searchQuery.trim().toLowerCase();
    return source.where((vehicle) {
      if (_hybridOnly && !VehicleDisplayHelper.hasHybridParts(vehicle)) {
        return false;
      }
      if (query.isEmpty) {
        return true;
      }
      final title = VehicleDisplayHelper.displayTitle(vehicle).toLowerCase();
      final sub = VehicleDisplayHelper.subtitle(vehicle).toLowerCase();
      return title.contains(query) ||
          sub.contains(query) ||
          vehicle.unitId.toLowerCase().contains(query);
    }).toList(growable: false);
  }

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        AppTopBar(
          sectionTitle: AppStrings.screenGarageTitle,
          trailing: BlocBuilder<ProfileCubit, ProfileState>(
            buildWhen: (prev, curr) =>
                prev.selectedProfile != curr.selectedProfile ||
                prev.selectedSlot != curr.selectedSlot,
            builder: (_, profileState) {
              final profile = profileState.selectedProfile?.displayName;
              final slot = profileState.selectedSlot?.displayName;
              final label = (profile != null && slot != null)
                  ? '$profile · $slot'
                  : AppStrings.runtimeBadge;
              return CadBadge(
                label: label,
                tone: CadBadgeTone.neutral,
                monospace: true,
              );
            },
          ),
        ),
        Expanded(
          child: BlocBuilder<GarageCubit, GarageState>(
            builder: (context, state) {
              if (state.status == GarageStatus.loading) {
                return const Center(
                  child: CircularProgressIndicator(
                    strokeWidth: AppSizes.loadingStrokeWidth,
                    color: AppColors.primaryContainer,
                  ),
                );
              }
              if (!state.hasOpenSession) {
                return _EmptyGarageState(
                  errorMessage: state.errorMessage,
                  onGoToProfiles: widget.onGoToProfiles,
                );
              }

              final baseList = _showTrailers ? state.trailers : state.trucks;
              final filtered = _filterVehicles(baseList);
              final cubit = context.read<GarageCubit>();

              return Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Expanded(
                    child: Padding(
                      padding: AppPadding.page,
                      child: Column(
                        children: [
                          _GarageToolbar(
                            truckCount: state.trucks.length,
                            trailerCount: state.trailers.length,
                            showTrailers: _showTrailers,
                            hybridOnly: _hybridOnly,
                            searchController: _searchController,
                            onSelectTab: (trailers) {
                              setState(() => _showTrailers = trailers);
                            },
                            onSearchChanged: (value) {
                              setState(() => _searchQuery = value);
                            },
                            onToggleHybrid: () {
                              setState(() => _hybridOnly = !_hybridOnly);
                            },
                          ),
                          const SizedBox(height: AppSpacing.lg),
                          Expanded(
                            child: filtered.isEmpty
                                ? const Center(
                                    child: Text(
                                      AppStrings.garageNoMatches,
                                      style: AppTypography.bodySm,
                                    ),
                                  )
                                : GridView.builder(
                                    gridDelegate:
                                        const SliverGridDelegateWithMaxCrossAxisExtent(
                                      maxCrossAxisExtent: 460,
                                      mainAxisSpacing: AppSpacing.lg,
                                      crossAxisSpacing: AppSpacing.lg,
                                      mainAxisExtent: 252,
                                    ),
                                    itemCount: filtered.length,
                                    itemBuilder: (context, index) {
                                      final vehicle = filtered[index];
                                      return GarageVehicleCard(
                                        vehicle: vehicle,
                                        selected:
                                            state.selectedVehicle?.unitId ==
                                            vehicle.unitId,
                                        onSelect: () =>
                                            cubit.selectVehicle(vehicle),
                                        onEditIn3D: () {
                                          cubit.selectVehicle(vehicle);
                                          widget.onEditIn3D(vehicle);
                                        },
                                      );
                                    },
                                  ),
                          ),
                        ],
                      ),
                    ),
                  ),
                  GarageSummaryPanel(
                    vehicle: state.selectedVehicle,
                    onOpenInEditor: () {
                      final selected = state.selectedVehicle;
                      if (selected != null) {
                        widget.onEditIn3D(selected);
                      }
                    },
                  ),
                ],
              );
            },
          ),
        ),
      ],
    );
  }
}

class _GarageToolbar extends StatelessWidget {
  const _GarageToolbar({
    required this.truckCount,
    required this.trailerCount,
    required this.showTrailers,
    required this.hybridOnly,
    required this.searchController,
    required this.onSelectTab,
    required this.onSearchChanged,
    required this.onToggleHybrid,
  });

  final int truckCount;
  final int trailerCount;
  final bool showTrailers;
  final bool hybridOnly;
  final TextEditingController searchController;
  final ValueChanged<bool> onSelectTab;
  final ValueChanged<String> onSearchChanged;
  final VoidCallback onToggleHybrid;

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        Container(
          padding: AppPadding.xs,
          decoration: BoxDecoration(
            color: AppColors.surfaceContainerLowest,
            borderRadius: BorderRadius.circular(AppSizes.radiusDefault),
            border: Border.all(
              color: AppColors.outlineVariant,
              width: AppSizes.borderWidth,
            ),
          ),
          child: Row(
            children: [
              _SegmentedTab(
                icon: Icons.local_shipping,
                label: AppStrings.formatTabCount(
                  AppStrings.garageTabTrucks,
                  truckCount,
                ),
                selected: !showTrailers,
                onTap: () => onSelectTab(false),
              ),
              const SizedBox(width: AppSpacing.xs),
              _SegmentedTab(
                icon: Icons.rv_hookup,
                label: AppStrings.formatTabCount(
                  AppStrings.garageTabTrailers,
                  trailerCount,
                ),
                selected: showTrailers,
                onTap: () => onSelectTab(true),
              ),
            ],
          ),
        ),
        const Spacer(),
        ConstrainedBox(
          constraints: const BoxConstraints(
            maxWidth: AppSizes.searchFieldMaxWidth,
          ),
          child: TextField(
            controller: searchController,
            style: AppTypography.bodyMd,
            decoration: cadInputDecoration(
              hintText: AppStrings.garageSearchHint,
              prefixIcon: Icons.search,
              dense: true,
            ),
            onChanged: onSearchChanged,
          ),
        ),
        const SizedBox(width: AppSpacing.sm),
        CadSecondaryButton(
          label: AppStrings.garageHybridOnly,
          icon: Icons.filter_list,
          active: hybridOnly,
          padding: AppPadding.buttonCompact,
          onPressed: onToggleHybrid,
        ),
      ],
    );
  }
}

class _SegmentedTab extends StatelessWidget {
  const _SegmentedTab({
    required this.icon,
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final IconData icon;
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
          padding: AppPadding.buttonCompact,
          child: Row(
            children: [
              Icon(
                icon,
                size: AppSizes.iconSm,
                color: selected
                    ? AppColors.primaryContainer
                    : AppColors.onSurfaceVariant,
              ),
              const SizedBox(width: AppSpacing.xs),
              Text(
                label,
                style: AppTypography.labelLg.copyWith(
                  color: selected
                      ? AppColors.onSurface
                      : AppColors.onSurfaceVariant,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _EmptyGarageState extends StatelessWidget {
  const _EmptyGarageState({
    this.errorMessage,
    required this.onGoToProfiles,
  });

  final String? errorMessage;
  final VoidCallback onGoToProfiles;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: AppSizes.statusMaxWidth),
        child: CadCard(
          padding: AppPadding.xl,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Icon(
                Icons.local_shipping_outlined,
                size: AppSizes.iconXl,
                color: AppColors.outline,
              ),
              const SizedBox(height: AppSpacing.md),
              const Text(
                AppStrings.garageNoSessionTitle,
                style: AppTypography.headlineMd,
              ),
              const SizedBox(height: AppSpacing.xs),
              Text(
                errorMessage ?? AppStrings.garageNoSessionBody,
                style: AppTypography.bodySm,
                textAlign: TextAlign.center,
              ),
              const SizedBox(height: AppSpacing.lg),
              CadPrimaryButton(
                label: AppStrings.garageGoToProfiles,
                trailingIcon: Icons.arrow_forward,
                onPressed: onGoToProfiles,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
