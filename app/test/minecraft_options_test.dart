import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:neorf_launcher/minecraft_options.dart';
import 'package:path/path.dart' as p;

void main() {
  test(
    'creates Chinese language options for a fresh modern instance',
    () async {
      final directory = await Directory.systemTemp.createTemp('neorf-options-');
      addTearDown(() => directory.delete(recursive: true));
      final changed = await neorfEnsureMinecraftChineseLanguage(
        instanceDirectory: directory.path,
        version: '1.21.1',
        enabled: true,
      );
      expect(changed, isTrue);
      final options = File(p.join(directory.path, 'options.txt'));
      expect(await options.readAsString(), 'lang:zh_cn\n');
    },
  );

  test('uses legacy language casing for old versions', () async {
    final directory = await Directory.systemTemp.createTemp('neorf-options-');
    addTearDown(() => directory.delete(recursive: true));
    await neorfEnsureMinecraftChineseLanguage(
      instanceDirectory: directory.path,
      version: '1.7.10',
      enabled: true,
    );
    expect(
      await File(p.join(directory.path, 'options.txt')).readAsString(),
      'lang:zh_CN\n',
    );
  });

  test('preserves an existing language choice', () async {
    final directory = await Directory.systemTemp.createTemp('neorf-options-');
    addTearDown(() => directory.delete(recursive: true));
    final options = File(p.join(directory.path, 'options.txt'));
    await options.writeAsString('renderDistance:12\nlang:en_us\n');
    final changed = await neorfEnsureMinecraftChineseLanguage(
      instanceDirectory: directory.path,
      version: '1.21.1',
      enabled: true,
    );
    expect(changed, isFalse);
    expect(await options.readAsString(), 'renderDistance:12\nlang:en_us\n');
  });

  test('appends language to existing options without one', () async {
    final directory = await Directory.systemTemp.createTemp('neorf-options-');
    addTearDown(() => directory.delete(recursive: true));
    final options = File(p.join(directory.path, 'options.txt'));
    await options.writeAsString('renderDistance:12\n');
    await neorfEnsureMinecraftChineseLanguage(
      instanceDirectory: directory.path,
      version: '1.21.1',
      enabled: true,
    );
    expect(await options.readAsString(), 'renderDistance:12\nlang:zh_cn\n');
  });

  test('does nothing when disabled', () async {
    final directory = await Directory.systemTemp.createTemp('neorf-options-');
    addTearDown(() => directory.delete(recursive: true));
    final changed = await neorfEnsureMinecraftChineseLanguage(
      instanceDirectory: directory.path,
      version: '1.21.1',
      enabled: false,
    );
    expect(changed, isFalse);
    expect(File(p.join(directory.path, 'options.txt')).existsSync(), isFalse);
  });
}
