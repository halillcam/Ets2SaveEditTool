import 'dart:typed_data';

import '../../../bridge/api/catalog.dart' as frb;
import 'catalog_models.dart';
import 'catalog_repository.dart';

/// Production [CatalogRepository] backed by `flutter_rust_bridge` v2 and SQLite.
class BridgeCatalogRepository implements CatalogRepository {
  const BridgeCatalogRepository();

  @override
  Future<CatalogFacets> fetchFacets({
    String? cachePath,
    String? vehicleKind,
  }) async {
    final dto = await frb.getCatalogFacetsApi(
      cachePath: cachePath,
      vehicleKind: vehicleKind,
    );
    return CatalogFacets(
      vehicleKinds: dto.vehicleKinds,
      brands: dto.brands,
      categories: dto.categories,
      slots: dto.slots,
      dlcNames: dto.dlcNames,
      companyIds: dto.companyIds,
    );
  }

  @override
  Future<CatalogPage> queryItems({
    String? cachePath,
    required CatalogQuery query,
  }) async {
    final dto = await frb.queryCatalogItemsApi(
      cachePath: cachePath,
      query: frb.CatalogQueryDto(
        search: query.search,
        vehicleKind: query.vehicleKind,
        brand: query.brand,
        category: query.category,
        slot: query.slot,
        sourceArchive: query.sourceArchive,
        dlcName: query.dlcName,
        companyId: query.companyId,
        suitableFor: query.suitableFor,
        compatibleBrand: query.compatibleBrand,
        companyPaintOnly: query.companyPaintOnly,
        paintJobsOnly: query.paintJobsOnly,
        limit: query.limit,
        offset: query.offset,
      ),
    );
    return CatalogPage(
      items: dto.items.map(_mapItem).toList(growable: false),
      totalCount: dto.totalCount,
      limit: dto.limit,
      offset: dto.offset,
    );
  }

  @override
  Future<CatalogItem?> getItemDetail({
    String? cachePath,
    required String dataPath,
  }) async {
    final dto = await frb.getCatalogItemDetailApi(
      cachePath: cachePath,
      dataPath: dataPath,
    );
    return dto == null ? null : _mapItem(dto);
  }

  @override
  Future<List<CompanyInfo>> listCompanies({
    String? cachePath,
    String? search,
  }) async {
    final dtos = await frb.listCompaniesApi(
      cachePath: cachePath,
      search: search,
    );
    return dtos
        .map(
          (d) => CompanyInfo(
            companyId: d.companyId,
            name: d.name,
            sortName: d.sortName,
            trailerLook: d.trailerLook,
            sourceArchive: d.sourceArchive,
          ),
        )
        .toList(growable: false);
  }

  @override
  Future<List<HybridPreset>> loadPresets({String? presetsDir}) async {
    final dtos = await frb.loadHybridPresetsApi(presetsDir: presetsDir);
    return dtos.map(_mapPreset).toList(growable: false);
  }

  @override
  Future<String> savePresetJson({
    String? presetsDir,
    required String fileName,
    required String jsonText,
  }) {
    return frb.saveHybridPresetApi(
      presetsDir: presetsDir,
      fileName: fileName,
      jsonText: jsonText,
    );
  }

  @override
  Future<List<HybridPreset>> parsePresetJson({required String jsonText}) async {
    final dtos = await frb.parseHybridPresetJsonApi(jsonText: jsonText);
    return dtos.map(_mapPreset).toList(growable: false);
  }

  @override
  Future<Uint8List?> getCatalogIconPng({
    required String iconName,
    String? ets2Dir,
    String? modsDir,
  }) {
    return frb.getCatalogIconPng(
      iconName: iconName,
      ets2Dir: ets2Dir,
      modsDir: modsDir,
    );
  }

  HybridPreset _mapPreset(frb.HybridPresetDto d) {
    return HybridPreset(
      id: d.id,
      name: d.name,
      description: d.description,
      category: d.category,
      vehicleKind: d.vehicleKind,
      targetBrand: d.targetBrand,
      targetCabin: d.targetCabin,
      truckersmpCompatible: d.truckersmpCompatible,
      tags: d.tags,
      parts: d.parts
          .map(
            (p) => PresetPart(
              slot: p.slot,
              dataPath: p.dataPath,
              sourceBrand: p.sourceBrand,
              note: p.note,
            ),
          )
          .toList(growable: false),
      paintDataPath: d.paintDataPath,
    );
  }

  CatalogItem _mapItem(frb.CatalogItemDto dto) {
    return CatalogItem(
      id: dto.id.toInt(),
      vehicleKind: dto.vehicleKind,
      brand: dto.brand,
      category: dto.category,
      slot: dto.slot,
      unitType: dto.unitType,
      unitName: dto.unitName,
      dataPath: dto.dataPath,
      name: dto.name,
      price: dto.price?.toInt(),
      unlock: dto.unlock,
      icon: dto.icon,
      exteriorModel: dto.exteriorModel,
      sourceArchive: dto.sourceArchive,
      dlcName: dto.dlcName,
      isCompanyPaint: dto.isCompanyPaint,
      companyId: dto.companyId,
      suitableFor: dto.suitableFor,
      conflictWith: dto.conflictWith,
      defaults: dto.defaults,
      paintJson: dto.paintJson,
    );
  }
}
