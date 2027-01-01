import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';

import '../../../../core/constants/app_padding.dart';
import '../../../../core/constants/app_sizes.dart';
import '../../../../core/constants/app_spacing.dart';
import '../../../../core/constants/app_strings.dart';
import '../../../../core/theme/app_typography.dart';
import '../../../shell/presentation/widgets/app_top_bar.dart';
import '../../../shell/presentation/widgets/cad_primitives.dart';
import '../../cubit/setup_cubit.dart';
import '../../cubit/setup_state.dart';
import '../widgets/setup_cache_status_card.dart';
import '../widgets/setup_copyright_notice.dart';
import '../widgets/setup_paths_card.dart';

/// Screen 1 — Setup & Local Game Indexer.
class SetupPage extends StatefulWidget {
  const SetupPage({
    super.key,
    required this.onContinueToProfiles,
  });

  final VoidCallback onContinueToProfiles;

  @override
  State<SetupPage> createState() => _SetupPageState();
}

class _SetupPageState extends State<SetupPage> {
  final TextEditingController _installController = TextEditingController();
  final TextEditingController _modsController = TextEditingController();
  String? _syncedInstallDir;
  String? _syncedModsDir;

  @override
  void dispose() {
    _installController.dispose();
    _modsController.dispose();
    super.dispose();
  }

  void _syncControllers(SetupState state) {
    final installDir = state.installation?.installDir;
    if (installDir != null && installDir != _syncedInstallDir) {
      _syncedInstallDir = installDir;
      _installController.text = installDir;
    }
    final modsDir = state.modsDir ?? state.installation?.modsDir;
    if (modsDir != null && modsDir != _syncedModsDir) {
      _syncedModsDir = modsDir;
      _modsController.text = modsDir;
    }
  }

  @override
  Widget build(BuildContext context) {
    return Column(
      children: [
        const AppTopBar(
          sectionTitle: AppStrings.screenSetupTitle,
          trailing: CadBadge(
            label: AppStrings.runtimeBadge,
            tone: CadBadgeTone.success,
            leadingDot: true,
            monospace: true,
          ),
        ),
        Expanded(
          child: BlocConsumer<SetupCubit, SetupState>(
            listenWhen: (prev, curr) =>
                prev.installation != curr.installation ||
                prev.modsDir != curr.modsDir,
            listener: (_, state) => _syncControllers(state),
            builder: (context, state) {
              _syncControllers(state);
              final cubit = context.read<SetupCubit>();
              return SingleChildScrollView(
                padding: AppPadding.page,
                child: Center(
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(
                      maxWidth: AppSizes.setupMaxWidth,
                    ),
                    child: LayoutBuilder(
                      builder: (context, constraints) {
                        final leftColumn = Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            const Text(
                              AppStrings.setupHeading,
                              style: AppTypography.displayMd,
                            ),
                            const SizedBox(height: AppSpacing.xs),
                            const Text(
                              AppStrings.setupSubtitle,
                              style: AppTypography.bodyMd,
                            ),
                            const SizedBox(height: AppSpacing.lg),
                            SetupPathsCard(
                              state: state,
                              installController: _installController,
                              modsController: _modsController,
                              onAutoDetect: cubit.detectInstallation,
                              onApplyDirectory: () =>
                                  cubit.validateManualDirectory(
                                    path: _installController.text,
                                    modsDir: _modsController.text,
                                  ),
                            ),
                            const SizedBox(height: AppSpacing.lg),
                            const SetupCopyrightNotice(),
                          ],
                        );

                        final rightColumn = SetupCacheStatusCard(
                          state: state,
                          onStartIndexing: cubit.startIndexing,
                          onRebuildIndex: () =>
                              cubit.startIndexing(forceRebuild: true),
                          onCancelIndexing: cubit.cancelIndexing,
                          onContinue: widget.onContinueToProfiles,
                        );

                        if (constraints.maxWidth < 900) {
                          return Column(
                            children: [
                              leftColumn,
                              const SizedBox(height: AppSpacing.xl),
                              rightColumn,
                            ],
                          );
                        }
                        return Row(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Expanded(child: leftColumn),
                            const SizedBox(width: AppSpacing.xl),
                            Expanded(child: rightColumn),
                          ],
                        );
                      },
                    ),
                  ),
                ),
              );
            },
          ),
        ),
      ],
    );
  }
}
