import 'dart:convert';
import 'dart:typed_data';

import 'package:ets2_save_editor/core/constants/app_strings.dart';
import 'package:ets2_save_editor/core/theme/app_theme.dart';
import 'package:ets2_save_editor/features/catalog/cubit/catalog_cubit.dart';
import 'package:ets2_save_editor/features/catalog/cubit/catalog_state.dart';
import 'package:ets2_save_editor/features/catalog/data/catalog_models.dart';
import 'package:ets2_save_editor/features/catalog/data/catalog_repository.dart';
import 'package:ets2_save_editor/features/editor/presentation/widgets/catalog_icon_thumbnail.dart';
import 'package:ets2_save_editor/features/editor/presentation/widgets/catalog_parts_tab.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

class _MockCatalogRepository extends Mock implements CatalogRepository {}

void main() {
  // Valid 1x1 transparent PNG.
  final tinyPng = base64Decode(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==',
  );

  group('AppStrings.formatCatalogName', () {
    test('cleans raw @@...@@ ETS2 localization tokens into readable names', () {
      expect(
        AppStrings.formatCatalogName('@@bumper_low_led@@'),
        'Bumper Low LED',
      );
      expect(
        AppStrings.formatCatalogName('@@bumper_exclusive_led@@'),
        'Bumper Exclusive LED',
      );
      expect(
        AppStrings.formatCatalogName('@@bumper_stock@@'),
        'Bumper Stock',
      );
      expect(
        AppStrings.formatCatalogName('@@bumper_plastic_gray@@'),
        'Bumper Plastic Gray',
      );
      expect(
        AppStrings.formatCatalogName('@@steering_w_black_leather@@'),
        'Steering Wheel Black Leather',
      );
      expect(
        AppStrings.formatCatalogName('@@pj_winding_road@@'),
        'Winding Road',
      );
      expect(
        AppStrings.formatCatalogName('', fallbackUnitName: 'lumen.addon_hookup'),
        'Lumen',
      );
    });
  });

  group('CatalogCubit.loadIconPng LRU cache', () {
    test('caches icon PNG bytes and negative misses across repeated calls',
        () async {
      final repo = _MockCatalogRepository();
      when(
        () => repo.getCatalogIconPng(
          iconName: 'truck/volvo/f_bumper/paint1',
          ets2Dir: any(named: 'ets2Dir'),
          modsDir: any(named: 'modsDir'),
        ),
      ).thenAnswer((_) async => tinyPng);
      when(
        () => repo.getCatalogIconPng(
          iconName: 'missing_icon',
          ets2Dir: any(named: 'ets2Dir'),
          modsDir: any(named: 'modsDir'),
        ),
      ).thenAnswer((_) async => null);

      final cubit = CatalogCubit(repository: repo);
      final first = await cubit.loadIconPng('truck/volvo/f_bumper/paint1');
      final second = await cubit.loadIconPng('truck/volvo/f_bumper/paint1');
      final miss1 = await cubit.loadIconPng('missing_icon');
      final miss2 = await cubit.loadIconPng('missing_icon');

      expect(first, tinyPng);
      expect(second, tinyPng);
      expect(miss1, isNull);
      expect(miss2, isNull);
      verify(
        () => repo.getCatalogIconPng(
          iconName: 'truck/volvo/f_bumper/paint1',
          ets2Dir: any(named: 'ets2Dir'),
          modsDir: any(named: 'modsDir'),
        ),
      ).called(1);
      verify(
        () => repo.getCatalogIconPng(
          iconName: 'missing_icon',
          ets2Dir: any(named: 'ets2Dir'),
          modsDir: any(named: 'modsDir'),
        ),
      ).called(1);
      await cubit.close();
    });
  });

  group('CatalogPartsTab & CatalogIconThumbnail', () {
    testWidgets('renders clean names and async PNG thumbnail with fallback',
        (tester) async {
      const items = [
        CatalogItem(
          id: 1,
          vehicleKind: 'truck',
          brand: 'volvo.fh16_2012',
          category: 'accessory',
          slot: 'f_bumper',
          unitType: 'accessory_addon_data',
          unitName: 'paint1.volvo.fh16_2012.f_bumper',
          dataPath: '/def/vehicle/truck/volvo.fh16_2012/accessory/f_bumper/paint1.sii',
          name: '@@bumper_low_led@@',
          icon: 'truck/volvo_fh16_2012/accessory/f_bumper/paint1',
          sourceArchive: 'def.scs',
          isCompanyPaint: false,
          suitableFor: [],
          conflictWith: [],
          defaults: [],
        ),
        CatalogItem(
          id: 2,
          vehicleKind: 'truck',
          brand: 'volvo.fh16_2012',
          category: 'accessory',
          slot: 'f_bumper',
          unitType: 'accessory_addon_data',
          unitName: 'shape1.volvo.fh16_2012.f_bumper',
          dataPath: '/def/vehicle/truck/volvo.fh16_2012/accessory/f_bumper/shape1.sii',
          name: '@@bumper_stock@@',
          icon: null,
          sourceArchive: 'def.scs',
          isCompanyPaint: false,
          suitableFor: [],
          conflictWith: [],
          defaults: [],
        ),
      ];

      await tester.pumpWidget(
        MaterialApp(
          theme: AppTheme.cadStudio(),
          home: Scaffold(
            body: SizedBox(
              width: 320,
              height: 600,
              child: CatalogPartsTab(
                state: const CatalogState(
                  status: CatalogStatus.ready,
                  items: items,
                  totalCount: 2,
                ),
                searchController: TextEditingController(),
                activeBrand: null,
                isFreeHybrid: false,
                isIndexing: false,
                loadIconPng: (name) async =>
                    name.contains('paint1') ? Uint8List.fromList(tinyPng) : null,
                onSearchSubmitted: (_) {},
                onClearSlot: () {},
                onSelectBrand: (_) {},
                onPickPart: (_) {},
                onLoadMore: () {},
                onBuildIndexNow: () {},
                onOpenPaintTab: () {},
                onExitHookupMode: () {},
                onRemoveHookup: () {},
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('Bumper Low LED'), findsOneWidget);
      expect(find.text('Bumper Stock'), findsOneWidget);
      expect(find.textContaining('@@'), findsNothing);
      expect(find.byType(CatalogIconThumbnail), findsNWidgets(2));
      expect(find.byType(Image), findsOneWidget);
      expect(find.byIcon(Icons.handyman_outlined), findsOneWidget);
    });
  });
}
