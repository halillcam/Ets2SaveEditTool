import 'setup_models.dart';

/// Abstract gateway between [SetupCubit] and native ETS2 discovery/indexing APIs.
abstract class SetupRepository {
  /// Automatically locates ETS2 via Steam Windows Registry and `libraryfolders.vdf`.
  Future<Ets2Installation> detectInstallation();

  /// Validates a user-provided ETS2 directory and optional mod folder.
  Future<Ets2Installation> validateDirectory({
    required String path,
    String? modsDir,
  });

  /// Checks whether the SQLite cache matches the installation's `.scs` signatures.
  Future<CacheStatus> checkCacheStatus({
    required String ets2Dir,
    String? modsDir,
    String? cachePath,
  });

  /// Streams progress updates while building or reusing the local SQLite catalog.
  Stream<IndexProgress> buildIndex({
    required String ets2Dir,
    String? modsDir,
    String? cachePath,
    bool forceRebuild = false,
  });

  /// Loads summary counts from the existing SQLite catalog cache.
  Future<CatalogStats> loadStats({String? cachePath});
}
