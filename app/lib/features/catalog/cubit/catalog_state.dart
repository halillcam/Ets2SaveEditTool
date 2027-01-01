import 'package:equatable/equatable.dart';

import '../data/catalog_models.dart';

/// Lifecycle phase of catalog browsing and filtering.
enum CatalogStatus {
  initial,
  loading,
  loadingMore,
  ready,
  error,
}

/// Immutable state owned by [CatalogCubit].
class CatalogState extends Equatable {
  const CatalogState({
    this.status = CatalogStatus.initial,
    this.query = const CatalogQuery(),
    this.items = const [],
    this.totalCount = 0,
    this.facets,
    this.companies = const [],
    this.presets = const [],
    this.selectedItem,
    this.errorMessage,
  });

  final CatalogStatus status;
  final CatalogQuery query;
  final List<CatalogItem> items;
  final int totalCount;
  final CatalogFacets? facets;
  final List<CompanyInfo> companies;
  final List<HybridPreset> presets;
  final CatalogItem? selectedItem;
  final String? errorMessage;

  bool get hasMore => items.length < totalCount;

  CatalogState copyWith({
    CatalogStatus? status,
    CatalogQuery? query,
    List<CatalogItem>? items,
    int? totalCount,
    CatalogFacets? facets,
    List<CompanyInfo>? companies,
    List<HybridPreset>? presets,
    CatalogItem? selectedItem,
    bool clearSelectedItem = false,
    String? errorMessage,
    bool clearError = false,
  }) {
    return CatalogState(
      status: status ?? this.status,
      query: query ?? this.query,
      items: items ?? this.items,
      totalCount: totalCount ?? this.totalCount,
      facets: facets ?? this.facets,
      companies: companies ?? this.companies,
      presets: presets ?? this.presets,
      selectedItem:
          clearSelectedItem ? null : (selectedItem ?? this.selectedItem),
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }

  @override
  List<Object?> get props => [
        status,
        query,
        items,
        totalCount,
        facets,
        companies,
        presets,
        selectedItem,
        errorMessage,
      ];
}
