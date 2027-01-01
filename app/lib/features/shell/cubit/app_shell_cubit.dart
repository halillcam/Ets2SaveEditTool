import 'package:flutter_bloc/flutter_bloc.dart';

import 'app_shell_state.dart';

/// Controls top-level desktop navigation across the four approved CAD Studio screens.
class AppShellCubit extends Cubit<AppShellState> {
  AppShellCubit({AppSection initialSection = AppSection.setup})
      : super(
          AppShellState(
            activeSection: initialSection,
            editorHasBeenOpened: initialSection == AppSection.editor,
          ),
        );

  /// Switches the active section in the left navigation rail.
  void selectSection(AppSection section) {
    if (section == state.activeSection) {
      return;
    }
    emit(
      state.copyWith(
        activeSection: section,
        editorHasBeenOpened:
            state.editorHasBeenOpened || section == AppSection.editor,
      ),
    );
  }
}
