import 'dart:collection';
import 'dart:typed_data';

import 'package:flutter_bloc/flutter_bloc.dart';

import '../data/catalog_models.dart';
import '../data/catalog_repository.dart';
import 'catalog_state.dart';

/// Coordinates paged SQLite catalog queries, facets, company paints, and hybrid presets.
class CatalogCubit extends Cubit<CatalogState> {
  CatalogCubit({
    required this._repository,
    this._cachePath,
    this._presetsDir,
  }) : super(const CatalogState());

  static const int _maxCachedIcons = 256;

  final CatalogRepository _repository;
  final String? _cachePath;
  final String? _presetsDir;
  final LinkedHashMap<String, Uint8List?> _iconCache = LinkedHashMap();
  final Map<String, Future<Uint8List?>> _iconInFlight = {};

  /// Loads compact PNG bytes for an ETS2 accessory or paint icon with a bounded
  /// in-memory LRU cache so scrolling cards never repeats FFI calls.
  Future<Uint8List?> loadIconPng(String iconName) {
    final key = iconName.trim().toLowerCase();
    if (key.isEmpty) {
      return Future<Uint8List?>.value(null);
    }
    if (_iconCache.containsKey(key)) {
      final value = _iconCache.remove(key);
      _iconCache[key] = value;
      return Future<Uint8List?>.value(value);
    }
    final existing = _iconInFlight[key];
    if (existing != null) {
      return existing;
    }

    final future = _repository
        .getCatalogIconPng(iconName: iconName)
        .then((bytes) {
          _iconInFlight.remove(key);
          _iconCache[key] = bytes;
          while (_iconCache.length > _maxCachedIcons) {
            _iconCache.remove(_iconCache.keys.first);
          }
          return bytes;
        })
        .catchError((_) {
          _iconInFlight.remove(key);
          _iconCache[key] = null;
          return null;
        });
    _iconInFlight[key] = future;
    return future;
  }

  /// Loads initial facets, companies, presets, and the first catalog page.
  Future<void> initialize() async {
    emit(state.copyWith(status: CatalogStatus.loading, clearError: true));
    try {
      final facets = await _repository.fetchFacets(
        cachePath: _cachePath,
        vehicleKind: state.query.vehicleKind,
      );
      final companies = await _repository.listCompanies(cachePath: _cachePath);
      final presets = await _repository.loadPresets(presetsDir: _presetsDir);
      final page = await _repository.queryItems(
        cachePath: _cachePath,
        query: state.query.copyWith(offset: 0),
      );
      if (isClosed) {
        return;
      }
      emit(
        state.copyWith(
          status: CatalogStatus.ready,
          facets: facets,
          companies: companies,
          presets: presets,
          items: page.items,
          totalCount: page.totalCount,
          query: state.query.copyWith(offset: 0),
        ),
      );
    } catch (error) {
      if (!isClosed) {
        emit(
          state.copyWith(
            status: CatalogStatus.error,
            errorMessage: error.toString(),
          ),
        );
      }
    }
  }

  /// Replaces the active filter query and reloads from offset `0`.
  Future<void> applyQuery(CatalogQuery nextQuery) async {
    final resetQuery = nextQuery.copyWith(offset: 0);
    final refreshFacets = resetQuery.vehicleKind != state.query.vehicleKind;

    emit(
      state.copyWith(
        status: CatalogStatus.loading,
        query: resetQuery,
        clearError: true,
      ),
    );
    try {
      final facets = refreshFacets
          ? await _repository.fetchFacets(
              cachePath: _cachePath,
              vehicleKind: resetQuery.vehicleKind,
            )
          : state.facets;
      final page = await _repository.queryItems(
        cachePath: _cachePath,
        query: resetQuery,
      );
      if (isClosed) {
        return;
      }
      emit(
        state.copyWith(
          status: CatalogStatus.ready,
          facets: facets,
          items: page.items,
          totalCount: page.totalCount,
          query: resetQuery,
        ),
      );
    } catch (error) {
      if (!isClosed) {
        emit(
          state.copyWith(
            status: CatalogStatus.error,
            errorMessage: error.toString(),
          ),
        );
      }
    }
  }

  /// Updates search text and reloads results from page 0.
  Future<void> setSearch(String rawSearch) {
    final trimmed = rawSearch.trim();
    return applyQuery(
      state.query.copyWith(
        search: trimmed.isEmpty ? null : trimmed,
        clearSearch: trimmed.isEmpty,
      ),
    );
  }

  /// Filters by vehicle kind (`truck`, `trailer_owned`, `trailer`, `wheel`).
  Future<void> setVehicleKind(String? kind) {
    return applyQuery(
      state.query.copyWith(
        vehicleKind: kind,
        clearVehicleKind: kind == null || kind.isEmpty,
        clearBrand: true,
        clearSlot: true,
      ),
    );
  }

  /// Filters by brand key (e.g. `volvo.fh16_2012`).
  Future<void> setBrand(String? brand) {
    return applyQuery(
      state.query.copyWith(
        brand: brand,
        clearBrand: brand == null || brand.isEmpty,
      ),
    );
  }

  /// Filters by accessory slot name (e.g. `b_grill`, `paint_job`).
  Future<void> setSlot(String? slot) {
    return applyQuery(
      state.query.copyWith(
        slot: slot,
        clearSlot: slot == null || slot.isEmpty,
      ),
    );
  }

  /// Toggles filtering exclusively to company paint jobs.
  Future<void> setCompanyPaintOnly(bool enabled) {
    return applyQuery(state.query.copyWith(companyPaintOnly: enabled));
  }

  /// Filters by compatibility (`suitable_for[]` target unit name).
  Future<void> setSuitableFor(String? target) {
    return applyQuery(
      state.query.copyWith(
        suitableFor: target,
        clearSuitableFor: target == null || target.isEmpty,
      ),
    );
  }

  /// Filters by brand-aware compatibility (keeps empty `suitable_for[]` items for that brand).
  Future<void> setCompatibleBrand(String? brand) {
    return applyQuery(
      state.query.copyWith(
        compatibleBrand: brand,
        clearCompatibleBrand: brand == null || brand.isEmpty,
        clearSuitableFor: true,
      ),
    );
  }

  /// Finds the best matching company paint job `.sii` record without overwriting UI filters.
  Future<CatalogItem?> findCompanyPaintItem({
    required String companyId,
    String? vehicleKind,
    String? brandHint,
  }) async {
    try {
      final page = await _repository.queryItems(
        cachePath: _cachePath,
        query: CatalogQuery(
          companyId: companyId,
          vehicleKind: vehicleKind,
          companyPaintOnly: true,
          limit: 25,
          offset: 0,
        ),
      );
      if (page.items.isNotEmpty) {
        if (brandHint != null && brandHint.isNotEmpty) {
          final lower = brandHint.toLowerCase();
          for (final item in page.items) {
            if (item.brand.toLowerCase().contains(lower) ||
                item.dataPath.toLowerCase().contains(lower)) {
              return item;
            }
          }
        }
        return page.items.first;
      }
      final fallback = await _repository.queryItems(
        cachePath: _cachePath,
        query: CatalogQuery(
          companyId: companyId,
          companyPaintOnly: true,
          limit: 10,
          offset: 0,
        ),
      );
      return fallback.items.isNotEmpty ? fallback.items.first : null;
    } catch (_) {
      return null;
    }
  }

  /// Validates and saves a JSON preset file, then refreshes the loaded presets list.
  Future<String> savePresetJson({
    required String fileName,
    required String jsonText,
  }) async {
    final savedPath = await _repository.savePresetJson(
      presetsDir: _presetsDir,
      fileName: fileName,
      jsonText: jsonText,
    );
    await reloadPresets();
    return savedPath;
  }

  /// Validates and parses a JSON preset string via the Rust preset schema.
  Future<List<HybridPreset>> parsePresetJson(String jsonText) {
    return _repository.parsePresetJson(jsonText: jsonText);
  }

  /// Appends the next page of results when available.
  Future<void> loadMore() async {
    if (state.status == CatalogStatus.loading ||
        state.status == CatalogStatus.loadingMore ||
        !state.hasMore) {
      return;
    }

    final nextOffset = state.items.length;
    final nextQuery = state.query.copyWith(offset: nextOffset);

    emit(state.copyWith(status: CatalogStatus.loadingMore, clearError: true));
    try {
      final page = await _repository.queryItems(
        cachePath: _cachePath,
        query: nextQuery,
      );
      if (isClosed) {
        return;
      }
      emit(
        state.copyWith(
          status: CatalogStatus.ready,
          items: [...state.items, ...page.items],
          totalCount: page.totalCount,
          query: nextQuery,
        ),
      );
    } catch (error) {
      if (!isClosed) {
        emit(
          state.copyWith(
            status: CatalogStatus.error,
            errorMessage: error.toString(),
          ),
        );
      }
    }
  }

  /// Loads full metadata for the selected canonical `data_path`.
  Future<void> selectItem(String dataPath) async {
    try {
      final detail = await _repository.getItemDetail(
        cachePath: _cachePath,
        dataPath: dataPath,
      );
      if (!isClosed) {
        emit(
          state.copyWith(
            selectedItem: detail,
            clearSelectedItem: detail == null,
          ),
        );
      }
    } catch (error) {
      if (!isClosed) {
        emit(
          state.copyWith(
            status: CatalogStatus.error,
            errorMessage: error.toString(),
          ),
        );
      }
    }
  }

  /// Refreshes external JSON hybrid presets without resetting catalog filters.
  Future<void> reloadPresets() async {
    try {
      final presets = await _repository.loadPresets(presetsDir: _presetsDir);
      if (!isClosed) {
        emit(state.copyWith(presets: presets));
      }
    } catch (error) {
      if (!isClosed) {
        emit(
          state.copyWith(
            status: CatalogStatus.error,
            errorMessage: error.toString(),
          ),
        );
      }
    }
  }
}
