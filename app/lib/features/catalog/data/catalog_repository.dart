import 'dart:typed_data';

import 'catalog_models.dart';

/// Abstract gateway between [CatalogCubit] and the local SQLite catalog backend.
abstract class CatalogRepository {
  /// Returns distinct filter facet values for selectors.
  Future<CatalogFacets> fetchFacets({String? cachePath, String? vehicleKind});

  /// Runs a filtered, paged catalog query directly against SQLite.
  Future<CatalogPage> queryItems({
    String? cachePath,
    required CatalogQuery query,
  });

  /// Fetches full detail for a single canonical `data_path`.
  Future<CatalogItem?> getItemDetail({
    String? cachePath,
    required String dataPath,
  });

  /// Lists indexed companies from `/def/company/...`.
  Future<List<CompanyInfo>> listCompanies({
    String? cachePath,
    String? search,
  });

  /// Loads external hybrid / save-edit JSON presets.
  Future<List<HybridPreset>> loadPresets({String? presetsDir});

  /// Validates and saves a `PresetCollection` JSON document to disk.
  Future<String> savePresetJson({
    String? presetsDir,
    required String fileName,
    required String jsonText,
  });

  /// Validates and parses a `PresetCollection` JSON string without writing to disk.
  Future<List<HybridPreset>> parsePresetJson({required String jsonText});

  /// Resolves an ETS2 accessory or paint icon into compact PNG thumbnail bytes.
  Future<Uint8List?> getCatalogIconPng({
    required String iconName,
    String? ets2Dir,
    String? modsDir,
  });
}
