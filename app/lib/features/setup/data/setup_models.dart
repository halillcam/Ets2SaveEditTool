import 'package:equatable/equatable.dart';

/// Metadata for a single discovered `.scs` or `.zip` archive file.
class ArchiveInfo extends Equatable {
  const ArchiveInfo({
    required this.name,
    required this.path,
    required this.size,
    required this.mtimeUnixSecs,
    required this.isDlc,
    required this.isMod,
  });

  final String name;
  final String path;
  final int size;
  final int mtimeUnixSecs;
  final bool isDlc;
  final bool isMod;

  @override
  List<Object?> get props => [name, path, size, mtimeUnixSecs, isDlc, isMod];
}

/// Result of locating or validating a local ETS2 installation directory.
class Ets2Installation extends Equatable {
  const Ets2Installation({
    required this.installDir,
    this.modsDir,
    required this.detectedVia,
    required this.isValid,
    required this.dlcCount,
    required this.modCount,
    required this.archives,
  });

  final String installDir;
  final String? modsDir;
  final String detectedVia;
  final bool isValid;
  final int dlcCount;
  final int modCount;
  final List<ArchiveInfo> archives;

  @override
  List<Object?> get props => [
        installDir,
        modsDir,
        detectedVia,
        isValid,
        dlcCount,
        modCount,
        archives,
      ];
}

/// Freshness snapshot of the local SQLite catalog cache.
class CacheStatus extends Equatable {
  const CacheStatus({
    required this.exists,
    required this.isValid,
    required this.dbPath,
    required this.dbSizeBytes,
    this.indexedAtUnix,
    required this.totalItems,
    required this.reason,
  });

  final bool exists;
  final bool isValid;
  final String dbPath;
  final int dbSizeBytes;
  final int? indexedAtUnix;
  final int totalItems;
  final String reason;

  @override
  List<Object?> get props => [
        exists,
        isValid,
        dbPath,
        dbSizeBytes,
        indexedAtUnix,
        totalItems,
        reason,
      ];
}

/// Progress tick streamed during archive scanning and SQLite indexing.
class IndexProgress extends Equatable {
  const IndexProgress({
    required this.stage,
    required this.currentArchive,
    required this.archivesDone,
    required this.archivesTotal,
    required this.itemsIndexed,
  });

  final String stage;
  final String currentArchive;
  final int archivesDone;
  final int archivesTotal;
  final int itemsIndexed;

  /// Normalized progress in `[0, 1]`, or `0` when total is unknown.
  double get fraction {
    if (archivesTotal <= 0) {
      return 0;
    }
    return (archivesDone / archivesTotal).clamp(0.0, 1.0);
  }

  @override
  List<Object?> get props => [
        stage,
        currentArchive,
        archivesDone,
        archivesTotal,
        itemsIndexed,
      ];
}

/// Aggregated counters stored for a completed SQLite catalog index.
class CatalogStats extends Equatable {
  const CatalogStats({
    required this.dbPath,
    required this.dbSizeBytes,
    required this.ets2Dir,
    this.modsDir,
    required this.indexedAtUnix,
    required this.totalItems,
    required this.truckBrands,
    required this.trailerBrands,
    required this.truckParts,
    required this.trailerParts,
    required this.wheelParts,
    required this.paintJobs,
    required this.companyPaintJobs,
    required this.companies,
    required this.archivesIndexed,
    required this.dlcCount,
    required this.modCount,
  });

  final String dbPath;
  final int dbSizeBytes;
  final String ets2Dir;
  final String? modsDir;
  final int indexedAtUnix;
  final int totalItems;
  final int truckBrands;
  final int trailerBrands;
  final int truckParts;
  final int trailerParts;
  final int wheelParts;
  final int paintJobs;
  final int companyPaintJobs;
  final int companies;
  final int archivesIndexed;
  final int dlcCount;
  final int modCount;

  @override
  List<Object?> get props => [
        dbPath,
        dbSizeBytes,
        ets2Dir,
        modsDir,
        indexedAtUnix,
        totalItems,
        truckBrands,
        trailerBrands,
        truckParts,
        trailerParts,
        wheelParts,
        paintJobs,
        companyPaintJobs,
        companies,
        archivesIndexed,
        dlcCount,
        modCount,
      ];
}
