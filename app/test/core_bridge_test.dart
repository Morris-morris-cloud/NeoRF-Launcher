import 'package:flutter_test/flutter_test.dart';
import 'package:neorf_launcher/src/rust/api/accounts.dart' as accounts;
import 'package:neorf_launcher/src/rust/api/content.dart' as content;
import 'package:neorf_launcher/src/rust/api/launch.dart' as launch;
import 'package:neorf_launcher/src/rust/api/status.dart' as status;
import 'package:neorf_launcher/src/rust/api/types.dart';
import 'package:neorf_launcher/src/rust/frb_generated.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    await NeoRFRust.init();
  });

  test('initializes the real Rust core', () async {
    final version = await status.neorfCoreVersion();
    final probe = await status.neorfProbe();
    final platform = await status.neorfPlatformInfo();
    expect(version, isNotEmpty);
    expect(probe, contains('NeoRF Core'));
    expect(platform, isNotEmpty);
  });

  test('creates a real offline account and queries process state', () async {
    final account = await accounts.neorfOfflineAccount(username: 'NeoRF_Test');
    expect(account.name, 'NeoRF_Test');
    expect(account.provider, 'offline');
    expect(account.json, isNotEmpty);
    final process = await launch.neorfGameProcessStatus();
    expect(process.running || process.starting || process.stopping, isFalse);
  });

  test('round trips account payload through Windows protection', () async {
    const payload = '{"accounts":[],"selectedAccountId":""}';
    final protected = await accounts.neorfProtectAccountsPayload(
      plaintext: payload,
    );
    expect(protected, isNot(payload));
    final plain = await accounts.neorfUnprotectAccountsPayload(
      payload: protected,
    );
    expect(plain, payload);
  });

  test('launch stream always delivers an explicit failed event', () async {
    final account = await accounts.neorfOfflineAccount(username: 'NeoRF_Test');
    final options = NeoRFLaunchOptionsView(
      root: r'Z:\NeoRF_Missing_Test_Root',
      version: '1.0',
      instance: 'missing',
      loaderBuild: 'latest',
      loaderPath: './loader',
      loaderEnable: false,
      verify: false,
      ignored: <String>[],
      jvmArgs: <String>[],
      gameArgs: <String>[],
      memoryMin: '1G',
      memoryMax: '2G',
      fullscreen: false,
      downloadConcurrency: 1,
      timeoutSecs: BigInt.from(30),
      intelEnabledMac: false,
      ignoreLog4J: false,
      bypassOffline: false,
      detached: false,
    );
    final events = await launch
        .neorfLaunchGameStream(options: options, accountJson: account.json)
        .toList();
    expect(events.last, isA<launch.NeoRFLaunchStreamEvent_Failed>());
  });

  test('installer stream always delivers an explicit failed event', () async {
    final taskId = await launch.neorfStartDownloadTask();
    final options = NeoRFLaunchOptionsView(
      root: r'Z:\NeoRF_Missing_Test_Root',
      version: '1.0',
      instance: 'missing',
      loaderBuild: 'latest',
      loaderPath: './loader',
      loaderEnable: false,
      verify: false,
      ignored: <String>[],
      jvmArgs: <String>[],
      gameArgs: <String>[],
      memoryMin: '1G',
      memoryMax: '2G',
      fullscreen: false,
      downloadConcurrency: 1,
      timeoutSecs: BigInt.from(30),
      intelEnabledMac: false,
      ignoreLog4J: false,
      bypassOffline: false,
      detached: false,
    );
    final events = await launch
        .neorfPrepareInstallStream(
          options: options,
          accountJson: '',
          taskId: taskId,
        )
        .toList();
    expect(events.last, isA<launch.NeoRFInstallerStreamEvent_Failed>());
    await launch.neorfCancelDownloadTask(taskId: taskId);
  });

  test('content stream always delivers an explicit failed event', () async {
    const request = content.NeoRFContentInstallRequest(
      root: r'Z:\NeoRF_Missing_Test_Root',
      projectId: '',
      versionId: '',
      kind: content.NeoRFContentKind.mod,
      downloadConcurrency: 1,
    );
    final events = await content
        .neorfInstallContentStream(request: request)
        .toList();
    expect(events.last, isA<content.NeoRFContentStreamEvent_Failed>());
  });
}
