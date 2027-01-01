import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';

import '../../../catalog/cubit/catalog_cubit.dart';
import '../../../catalog/cubit/catalog_state.dart';
import '../../../editor/cubit/editor_cubit.dart';
import '../../../editor/presentation/pages/editor_page.dart';
import '../../../garage/cubit/garage_cubit.dart';
import '../../../garage/data/garage_models.dart';
import '../../../garage/presentation/pages/garage_page.dart';
import '../../../profile/cubit/profile_cubit.dart';
import '../../../profile/data/profile_models.dart';
import '../../../profile/presentation/pages/profiles_page.dart';
import '../../../setup/cubit/setup_cubit.dart';
import '../../../setup/presentation/pages/setup_page.dart';
import '../../../viewport/cubit/viewport_cubit.dart';
import '../../../viewport/cubit/viewport_state.dart';
import '../../cubit/app_shell_cubit.dart';
import '../../cubit/app_shell_state.dart';
import '../widgets/app_nav_rail.dart';

/// Root desktop shell combining the 64px left navigation rail and all four screens.
class AppShellPage extends StatefulWidget {
  const AppShellPage({super.key});

  @override
  State<AppShellPage> createState() => _AppShellPageState();
}

class _AppShellPageState extends State<AppShellPage> {
  ({String gameSiiPath, String vehicleUnitId})? _pendingViewportLoad;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) {
        return;
      }
      context.read<SetupCubit>().detectInstallation();
      context.read<ProfileCubit>().loadProfiles();
    });
  }

  void _handleSelectSection(AppSection section) {
    final shellCubit = context.read<AppShellCubit>();
    shellCubit.selectSection(section);
    context.read<ViewportCubit>().setFrameLoopEnabled(
          section == AppSection.editor,
        );
  }

  void _handleContinueToProfiles() {
    final profileCubit = context.read<ProfileCubit>();
    if (profileCubit.state.profiles.isEmpty) {
      unawaited(profileCubit.loadProfiles());
    }
    _handleSelectSection(AppSection.profiles);
  }

  void _handleOpenSaveSlot(SaveSlotInfo slot) {
    unawaited(context.read<GarageCubit>().openSave(slot.gameSiiPath));
    _handleSelectSection(AppSection.garage);
  }

  void _handleEditIn3D(VehicleSummary vehicle) {
    final garageState = context.read<GarageCubit>().state;
    final session = garageState.session;
    if (session != null) {
      context.read<EditorCubit>().attachVehicle(
            sessionId: session.sessionId,
            vehicle: vehicle,
          );
      _pendingViewportLoad = (
        gameSiiPath: session.gameSiiPath,
        vehicleUnitId: vehicle.unitId,
      );
    }

    final catalogCubit = context.read<CatalogCubit>();
    if (catalogCubit.state.status == CatalogStatus.initial) {
      unawaited(catalogCubit.initialize());
    }

    _handleSelectSection(AppSection.editor);
    _flushPendingViewportLoad(context.read<ViewportCubit>().state);
  }

  void _flushPendingViewportLoad(ViewportState viewportState) {
    final pending = _pendingViewportLoad;
    if (pending == null || viewportState.status != ViewportStatus.ready) {
      return;
    }
    _pendingViewportLoad = null;
    final setupState = context.read<SetupCubit>().state;
    unawaited(
      context.read<ViewportCubit>().loadVehicleFromSave(
            gameSiiPath: pending.gameSiiPath,
            vehicleUnitId: pending.vehicleUnitId,
            ets2Dir: setupState.installation?.installDir,
            modsDir: setupState.modsDir,
          ),
    );
  }

  void _handleRefreshActiveSection() {
    final active = context.read<AppShellCubit>().state.activeSection;
    switch (active) {
      case AppSection.setup:
        unawaited(context.read<SetupCubit>().detectInstallation());
      case AppSection.profiles:
        final docs = context.read<ProfileCubit>().state.docsDir;
        unawaited(context.read<ProfileCubit>().loadProfiles(docsDir: docs));
      case AppSection.garage:
        final savePath = context.read<GarageCubit>().state.session?.gameSiiPath;
        if (savePath != null) {
          unawaited(context.read<GarageCubit>().openSave(savePath));
        }
      case AppSection.editor:
        final vp = context.read<ViewportCubit>();
        unawaited(vp.refreshSceneStats());
        unawaited(vp.refreshSlotPins());
    }
  }

  @override
  Widget build(BuildContext context) {
    return BlocListener<ViewportCubit, ViewportState>(
      listenWhen: (prev, curr) =>
          prev.status != curr.status && curr.status == ViewportStatus.ready,
      listener: (_, state) => _flushPendingViewportLoad(state),
      child: Scaffold(
        body: BlocBuilder<AppShellCubit, AppShellState>(
          builder: (context, shellState) {
            final index = shellState.activeSection.index;
            return Row(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                AppNavRail(
                  activeSection: shellState.activeSection,
                  onSelectSection: _handleSelectSection,
                  onRefresh: _handleRefreshActiveSection,
                ),
                Expanded(
                  child: IndexedStack(
                    index: index,
                    children: [
                      SetupPage(
                        onContinueToProfiles: _handleContinueToProfiles,
                      ),
                      ProfilesPage(
                        onOpenSaveSlot: _handleOpenSaveSlot,
                      ),
                      GaragePage(
                        onEditIn3D: _handleEditIn3D,
                        onGoToProfiles: () =>
                            _handleSelectSection(AppSection.profiles),
                      ),
                      if (shellState.editorHasBeenOpened)
                        const EditorPage()
                      else
                        const SizedBox.shrink(),
                    ],
                  ),
                ),
              ],
            );
          },
        ),
      ),
    );
  }
}
