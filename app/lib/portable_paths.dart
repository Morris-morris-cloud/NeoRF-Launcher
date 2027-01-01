import 'dart:convert';
import 'dart:io';

import 'package:path/path.dart' as p;

class NeoRFPortablePaths {
  NeoRFPortablePaths(this.home);

  final Directory home;

  Directory get configDirectory => Directory(p.join(home.path, 'NeoRF'));
  Directory get gameDirectory => Directory(p.join(home.path, '.minecraft'));

  static NeoRFPortablePaths resolve() {
    final homeOverride = Platform.environment['NEORF_HOME'];
    final home = homeOverride != null && homeOverride.trim().isNotEmpty
        ? Directory(p.normalize(p.absolute(homeOverride.trim())))
        : File(Platform.resolvedExecutable).parent;
    return NeoRFPortablePaths(home);
  }
}

Future<void> neorfMigrateLegacyPortableData(NeoRFPortablePaths paths) async {
  final config = paths.configDirectory;
  final settingsFile = File(p.join(config.path, 'settings.json'));
  final accountsFile = File(p.join(config.path, 'accounts.dat'));
  if (await settingsFile.exists() || await accountsFile.exists()) {
    return;
  }
  for (final legacyName in const ['NeoRFData', '.neorf']) {
    final legacy = Directory(p.join(paths.home.path, legacyName));
    if (!await legacy.exists()) {
      continue;
    }
    await config.create(recursive: true);
    await for (final entity in legacy.list(followLinks: false)) {
      final targetPath = p.join(config.path, p.basename(entity.path));
      if (await FileSystemEntity.type(targetPath, followLinks: false) !=
          FileSystemEntityType.notFound) {
        continue;
      }
      await entity.rename(targetPath);
    }
    try {
      if (await legacy.exists() && await legacy.list().isEmpty) {
        await legacy.delete();
      }
    } catch (_) {}
    final legacyGames = Directory(p.join(config.path, 'games'));
    Map<String, dynamic>? stored;
    String? storedRoot;
    if (await settingsFile.exists()) {
      try {
        final decoded = jsonDecode(await settingsFile.readAsString());
        if (decoded is Map<String, dynamic>) {
          stored = decoded;
          final value = decoded['gameRoot'];
          if (value is String) {
            storedRoot = value;
          }
        }
      } catch (_) {
        stored = null;
      }
    }
    final legacyDefaultRoot = p.normalize(p.join(legacy.path, 'games'));
    final usesLegacyGames =
        storedRoot == null ||
        storedRoot.trim().isEmpty ||
        p.equals(p.normalize(storedRoot.trim()), legacyDefaultRoot);
    if (!usesLegacyGames) {
      return;
    }
    if (await legacyGames.exists() && !await paths.gameDirectory.exists()) {
      await legacyGames.rename(paths.gameDirectory.path);
    }
    if (stored != null) {
      stored['gameRoot'] = '.minecraft';
      await settingsFile.writeAsString(
        const JsonEncoder.withIndent('  ').convert(stored),
        flush: true,
      );
    }
    return;
  }
}
