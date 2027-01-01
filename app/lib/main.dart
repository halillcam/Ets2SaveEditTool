import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';

import 'bridge/frb_generated.dart';
import 'core/constants/app_strings.dart';
import 'core/theme/app_theme.dart';
import 'features/profile/data/bridge_profile_repository.dart';
import 'features/viewport/cubit/viewport_cubit.dart';
import 'features/viewport/data/bridge_viewport_repository.dart';
import 'features/viewport/presentation/pages/viewport_poc_page.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();

  final externalLibrary = Platform.isWindows
      ? ExternalLibrary.open('bridge_api.dll')
      : null;
  await RustLib.init(externalLibrary: externalLibrary);

  runApp(const Ets2SaveEditorApp());
}

/// Root widget hosting the Phase 0 technical viewport shell.
class Ets2SaveEditorApp extends StatelessWidget {
  const Ets2SaveEditorApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: AppStrings.appTitle,
      debugShowCheckedModeBanner: false,
      theme: AppTheme.darkPoc(),
      home: BlocProvider(
        create: (_) => ViewportCubit(
          repository: const BridgeViewportRepository(),
          profileRepository: const BridgeProfileRepository(),
        ),
        child: const ViewportPocPage(),
      ),
    );
  }
}
