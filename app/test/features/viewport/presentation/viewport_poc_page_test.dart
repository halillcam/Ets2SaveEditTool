import 'package:ets2_save_editor/core/constants/app_strings.dart';
import 'package:ets2_save_editor/core/theme/app_theme.dart';
import 'package:ets2_save_editor/features/viewport/cubit/viewport_cubit.dart';
import 'package:ets2_save_editor/features/viewport/data/viewport_repository.dart';
import 'package:ets2_save_editor/features/viewport/presentation/pages/viewport_poc_page.dart';
import 'package:ets2_save_editor/features/viewport/presentation/widgets/viewport_gesture_layer.dart';
import 'package:ets2_save_editor/features/viewport/presentation/widgets/viewport_texture_view.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter_bloc/flutter_bloc.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

class _MockViewportRepository extends Mock implements ViewportRepository {}

Widget _buildTestApp(ViewportCubit cubit) {
  return MaterialApp(
    theme: AppTheme.darkPoc(),
    home: BlocProvider.value(
      value: cubit,
      child: const ViewportPocPage(),
    ),
  );
}

void main() {
  late _MockViewportRepository repository;

  setUpAll(() {
    registerFallbackValue(ViewportCameraPreset.front);
    registerFallbackValue(ViewportCameraMode.exterior);
  });

  setUp(() {
    repository = _MockViewportRepository();
    when(() => repository.dispose()).thenAnswer((_) async {});
    when(() => repository.resize(
          width: any(named: 'width'),
          height: any(named: 'height'),
        )).thenAnswer((_) async {});
    when(() => repository.setCameraPreset(any())).thenAnswer((_) async {});
    when(() => repository.setCameraMode(any())).thenAnswer((_) async {});
    when(() => repository.setShowLocators(any())).thenAnswer((_) async {});
    when(() => repository.getProjectedSlotPins())
        .thenAnswer((_) async => const []);
    when(() => repository.tickAndGetMetrics()).thenAnswer(
      (_) async => const ViewportMetrics(
        fps: 60.0,
        frameTimeMs: 16.5,
        frameCount: 10,
        width: 800,
        height: 600,
        backendName: 'DX12',
        adapterName: 'Mock GPU',
      ),
    );
  });

  testWidgets(
      'renders texture view, metrics bar, camera toolbar, and camera hints when ready',
      (tester) async {
    when(() => repository.initialize(
          width: any(named: 'width'),
          height: any(named: 'height'),
        )).thenAnswer((_) async => 17);
    when(() => repository.resetCamera()).thenAnswer((_) async {});

    final cubit = ViewportCubit(
      repository: repository,
      frameInterval: const Duration(hours: 1),
    );

    await tester.pumpWidget(_buildTestApp(cubit));
    await tester.pumpAndSettle();

    expect(find.byType(ViewportTextureView), findsOneWidget);
    expect(find.text(AppStrings.viewportBadge), findsOneWidget);
    expect(find.text(AppStrings.formatTextureId(17)), findsOneWidget);
    expect(find.text(AppStrings.hintOrbit), findsOneWidget);
    expect(find.text(AppStrings.hintPan), findsOneWidget);
    expect(find.text(AppStrings.hintZoom), findsOneWidget);

    await tester.tap(find.text(AppStrings.actionResetCamera));
    await tester.pump();
    verify(() => repository.resetCamera()).called(1);

    await tester.tap(find.text(AppStrings.presetFront));
    await tester.pump();
    verify(() => repository.setCameraPreset(ViewportCameraPreset.front))
        .called(1);

    await tester.tap(find.text(AppStrings.modeExterior));
    await tester.pump();
    verify(() => repository.setCameraMode(ViewportCameraMode.interior))
        .called(1);

    await tester.tap(find.text(AppStrings.toggleLocators));
    await tester.pump();
    verify(() => repository.setShowLocators(true)).called(1);

    await cubit.close();
  });

  testWidgets('renders error view and allows retry when initialization fails',
      (tester) async {
    var attempts = 0;
    when(() => repository.initialize(
          width: any(named: 'width'),
          height: any(named: 'height'),
        )).thenAnswer((_) async {
      attempts += 1;
      if (attempts == 1) {
        throw StateError('No DX12 adapter');
      }
      return 3;
    });

    final cubit = ViewportCubit(
      repository: repository,
      frameInterval: const Duration(hours: 1),
    );

    await tester.pumpWidget(_buildTestApp(cubit));
    await tester.pumpAndSettle();

    expect(find.text(AppStrings.statusErrorTitle), findsOneWidget);
    expect(find.textContaining('No DX12 adapter'), findsOneWidget);

    await tester.tap(find.text(AppStrings.actionRetry));
    await tester.pumpAndSettle();

    expect(find.byType(ViewportTextureView), findsOneWidget);
    expect(attempts, 2);
    await cubit.close();
  });

  testWidgets('ViewportGestureLayer routes orbit, pan, and wheel zoom events',
      (tester) async {
    Offset? orbitDelta;
    Offset? panDelta;
    double? zoomDelta;

    await tester.pumpWidget(
      MaterialApp(
        home: ViewportGestureLayer(
          onOrbit: (dx, dy) => orbitDelta = Offset(dx, dy),
          onPan: (dx, dy) => panDelta = Offset(dx, dy),
          onZoom: (delta) => zoomDelta = delta,
          child: const SizedBox.expand(),
        ),
      ),
    );

    final center = tester.getCenter(find.byType(ViewportGestureLayer));

    final leftGesture = await tester.startGesture(
      center,
      kind: PointerDeviceKind.mouse,
      buttons: kPrimaryMouseButton,
    );
    await leftGesture.moveBy(const Offset(18, -9));
    await leftGesture.up();

    final rightGesture = await tester.startGesture(
      center,
      kind: PointerDeviceKind.mouse,
      buttons: kSecondaryMouseButton,
    );
    await rightGesture.moveBy(const Offset(-7, 11));
    await rightGesture.up();

    tester.binding.handlePointerEvent(
      PointerScrollEvent(
        position: center,
        scrollDelta: const Offset(0, -120),
      ),
    );
    await tester.pump();

    expect(orbitDelta, const Offset(18, -9));
    expect(panDelta, const Offset(-7, 11));
    expect(zoomDelta, -120);
  });
}
