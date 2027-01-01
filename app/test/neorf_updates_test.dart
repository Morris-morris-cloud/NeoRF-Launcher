import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:neorf_launcher/neorf_release.dart';
import 'package:neorf_launcher/neorf_updates.dart';
import 'package:path/path.dart' as p;

void main() {
  test('runtime release version matches pubspec and GitHub repository', () {
    final versionLine = File('pubspec.yaml')
        .readAsLinesSync()
        .firstWhere((line) => line.startsWith('version:'));
    expect(
      versionLine.substring('version:'.length).trim().split('+').first,
      neorfVersion,
    );
    expect(neorfGitHubRepository, 'NeoRF-Studio/NeoRF-Launcher');
  });

  test('compares semantic versions including release candidates', () {
    expect(neorfCompareVersions('0.1.0', '0.1.0-rc.1'), greaterThan(0));
    expect(neorfCompareVersions('0.1.0-rc.2', '0.1.0-rc.1'), greaterThan(0));
    expect(neorfCompareVersions('0.2.0', '0.1.9'), greaterThan(0));
    expect(neorfCompareVersions('1.0.0-alpha.1', '1.0.0-alpha.2'), lessThan(0));
    expect(neorfCompareVersions('0.1.0+3', '0.1.0+8'), 0);
    expect(neorfCompareVersions('v0.1.0', '0.1.0'), 0);
  });

  test('selects release by channel, version and executable asset', () {
    const page =
        'https://github.com/NeoRF-Studio/NeoRF-Launcher/releases/tag/v0.2.0';
    const download =
        'https://github.com/NeoRF-Studio/NeoRF-Launcher/releases/download/v0.2.0/NeoRF.exe';
    final releases = <dynamic>[
      {
        'draft': true,
        'prerelease': false,
        'tag_name': 'v0.3.0',
        'html_url': page,
        'assets': [
          {'name': 'NeoRF.exe', 'browser_download_url': download, 'size': 12},
        ],
      },
      {
        'draft': false,
        'prerelease': true,
        'tag_name': 'v0.2.0-rc.1',
        'html_url': page,
        'assets': [
          {'name': 'NeoRF.exe', 'browser_download_url': download, 'size': 12},
        ],
      },
      {
        'draft': false,
        'prerelease': false,
        'tag_name': 'v0.2.0',
        'html_url': page,
        'assets': [
          {'name': 'NeoRF.zip', 'browser_download_url': download, 'size': 12},
        ],
      },
      {
        'draft': false,
        'prerelease': false,
        'tag_name': 'v0.0.9',
        'html_url': page,
        'assets': [
          {'name': 'NeoRF.exe', 'browser_download_url': download, 'size': 12},
        ],
      },
    ];
    expect(neorfFindUpdateFromReleases(releases, '0.1.0'), isNull);
    final beta = neorfFindUpdateFromReleases(releases, '0.1.0-rc.1');
    expect(beta?.version, '0.2.0-rc.1');
  });

  test(
    'checks GitHub Releases and installs the downloaded executable',
    () async {
      final home = Directory.systemTemp.createTempSync('neorf-update-service-');
      addTearDown(() => home.deleteSync(recursive: true));
      await File(p.join(home.path, 'NeoRF.exe')).writeAsString('old');
      final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
      addTearDown(() async {
        await server.close(force: true);
      });
      final asset = 'http://127.0.0.1:${server.port}/NeoRF.exe';
      server.listen((request) async {
        if (request.uri.path == '/repos/NeoRF-Studio/NeoRF-Launcher/releases') {
          request.response.headers.contentType = ContentType.json;
          request.response.write(
            jsonEncode(<dynamic>[
              {
                'draft': false,
                'prerelease': true,
                'tag_name': 'v0.1.0-rc.2',
                'body': 'test release',
                'html_url': 'http://127.0.0.1:${server.port}/release',
                'published_at': '2027-01-01T00:00:00Z',
                'assets': [
                  {
                    'name': 'NeoRF.exe',
                    'browser_download_url': asset,
                    'size': 7,
                  },
                ],
              },
            ]),
          );
        } else if (request.uri.path == '/NeoRF.exe') {
          request.response.write('new-exe');
        } else {
          request.response.statusCode = HttpStatus.notFound;
        }
        await request.response.close();
      });
      var verifiedContent = '';
      var verifiedVersion = '';
      var verifiedExtension = '';
      final service = GithubNeoRFUpdateService(
        homeDirectory: home,
        apiBaseUrl: Uri.parse('http://127.0.0.1:${server.port}'),
        verifyFile: (file, version) async {
          verifiedContent = await file.readAsString();
          verifiedVersion = version;
          verifiedExtension = p.extension(file.path);
        },
      );

      final checked = await service.checkForUpdate();
      expect(checked.update?.version, '0.1.0-rc.2');
      final progress = <double?>[];
      await service.downloadAndInstall(
        checked.update!,
        onProgress: progress.add,
      );

      expect(progress, isNotEmpty);
      expect(progress.last, 1);
      expect(verifiedContent, 'new-exe');
      expect(verifiedVersion, '0.1.0-rc.2');
      expect(verifiedExtension, '.exe');
      expect(
        await File(p.join(home.path, 'NeoRF.exe')).readAsString(),
        'new-exe',
      );
      expect(
        await Directory(p.join(home.path, 'NeoRF', 'update')).list().isEmpty,
        isTrue,
      );
    },
  );

  test('rejects an unsigned downloaded update', () async {
    if (!Platform.isWindows) {
      return;
    }
    final home = Directory.systemTemp.createTempSync('neorf-update-unsigned-');
    addTearDown(() => home.deleteSync(recursive: true));
    final file = File(p.join(home.path, 'NeoRF.exe'));
    await file.writeAsString('unsigned');
    await expectLater(
      neorfVerifyUpdateFile(file, '0.1.0-rc.1'),
      throwsA(isA<NeoRFUpdateException>()),
    );
  });
}
