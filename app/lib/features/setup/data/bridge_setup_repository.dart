import '../../../bridge/api/catalog.dart' as frb;
import 'setup_models.dart';
import 'setup_repository.dart';

/// Production [SetupRepository] backed by `flutter_rust_bridge` v2 and `scs_archive`.
class BridgeSetupRepository implements SetupRepository {
  const BridgeSetupRepository();

  @override
  Future<Ets2Installation> detectInstallation() async {
    final dto = await frb.detectEts2InstallationApi();
    return _mapInstall(dto);
  }

  @override
  Future<Ets2Installation> validateDirectory({
    required String path,
    String? modsDir,
  }) async {
    final dto = await frb.validateEts2DirectoryApi(
      path: path,
      modsDir: modsDir,
    );
    return _mapInstall(dto);
  }

  @override
  Future<CacheStatus> checkCacheStatus({
    required String ets2Dir,
    String? modsDir,
    String? cachePath,
  }) async {
    final dto = await frb.getCacheStatusApi(
      ets2Dir: ets2Dir,
      modsDir: modsDir,
      cachePath: cachePath,
    );
    return CacheStatus(
      exists: dto.exists,
      isValid: dto.isValid,
      dbPath: dto.dbPath,
      dbSizeBytes: dto.dbSizeBytes.toInt(),
      indexedAtUnix: dto.indexedAtUnix?.toInt(),
      totalItems: dto.totalItems,
      reason: dto.reason,
    );
  }

  @override
  Stream<IndexProgress> buildIndex({
    required String ets2Dir,
    String? modsDir,
    String? cachePath,
    bool forceRebuild = false,
  }) {
    return frb
        .buildCatalogIndexApi(
          ets2Dir: ets2Dir,
          modsDir: modsDir,
          cachePath: cachePath,
          forceRebuild: forceRebuild,
        )
        .map(
          (dto) => IndexProgress(
            stage: dto.stage,
            currentArchive: dto.currentArchive,
            archivesDone: dto.archivesDone,
            archivesTotal: dto.archivesTotal,
            itemsIndexed: dto.itemsIndexed,
          ),
        );
  }

  @override
  Future<CatalogStats> loadStats({String? cachePath}) async {
    final dto = await frb.getCatalogStatsApi(cachePath: cachePath);
    return CatalogStats(
      dbPath: dto.dbPath,
      dbSizeBytes: dto.dbSizeBytes.toInt(),
      ets2Dir: dto.ets2Dir,
      modsDir: dto.modsDir,
      indexedAtUnix: dto.indexedAtUnix.toInt(),
      totalItems: dto.totalItems,
      truckBrands: dto.truckBrands,
      trailerBrands: dto.trailerBrands,
      truckParts: dto.truckParts,
      trailerParts: dto.trailerParts,
      wheelParts: dto.wheelParts,
      paintJobs: dto.paintJobs,
      companyPaintJobs: dto.companyPaintJobs,
      companies: dto.companies,
      archivesIndexed: dto.archivesIndexed,
      dlcCount: dto.dlcCount,
      modCount: dto.modCount,
    );
  }

  Ets2Installation _mapInstall(frb.Ets2InstallationDto dto) {
    return Ets2Installation(
      installDir: dto.installDir,
      modsDir: dto.modsDir,
      detectedVia: dto.detectedVia,
      isValid: dto.isValid,
      dlcCount: dto.dlcCount,
      modCount: dto.modCount,
      archives: dto.archives
          .map(
            (a) => ArchiveInfo(
              name: a.name,
              path: a.path,
              size: a.size.toInt(),
              mtimeUnixSecs: a.mtimeUnixSecs.toInt(),
              isDlc: a.isDlc,
              isMod: a.isMod,
            ),
          )
          .toList(growable: false),
    );
  }
}
