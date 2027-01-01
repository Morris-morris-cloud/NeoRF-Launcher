import 'package:flutter_test/flutter_test.dart';
import 'package:neorf_launcher/app_models.dart';

void main() {
  test('splits quoted JVM arguments and escapes', () {
    expect(
      neorfSplitArguments(
        r'-Xmx2G -Dname="Neo RF" -Dpath=C:\\Games "--flag=one two"',
      ),
      <String>[
        r'-Xmx2G',
        '-Dname=Neo RF',
        r'-Dpath=C:\Games',
        '--flag=one two',
      ],
    );
  });

  test('normalizes instance identifiers safely', () {
    expect(
      neorfSafeInstanceId('Neo RF 1.21.1 / Fabric'),
      'neo-rf-1.21.1-fabric',
    );
    expect(neorfValidInstanceId('vanilla-1.20.1'), isTrue);
    expect(neorfValidInstanceId('../other'), isFalse);
    expect(neorfValidInstanceId('a\\b'), isFalse);
  });

  test('round trips launcher settings', () {
    const settings = NeoRFSettings(
      gameRoot: r'C:\Games\NeoRF',
      downloadSource: 'bmclapi',
      downloadConcurrency: 8,
      timeoutSeconds: 45,
      memoryMin: '512M',
      memoryMax: '4G',
      fullscreen: true,
      autoChinese: false,
      jvmArgs: '-XX:+UseG1GC',
      gameArgs: '--demo',
      selectedInstanceId: 'fabric-1.21.1',
      selectedAccountId: 'offline-account',
    );
    final restored = NeoRFSettings.fromJson(
      settings.toJson(),
      fallbackRoot: 'fallback',
    );
    expect(restored.gameRoot, settings.gameRoot);
    expect(restored.downloadSource, 'bmclapi');
    expect(restored.downloadConcurrency, 8);
    expect(restored.fullscreen, isTrue);
    expect(restored.autoChinese, isFalse);
    expect(restored.selectedInstanceId, 'fabric-1.21.1');
  });

  test('round trips instance metadata', () {
    const instance = NeoRFInstanceInfo(
      id: 'fabric-1.21.1',
      name: 'Fabric 1.21.1',
      version: '1.21.1',
      loaderKind: 'fabric',
      loaderBuild: '0.16.9',
      createdAt: '2026-12-26T00:00:00Z',
    );
    final restored = NeoRFInstanceInfo.fromJson(instance.toMetadataJson());
    expect(restored.id, instance.id);
    expect(restored.loaderKind, 'fabric');
    expect(restored.loaderBuild, '0.16.9');
    expect(restored.hasLoader, isTrue);
  });

  test('formats bytes without losing units', () {
    expect(neorfFormatBytes(1536), '1.50 KB');
    expect(neorfFormatBytes(5 * 1024 * 1024), '5.00 MB');
  });
}
