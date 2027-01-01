import 'package:bloc_test/bloc_test.dart';
import 'package:ets2_save_editor/features/viewport/cubit/viewport_cubit.dart';
import 'package:ets2_save_editor/features/viewport/cubit/viewport_state.dart';
import 'package:ets2_save_editor/features/viewport/data/viewport_repository.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

class _MockViewportRepository extends Mock implements ViewportRepository {}

void main() {
  const sampleMetrics = ViewportMetrics(
    fps: 60.0,
    frameTimeMs: 16.6,
    frameCount: 120,
    width: 1280,
    height: 720,
    backendName: 'DX12',
    adapterName: 'Test GPU',
  );

  late _MockViewportRepository repository;

  setUp(() {
    repository = _MockViewportRepository();
    when(() => repository.dispose()).thenAnswer((_) async {});
    when(() => repository.tickAndGetMetrics())
        .thenAnswer((_) async => sampleMetrics);
  });

  group('ViewportCubit', () {
    blocTest<ViewportCubit, ViewportState>(
      'emits initializing then ready when initialize succeeds',
      setUp: () {
        when(() => repository.initialize(width: 1280, height: 720))
            .thenAnswer((_) async => 42);
      },
      build: () => ViewportCubit(
        repository: repository,
        frameInterval: const Duration(hours: 1),
      ),
      act: (cubit) => cubit.initialize(width: 1280, height: 720),
      expect: () => const [
        ViewportState(
          status: ViewportStatus.initializing,
          width: 1280,
          height: 720,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 42,
          width: 1280,
          height: 720,
        ),
      ],
      verify: (_) {
        verify(() => repository.initialize(width: 1280, height: 720)).called(1);
      },
    );

    blocTest<ViewportCubit, ViewportState>(
      'clamps viewport extents before initializing',
      setUp: () {
        when(() => repository.initialize(width: 64, height: 4096))
            .thenAnswer((_) async => 7);
      },
      build: () => ViewportCubit(
        repository: repository,
        frameInterval: const Duration(hours: 1),
      ),
      act: (cubit) => cubit.initialize(width: 10, height: 9999),
      expect: () => const [
        ViewportState(
          status: ViewportStatus.initializing,
          width: 64,
          height: 4096,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 7,
          width: 64,
          height: 4096,
        ),
      ],
    );

    blocTest<ViewportCubit, ViewportState>(
      'emits error when initialize throws',
      setUp: () {
        when(() => repository.initialize(width: 800, height: 600))
            .thenThrow(StateError('DX12 device unavailable'));
      },
      build: () => ViewportCubit(
        repository: repository,
        frameInterval: const Duration(hours: 1),
      ),
      act: (cubit) => cubit.initialize(width: 800, height: 600),
      expect: () => [
        const ViewportState(
          status: ViewportStatus.initializing,
          width: 800,
          height: 600,
        ),
        const ViewportState(
          status: ViewportStatus.error,
          width: 800,
          height: 600,
          errorMessage: 'Bad state: DX12 device unavailable',
        ),
      ],
    );

    blocTest<ViewportCubit, ViewportState>(
      'forwards resize only when dimensions change',
      setUp: () {
        when(() => repository.initialize(width: 800, height: 600))
            .thenAnswer((_) async => 1);
        when(() => repository.resize(width: 1024, height: 768))
            .thenAnswer((_) async {});
      },
      build: () => ViewportCubit(
        repository: repository,
        frameInterval: const Duration(hours: 1),
      ),
      act: (cubit) async {
        await cubit.initialize(width: 800, height: 600);
        await cubit.resize(width: 800, height: 600);
        await cubit.resize(width: 1024, height: 768);
      },
      expect: () => const [
        ViewportState(
          status: ViewportStatus.initializing,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 1,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 1,
          width: 1024,
          height: 768,
        ),
      ],
      verify: (_) {
        verify(() => repository.resize(width: 1024, height: 768)).called(1);
      },
    );

    blocTest<ViewportCubit, ViewportState>(
      'forwards orbit, pan, zoom, resetCamera, and tickFrame',
      setUp: () {
        when(() => repository.initialize(width: 800, height: 600))
            .thenAnswer((_) async => 9);
        when(() => repository.orbit(deltaX: 12, deltaY: -4))
            .thenAnswer((_) async {});
        when(() => repository.pan(deltaX: -5, deltaY: 3))
            .thenAnswer((_) async {});
        when(() => repository.zoom(scrollDelta: -120))
            .thenAnswer((_) async {});
        when(() => repository.resetCamera()).thenAnswer((_) async {});
      },
      build: () => ViewportCubit(
        repository: repository,
        frameInterval: const Duration(hours: 1),
      ),
      act: (cubit) async {
        await cubit.initialize(width: 800, height: 600);
        await cubit.orbit(deltaX: 12, deltaY: -4);
        await cubit.pan(deltaX: -5, deltaY: 3);
        await cubit.zoom(scrollDelta: -120);
        await cubit.resetCamera();
        await cubit.tickFrame();
      },
      expect: () => const [
        ViewportState(
          status: ViewportStatus.initializing,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 9,
          width: 800,
          height: 600,
        ),
        ViewportState(
          status: ViewportStatus.ready,
          textureId: 9,
          width: 800,
          height: 600,
          metrics: sampleMetrics,
        ),
      ],
      verify: (_) {
        verify(() => repository.orbit(deltaX: 12, deltaY: -4)).called(1);
        verify(() => repository.pan(deltaX: -5, deltaY: 3)).called(1);
        verify(() => repository.zoom(scrollDelta: -120)).called(1);
        verify(() => repository.resetCamera()).called(1);
        verify(() => repository.tickAndGetMetrics()).called(1);
      },
    );
  });
}
