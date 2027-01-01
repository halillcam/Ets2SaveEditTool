import 'package:equatable/equatable.dart';

/// Primary desktop sections shown in the persistent left navigation rail.
enum AppSection {
  setup,
  profiles,
  garage,
  editor,
}

/// Immutable navigation state owned by [AppShellCubit].
class AppShellState extends Equatable {
  const AppShellState({
    this.activeSection = AppSection.setup,
    this.editorHasBeenOpened = false,
  });

  final AppSection activeSection;
  final bool editorHasBeenOpened;

  AppShellState copyWith({
    AppSection? activeSection,
    bool? editorHasBeenOpened,
  }) {
    return AppShellState(
      activeSection: activeSection ?? this.activeSection,
      editorHasBeenOpened: editorHasBeenOpened ?? this.editorHasBeenOpened,
    );
  }

  @override
  List<Object?> get props => [activeSection, editorHasBeenOpened];
}
