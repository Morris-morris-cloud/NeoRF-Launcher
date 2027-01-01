import 'dart:async';

import 'src/rust/api/types.dart';
import 'src/rust/api/versions.dart' as rust_versions;

class NeoRFDownloadMetadataCache {
  final Map<String, Object?> _values = <String, Object?>{};
  final Map<String, Future<Object?>> _pending = <String, Future<Object?>>{};

  Future<T> _load<T>(
    String key,
    Future<T> Function() loader, {
    bool forceRefresh = false,
  }) {
    if (!forceRefresh && _values.containsKey(key)) {
      return Future<T>.value(_values[key] as T);
    }
    final pending = _pending[key];
    if (pending != null) {
      return pending.then((value) => value as T);
    }
    late final Future<Object?> tracked;
    tracked = loader()
        .then<Object?>((value) {
          _values[key] = value;
          return value;
        })
        .whenComplete(() {
          if (identical(_pending[key], tracked)) {
            _pending.remove(key);
          }
        });
    _pending[key] = tracked;
    return tracked.then((value) => value as T);
  }

  T? _peek<T>(String key) {
    final value = _values[key];
    return value is T ? value : null;
  }

  NeoRFVersionManifestView? get cachedManifest =>
      _peek<NeoRFVersionManifestView>('manifest');

  Future<NeoRFVersionManifestView> manifest({bool forceRefresh = false}) {
    return _load(
      'manifest',
      rust_versions.neorfFetchVersionManifest,
      forceRefresh: forceRefresh,
    );
  }

  Future<NeoRFVersionManifestView> refreshManifest() async {
    final manifest = await this.manifest(forceRefresh: true);
    unawaited(prefetchForVersion(manifest.latestRelease));
    return manifest;
  }

  Future<List<NeoRFLoaderBuild>> fabricLoaderVersions(
    NeoRFLoaderKindView kind,
  ) {
    return _load(
      'fabric-loader:${kind.index}',
      () => rust_versions.neorfFetchFabricLoaderVersions(kind: kind),
    );
  }

  Future<List<String>> forgeBuilds(String minecraftVersion) {
    return _load(
      'forge-builds:$minecraftVersion',
      () => rust_versions.neorfFetchForgeBuilds(
        minecraftVersion: minecraftVersion,
      ),
    );
  }

  Future<List<(String, String)>> forgePromotions() {
    return _load('forge-promotions', rust_versions.neorfFetchForgePromotions);
  }

  Future<List<String>> neoforgeVersions() {
    return _load('neoforge-versions', rust_versions.neorfFetchNeoforgeVersions);
  }

  Future<List<String>> neoforgeLegacyVersions() {
    return _load(
      'neoforge-legacy-versions',
      rust_versions.neorfFetchNeoforgeLegacyVersions,
    );
  }

  Future<List<String>> neoforgeBuilds(String minecraftVersion) {
    return _load('neoforge-builds:$minecraftVersion', () async {
      final modernFuture = neoforgeVersions();
      final legacyFuture = neoforgeLegacyVersions();
      final versions = await Future.wait<List<String>>([
        modernFuture,
        legacyFuture,
      ]);
      final modern = versions[0];
      final legacy = versions[1];
      final matches = <String>[];
      for (final candidate in <String>{...modern, ...legacy}) {
        final mapped = await rust_versions.neorfNeoforgeMinecraftVersion(
          version: candidate,
        );
        if (mapped == minecraftVersion) {
          matches.add(candidate);
        }
      }
      return matches;
    });
  }

  Future<void> prefetch() async {
    try {
      final manifest = await this.manifest();
      await prefetchForVersion(manifest.latestRelease);
    } catch (_) {}
  }

  Future<void> prefetchForVersion(String minecraftVersion) async {
    await Future.wait<void>([
      _ignore(fabricLoaderVersions(NeoRFLoaderKindView.fabric)),
      _ignore(fabricLoaderVersions(NeoRFLoaderKindView.legacyFabric)),
      _ignore(fabricLoaderVersions(NeoRFLoaderKindView.quilt)),
      _ignore(forgeBuilds(minecraftVersion)),
      _ignore(forgePromotions()),
      _ignore(neoforgeBuilds(minecraftVersion)),
    ]);
  }

  Future<void> _ignore(Future<Object?> future) async {
    try {
      await future;
    } catch (_) {}
  }
}
