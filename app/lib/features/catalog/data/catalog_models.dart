import 'package:equatable/equatable.dart';

/// Filter and pagination specification sent to the SQLite catalog backend.
class CatalogQuery extends Equatable {
  const CatalogQuery({
    this.search,
    this.vehicleKind,
    this.brand,
    this.category,
    this.slot,
    this.sourceArchive,
    this.dlcName,
    this.companyId,
    this.suitableFor,
    this.compatibleBrand,
    this.companyPaintOnly = false,
    this.paintJobsOnly = false,
    this.limit = 50,
    this.offset = 0,
  });

  final String? search;
  final String? vehicleKind;
  final String? brand;
  final String? category;
  final String? slot;
  final String? sourceArchive;
  final String? dlcName;
  final String? companyId;
  final String? suitableFor;
  final String? compatibleBrand;
  final bool companyPaintOnly;
  final bool paintJobsOnly;
  final int limit;
  final int offset;

  CatalogQuery copyWith({
    String? search,
    bool clearSearch = false,
    String? vehicleKind,
    bool clearVehicleKind = false,
    String? brand,
    bool clearBrand = false,
    String? category,
    bool clearCategory = false,
    String? slot,
    bool clearSlot = false,
    String? sourceArchive,
    bool clearSourceArchive = false,
    String? dlcName,
    bool clearDlcName = false,
    String? companyId,
    bool clearCompanyId = false,
    String? suitableFor,
    bool clearSuitableFor = false,
    String? compatibleBrand,
    bool clearCompatibleBrand = false,
    bool? companyPaintOnly,
    bool? paintJobsOnly,
    int? limit,
    int? offset,
  }) {
    return CatalogQuery(
      search: clearSearch ? null : (search ?? this.search),
      vehicleKind:
          clearVehicleKind ? null : (vehicleKind ?? this.vehicleKind),
      brand: clearBrand ? null : (brand ?? this.brand),
      category: clearCategory ? null : (category ?? this.category),
      slot: clearSlot ? null : (slot ?? this.slot),
      sourceArchive:
          clearSourceArchive ? null : (sourceArchive ?? this.sourceArchive),
      dlcName: clearDlcName ? null : (dlcName ?? this.dlcName),
      companyId: clearCompanyId ? null : (companyId ?? this.companyId),
      suitableFor:
          clearSuitableFor ? null : (suitableFor ?? this.suitableFor),
      compatibleBrand: clearCompatibleBrand
          ? null
          : (compatibleBrand ?? this.compatibleBrand),
      companyPaintOnly: companyPaintOnly ?? this.companyPaintOnly,
      paintJobsOnly: paintJobsOnly ?? this.paintJobsOnly,
      limit: limit ?? this.limit,
      offset: offset ?? this.offset,
    );
  }

  @override
  List<Object?> get props => [
        search,
        vehicleKind,
        brand,
        category,
        slot,
        sourceArchive,
        dlcName,
        companyId,
        suitableFor,
        compatibleBrand,
        companyPaintOnly,
        paintJobsOnly,
        limit,
        offset,
      ];
}

/// One indexed vehicle, accessory, wheel, or paint job record.
class CatalogItem extends Equatable {
  const CatalogItem({
    required this.id,
    required this.vehicleKind,
    required this.brand,
    required this.category,
    required this.slot,
    required this.unitType,
    required this.unitName,
    required this.dataPath,
    required this.name,
    this.price,
    this.unlock,
    this.icon,
    this.exteriorModel,
    required this.sourceArchive,
    this.dlcName,
    required this.isCompanyPaint,
    this.companyId,
    required this.suitableFor,
    required this.conflictWith,
    required this.defaults,
    this.paintJson,
  });

  final int id;
  final String vehicleKind;
  final String brand;
  final String category;
  final String slot;
  final String unitType;
  final String unitName;
  final String dataPath;
  final String name;
  final int? price;
  final int? unlock;
  final String? icon;
  final String? exteriorModel;
  final String sourceArchive;
  final String? dlcName;
  final bool isCompanyPaint;
  final String? companyId;
  final List<String> suitableFor;
  final List<String> conflictWith;
  final List<String> defaults;
  final String? paintJson;

  @override
  List<Object?> get props => [
        id,
        vehicleKind,
        brand,
        category,
        slot,
        unitType,
        unitName,
        dataPath,
        name,
        price,
        unlock,
        icon,
        exteriorModel,
        sourceArchive,
        dlcName,
        isCompanyPaint,
        companyId,
        suitableFor,
        conflictWith,
        defaults,
        paintJson,
      ];
}

/// Paged slice returned from a catalog query.
class CatalogPage extends Equatable {
  const CatalogPage({
    required this.items,
    required this.totalCount,
    required this.limit,
    required this.offset,
  });

  final List<CatalogItem> items;
  final int totalCount;
  final int limit;
  final int offset;

  bool get hasMore => offset + items.length < totalCount;

  @override
  List<Object?> get props => [items, totalCount, limit, offset];
}

/// Distinct filter values returned by SQLite facets query.
class CatalogFacets extends Equatable {
  const CatalogFacets({
    required this.vehicleKinds,
    required this.brands,
    required this.categories,
    required this.slots,
    required this.dlcNames,
    required this.companyIds,
  });

  final List<String> vehicleKinds;
  final List<String> brands;
  final List<String> categories;
  final List<String> slots;
  final List<String> dlcNames;
  final List<String> companyIds;

  @override
  List<Object?> get props => [
        vehicleKinds,
        brands,
        categories,
        slots,
        dlcNames,
        companyIds,
      ];
}

/// Company definition indexed from `/def/company/...`.
class CompanyInfo extends Equatable {
  const CompanyInfo({
    required this.companyId,
    required this.name,
    this.sortName,
    this.trailerLook,
    required this.sourceArchive,
  });

  final String companyId;
  final String name;
  final String? sortName;
  final String? trailerLook;
  final String sourceArchive;

  @override
  List<Object?> get props => [
        companyId,
        name,
        sortName,
        trailerLook,
        sourceArchive,
      ];
}

/// Single part inside a hybrid preset definition.
class PresetPart extends Equatable {
  const PresetPart({
    required this.slot,
    required this.dataPath,
    this.sourceBrand,
    this.note,
  });

  final String slot;
  final String dataPath;
  final String? sourceBrand;
  final String? note;

  @override
  List<Object?> get props => [slot, dataPath, sourceBrand, note];
}

/// Reusable save-edit / TruckersMP hybrid preset loaded from external JSON.
class HybridPreset extends Equatable {
  const HybridPreset({
    required this.id,
    required this.name,
    required this.description,
    required this.category,
    required this.vehicleKind,
    required this.targetBrand,
    this.targetCabin,
    required this.truckersmpCompatible,
    required this.tags,
    required this.parts,
    this.paintDataPath,
  });

  final String id;
  final String name;
  final String description;
  final String category;
  final String vehicleKind;
  final String targetBrand;
  final String? targetCabin;
  final bool truckersmpCompatible;
  final List<String> tags;
  final List<PresetPart> parts;
  final String? paintDataPath;

  @override
  List<Object?> get props => [
        id,
        name,
        description,
        category,
        vehicleKind,
        targetBrand,
        targetCabin,
        truckersmpCompatible,
        tags,
        parts,
        paintDataPath,
      ];
}
