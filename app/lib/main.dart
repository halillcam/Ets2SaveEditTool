import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';

import 'bridge/frb_generated.dart';
import 'core/constants/app_strings.dart';
import 'core/theme/app_theme.dart';
import 'features/catalog/cubit/catalog_cubit.dart';
import 'features/catalog/data/bridge_catalog_repository.dart';
import 'features/editor/cubit/editor_cubit.dart';
import 'features/garage/cubit/garage_cubit.dart';
import 'features/garage/data/bridge_save_repository.dart';
import 'features/profile/cubit/profile_cubit.dart';
import 'features/profile/data/bridge_profile_repository.dart';
import 'features/setup/cubit/setup_cubit.dart';
import 'features/setup/data/bridge_setup_repository.dart';
import 'features/shell/cubit/app_shell_cubit.dart';
import 'features/shell/presentation/pages/app_shell_page.dart';
import 'features/viewport/cubit/viewport_cubit.dart';
import 'features/viewport/data/bridge_viewport_repository.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();

  final externalLibrary = Platform.isWindows
      ? ExternalLibrary.open('bridge_api.dll')
      : null;
  await RustLib.init(externalLibrary: externalLibrary);

  runApp(const Ets2SaveEditorApp());
}

/// Root widget wiring the CAD Studio theme, Cubits, and 4-screen desktop shell.
class Ets2SaveEditorApp extends StatelessWidget {
  const Ets2SaveEditorApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MultiBlocProvider(
      providers: [
        BlocProvider(create: (_) => AppShellCubit()),
        BlocProvider(
          create: (_) => SetupCubit(repository: const BridgeSetupRepository()),
        ),
        BlocProvider(
          create: (_) =>
              ProfileCubit(repository: const BridgeProfileRepository()),
        ),
        BlocProvider(
          create: (_) => GarageCubit(repository: const BridgeSaveRepository()),
        ),
        BlocProvider(
          create: (_) =>
              CatalogCubit(repository: const BridgeCatalogRepository()),
        ),
        BlocProvider(
          create: (_) => EditorCubit(repository: const BridgeSaveRepository()),
        ),
        BlocProvider(
          create: (_) {
            final cubit = ViewportCubit(
              repository: const BridgeViewportRepository(),
            );
            cubit.setFrameLoopEnabled(false);
            return cubit;
          },
        ),
      ],
      child: MaterialApp(
        title: AppStrings.appTitle,
        debugShowCheckedModeBanner: false,
        theme: AppTheme.cadStudio(),
        home: const AppShellPage(),
      ),
    );
  }
}
