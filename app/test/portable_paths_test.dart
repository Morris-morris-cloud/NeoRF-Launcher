import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:neorf_launcher/app_controller.dart';
import 'package:neorf_launcher/portable_paths.dart';
import 'package:neorf_launcher/src/rust/frb_generated.dart';
import 'package:path/path.dart' as p;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    await NeoRFRust.init();
  });

  test('migrates NeoRFData into NeoRF and .minecraft', () async {
    final home = Directory.systemTemp.createTempSync('neorf-portable-migrate-');
    addTearDown(() => home.delete(recursive: true));
    final runtime = Directory(p.join(home.path, 'NeoRF', 'Runtime'));
    runtime.createSync(recursive: true);
    File(p.join(runtime.path, 'cache.txt')).writeAsStringSync('runtime');
    final legacy = Directory(p.join(home.path, 'NeoRFData'));
    final legacyGames = Directory(p.join(legacy.path, 'games'));
    legacyGames.createSync(recursive: true);
    File(p.join(legacyGames.path, 'marker.txt')).writeAsStringSync('keep');
    File(p.join(legacy.path, 'accounts.dat')).writeAsStringSync('encrypted');
    File(p.join(legacy.path, 'settings.json')).writeAsStringSync(
      jsonEncode(<String, dynamic>{
        'gameRoot': legacyGames.path,
        'memoryMax': '3G',
      }),
    );

    final paths = NeoRFPortablePaths(home);
    await neorfMigrateLegacyPortableData(paths);

    expect(legacy.existsSync(), isFalse);
    expect(
      File(p.join(home.path, 'NeoRF', 'accounts.dat')).readAsStringSync(),
      'encrypted',
    );
    expect(
      File(p.join(home.path, '.minecraft', 'marker.txt')).readAsStringSync(),
      'keep',
    );
    expect(
      File(p.join(home.path, 'NeoRF', 'Runtime', 'cache.txt'))
          .readAsStringSync(),
      'runtime',
    );
    final stored = jsonDecode(
      File(p.join(home.path, 'NeoRF', 'settings.json')).readAsStringSync(),
    ) as Map<String, dynamic>;
    expect(stored['gameRoot'], '.minecraft');
    expect(stored['memoryMax'], '3G');

    await neorfMigrateLegacyPortableData(paths);
    expect(
      File(p.join(home.path, 'NeoRF', 'settings.json')).existsSync(),
      isTrue,
    );
  });

  test('portable controller keeps gameRoot relative to home', () async {
    final home = Directory.systemTemp.createTempSync('neorf-portable-root-');
    addTearDown(() => home.delete(recursive: true));
    final paths = NeoRFPortablePaths(home);
    final controller = AppController(
      supportDirectory: paths.configDirectory,
      portableRoot: home,
      enablePolling: false,
    );
    await controller.initialize();

    final expectedRoot = p.join(home.path, '.minecraft');
    expect(controller.settings.gameRoot, expectedRoot);
    expect(Directory(expectedRoot).existsSync(), isTrue);
    final stored = jsonDecode(
      File(p.join(paths.configDirectory.path, 'settings.json'))
          .readAsStringSync(),
    ) as Map<String, dynamic>;
    expect(stored['gameRoot'], '.minecraft');
    controller.dispose();

    final reloaded = AppController(
      supportDirectory: paths.configDirectory,
      portableRoot: home,
      enablePolling: false,
    );
    await reloaded.initialize();
    expect(reloaded.settings.gameRoot, expectedRoot);
    reloaded.dispose();
  });

  test('relative stored gameRoot resolves against the current home', () async {
    final home = Directory.systemTemp.createTempSync('neorf-portable-move-');
    addTearDown(() => home.delete(recursive: true));
    final paths = NeoRFPortablePaths(home);
    paths.configDirectory.createSync(recursive: true);
    File(p.join(paths.configDirectory.path, 'settings.json')).writeAsStringSync(
      jsonEncode(<String, dynamic>{'gameRoot': '.minecraft'}),
    );
    final controller = AppController(
      supportDirectory: paths.configDirectory,
      portableRoot: home,
      enablePolling: false,
    );
    await controller.initialize();
    expect(controller.settings.gameRoot, p.join(home.path, '.minecraft'));
    controller.dispose();
  });

  test('portable mode fixes gameRoot under the launcher directory', () async {
    final home = Directory.systemTemp.createTempSync('neorf-portable-fixed-');
    addTearDown(() => home.delete(recursive: true));
    final legacy = Directory(p.join(home.path, 'old-games'))..createSync();
    File(p.join(legacy.path, 'marker.txt')).writeAsStringSync('keep');
    final paths = NeoRFPortablePaths(home);
    paths.configDirectory.createSync(recursive: true);
    File(p.join(paths.configDirectory.path, 'settings.json')).writeAsStringSync(
      jsonEncode(<String, dynamic>{'gameRoot': legacy.path, 'memoryMax': '4G'}),
    );
    final controller = AppController(
      supportDirectory: paths.configDirectory,
      portableRoot: home,
      enablePolling: false,
    );
    await controller.initialize();

    final target = p.join(home.path, '.minecraft');
    expect(controller.settings.gameRoot, target);
    expect(File(p.join(target, 'marker.txt')).readAsStringSync(), 'keep');
    expect(legacy.existsSync(), isFalse);
    final stored = jsonDecode(
      File(p.join(paths.configDirectory.path, 'settings.json'))
          .readAsStringSync(),
    ) as Map<String, dynamic>;
    expect(stored['gameRoot'], '.minecraft');
    expect(stored['memoryMax'], '4G');
    await controller.updateSettings(
      controller.settings.copyWith(gameRoot: p.join(home.path, 'other')),
    );
    expect(controller.settings.gameRoot, target);
    controller.dispose();
  });
}
