import 'package:bloc_test/bloc_test.dart';
import 'package:ets2_save_editor/features/catalog/cubit/catalog_cubit.dart';
import 'package:ets2_save_editor/features/catalog/cubit/catalog_state.dart';
import 'package:ets2_save_editor/features/catalog/data/catalog_models.dart';
import 'package:ets2_save_editor/features/catalog/data/catalog_repository.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';

class _MockCatalogRepository extends Mock implements CatalogRepository {}

class _FakeCatalogQuery extends Fake implements CatalogQuery {}

void main() {
  late _MockCatalogRepository repository;

  const item1 = CatalogItem(
    id: 1,
    vehicleKind: 'truck',
    brand: 'volvo.fh16',
    category: 'accessory',
    slot: 'b_grill',
    unitType: 'accessory_addon_data',
    unitName: 'shape1.volvo.fh16.b_grill',
    dataPath: '/def/vehicle/truck/volvo.fh16/accessory/b_grill/shape1.sii',
    name: 'Chrome Grill',
    price: 3500,
    unlock: 6,
    sourceArchive: 'def.scs',
    isCompanyPaint: false,
    suitableFor: ['l2h3.volvo.fh16.cabin'],
    conflictWith: [],
    defaults: [],
  );

  const item2 = CatalogItem(
    id: 2,
    vehicleKind: 'trailer',
    brand: 'krone_cool',
    category: 'company_paint_job',
    slot: 'paint_job',
    unitType: 'accessory_paint_job_data',
    unitName: 'acme.krone.paint_job',
    dataPath: '/def/vehicle/trailer/krone_cool/company_paint_job/acme.sii',
    name: 'ACME Paint',
    sourceArchive: 'def.scs',
    isCompanyPaint: true,
    companyId: 'acme',
    suitableFor: [],
    conflictWith: [],
    defaults: [],
  );

  const facets = CatalogFacets(
    vehicleKinds: ['truck', 'trailer'],
    brands: ['volvo.fh16', 'krone_cool'],
    categories: ['accessory', 'company_paint_job'],
    slots: ['b_grill', 'paint_job'],
    dlcNames: ['dlc_volvo_tuning_pack'],
    companyIds: ['acme'],
  );

  const company = CompanyInfo(
    companyId: 'acme',
    name: 'ACME Logistics',
    sourceArchive: 'def.scs',
  );

  const preset = HybridPreset(
    id: 'sample_hybrid',
    name: 'Sample Hybrid',
    description: 'Unit test preset',
    category: 'hybrid',
    vehicleKind: 'truck',
    targetBrand: 'volvo.fh16',
    truckersmpCompatible: true,
    tags: ['tmp'],
    parts: [
      PresetPart(
        slot: 'b_grill',
        dataPath: '/def/vehicle/truck/daf.xf/accessory/b_grill/shape1.sii',
      ),
    ],
  );

  setUpAll(() {
    registerFallbackValue(_FakeCatalogQuery());
  });

  setUp(() {
    repository = _MockCatalogRepository();
  });

  group('CatalogCubit', () {
    blocTest<CatalogCubit, CatalogState>(
      'initialize loads facets, companies, presets, and first page',
      build: () {
        when(
          () => repository.fetchFacets(
            cachePath: any(named: 'cachePath'),
            vehicleKind: any(named: 'vehicleKind'),
          ),
        ).thenAnswer((_) async => facets);
        when(() => repository.listCompanies(cachePath: any(named: 'cachePath')))
            .thenAnswer((_) async => const [company]);
        when(() => repository.loadPresets(presetsDir: any(named: 'presetsDir')))
            .thenAnswer((_) async => const [preset]);
        when(
          () => repository.queryItems(
            cachePath: any(named: 'cachePath'),
            query: any(named: 'query'),
          ),
        ).thenAnswer(
          (_) async => const CatalogPage(
            items: [item1],
            totalCount: 2,
            limit: 50,
            offset: 0,
          ),
        );
        return CatalogCubit(repository: repository);
      },
      act: (cubit) => cubit.initialize(),
      expect: () => const [
        CatalogState(status: CatalogStatus.loading),
        CatalogState(
          status: CatalogStatus.ready,
          facets: facets,
          companies: [company],
          presets: [preset],
          items: [item1],
          totalCount: 2,
        ),
      ],
    );

    blocTest<CatalogCubit, CatalogState>(
      'setCompanyPaintOnly updates query filter and reloads page 0',
      build: () {
        when(
          () => repository.queryItems(
            cachePath: any(named: 'cachePath'),
            query: const CatalogQuery(companyPaintOnly: true, offset: 0),
          ),
        ).thenAnswer(
          (_) async => const CatalogPage(
            items: [item2],
            totalCount: 1,
            limit: 50,
            offset: 0,
          ),
        );
        return CatalogCubit(repository: repository);
      },
      seed: () => const CatalogState(
        status: CatalogStatus.ready,
        facets: facets,
        items: [item1],
        totalCount: 2,
      ),
      act: (cubit) => cubit.setCompanyPaintOnly(true),
      expect: () => const [
        CatalogState(
          status: CatalogStatus.loading,
          query: CatalogQuery(companyPaintOnly: true, offset: 0),
          facets: facets,
          items: [item1],
          totalCount: 2,
        ),
        CatalogState(
          status: CatalogStatus.ready,
          query: CatalogQuery(companyPaintOnly: true, offset: 0),
          facets: facets,
          items: [item2],
          totalCount: 1,
        ),
      ],
    );

    blocTest<CatalogCubit, CatalogState>(
      'loadMore appends subsequent page',
      build: () {
        when(
          () => repository.queryItems(
            cachePath: any(named: 'cachePath'),
            query: const CatalogQuery(offset: 1),
          ),
        ).thenAnswer(
          (_) async => const CatalogPage(
            items: [item2],
            totalCount: 2,
            limit: 50,
            offset: 1,
          ),
        );
        return CatalogCubit(repository: repository);
      },
      seed: () => const CatalogState(
        status: CatalogStatus.ready,
        facets: facets,
        items: [item1],
        totalCount: 2,
      ),
      act: (cubit) => cubit.loadMore(),
      expect: () => const [
        CatalogState(
          status: CatalogStatus.loadingMore,
          facets: facets,
          items: [item1],
          totalCount: 2,
        ),
        CatalogState(
          status: CatalogStatus.ready,
          query: CatalogQuery(offset: 1),
          facets: facets,
          items: [item1, item2],
          totalCount: 2,
        ),
      ],
    );

    blocTest<CatalogCubit, CatalogState>(
      'selectItem stores fetched item detail',
      build: () {
        when(
          () => repository.getItemDetail(
            cachePath: any(named: 'cachePath'),
            dataPath: item1.dataPath,
          ),
        ).thenAnswer((_) async => item1);
        return CatalogCubit(repository: repository);
      },
      seed: () => const CatalogState(status: CatalogStatus.ready),
      act: (cubit) => cubit.selectItem(item1.dataPath),
      expect: () => const [
        CatalogState(
          status: CatalogStatus.ready,
          selectedItem: item1,
        ),
      ],
    );
  });
}
