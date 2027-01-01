import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:path/path.dart' as p;

import 'neorf_release.dart';

class NeoRFUpdateInfo {
  const NeoRFUpdateInfo({
    required this.version,
    required this.tag,
    required this.notes,
    required this.downloadUrl,
    required this.pageUrl,
    this.publishedAt,
    this.size,
  });

  final String version;
  final String tag;
  final String notes;
  final Uri downloadUrl;
  final Uri pageUrl;
  final String? publishedAt;
  final int? size;
}

class NeoRFUpdateCheckResult {
  const NeoRFUpdateCheckResult({this.update});

  final NeoRFUpdateInfo? update;

  bool get available => update != null;
}

class NeoRFUpdateException implements Exception {
  const NeoRFUpdateException(this.message);

  final String message;

  @override
  String toString() => message;
}

typedef NeoRFUpdateProgress = void Function(double? progress);
typedef NeoRFUpdateFileVerifier = Future<void> Function(
  File file,
  String expectedVersion,
);

abstract interface class NeoRFUpdateService {
  Future<NeoRFUpdateCheckResult> checkForUpdate();

  Future<void> downloadAndInstall(
    NeoRFUpdateInfo update, {
    required NeoRFUpdateProgress onProgress,
  });
}

({int major, int minor, int patch, List<String> prerelease}) _neorfVersionParts(
  String value,
) {
  var text = value.trim();
  if (text.startsWith('v') || text.startsWith('V')) {
    text = text.substring(1);
  }
  final plus = text.indexOf('+');
  if (plus >= 0) {
    text = text.substring(0, plus);
  }
  final dash = text.indexOf('-');
  final core = dash >= 0 ? text.substring(0, dash) : text;
  final prerelease = dash >= 0
      ? text.substring(dash + 1).split('.')
      : const <String>[];
  final parts = core.split('.');
  if (parts.length != 3) {
    throw FormatException('无效的版本号：$value');
  }
  return (
    major: int.parse(parts[0]),
    minor: int.parse(parts[1]),
    patch: int.parse(parts[2]),
    prerelease: prerelease,
  );
}

int neorfCompareVersions(String left, String right) {
  final a = _neorfVersionParts(left);
  final b = _neorfVersionParts(right);
  final core = a.major.compareTo(b.major);
  if (core != 0) {
    return core;
  }
  final minor = a.minor.compareTo(b.minor);
  if (minor != 0) {
    return minor;
  }
  final patch = a.patch.compareTo(b.patch);
  if (patch != 0) {
    return patch;
  }
  if (a.prerelease.isEmpty && b.prerelease.isEmpty) {
    return 0;
  }
  if (a.prerelease.isEmpty) {
    return 1;
  }
  if (b.prerelease.isEmpty) {
    return -1;
  }
  final length = a.prerelease.length < b.prerelease.length
      ? a.prerelease.length
      : b.prerelease.length;
  for (var index = 0; index < length; index++) {
    final leftPart = a.prerelease[index];
    final rightPart = b.prerelease[index];
    final leftNumber = int.tryParse(leftPart);
    final rightNumber = int.tryParse(rightPart);
    int result;
    if (leftNumber != null && rightNumber != null) {
      result = leftNumber.compareTo(rightNumber);
    } else if (leftNumber != null) {
      result = -1;
    } else if (rightNumber != null) {
      result = 1;
    } else {
      result = leftPart.compareTo(rightPart);
    }
    if (result != 0) {
      return result;
    }
  }
  return a.prerelease.length.compareTo(b.prerelease.length);
}

NeoRFUpdateInfo? neorfFindUpdateFromReleases(
  List<dynamic> releases,
  String currentVersion,
) {
  final currentIsStable = _neorfVersionParts(currentVersion).prerelease.isEmpty;
  NeoRFUpdateInfo? best;
  for (final raw in releases) {
    if (raw is! Map) {
      continue;
    }
    if (raw['draft'] == true) {
      continue;
    }
    final tag = raw['tag_name'];
    if (tag is! String || tag.trim().isEmpty) {
      continue;
    }
    var version = tag.trim();
    if (version.startsWith('v') || version.startsWith('V')) {
      version = version.substring(1);
    }
    final plus = version.indexOf('+');
    if (plus >= 0) {
      version = version.substring(0, plus);
    }
    try {
      if (currentIsStable &&
          _neorfVersionParts(version).prerelease.isNotEmpty) {
        continue;
      }
      if (neorfCompareVersions(version, currentVersion) <= 0) {
        continue;
      }
      if (best != null && neorfCompareVersions(version, best.version) <= 0) {
        continue;
      }
    } on FormatException {
      continue;
    }
    final assets = raw['assets'];
    if (assets is! List) {
      continue;
    }
    Map<dynamic, dynamic>? asset;
    for (final item in assets) {
      if (item is Map && item['name'] == neorfUpdateAssetName) {
        asset = item;
        break;
      }
    }
    if (asset == null) {
      continue;
    }
    final downloadUrl = asset['browser_download_url'];
    final pageUrl = raw['html_url'];
    if (downloadUrl is! String || pageUrl is! String) {
      continue;
    }
    final download = Uri.tryParse(downloadUrl);
    final page = Uri.tryParse(pageUrl);
    if (download == null || !download.hasScheme || page == null) {
      continue;
    }
    final size = asset['size'];
    best = NeoRFUpdateInfo(
      version: version,
      tag: tag.trim(),
      notes: (raw['body'] ?? '').toString(),
      downloadUrl: download,
      pageUrl: page,
      publishedAt: raw['published_at']?.toString(),
      size: size is num ? size.toInt() : null,
    );
  }
  return best;
}

class GithubNeoRFUpdateService implements NeoRFUpdateService {
  GithubNeoRFUpdateService({
    required this.homeDirectory,
    this.currentVersion = neorfVersion,
    this.repository = neorfGitHubRepository,
    Uri? apiBaseUrl,
    NeoRFUpdateFileVerifier? verifyFile,
  }) : apiBaseUrl = apiBaseUrl ?? Uri(scheme: 'https', host: 'api.github.com'),
       verifyFile = verifyFile ?? neorfVerifyUpdateFile;

  final Directory homeDirectory;
  final String currentVersion;
  final String repository;
  final Uri apiBaseUrl;
  final NeoRFUpdateFileVerifier verifyFile;

  @override
  Future<NeoRFUpdateCheckResult> checkForUpdate() async {
    final client = HttpClient()
      ..connectionTimeout = const Duration(seconds: 15);
    try {
      final uri = apiBaseUrl.replace(
        path: '/repos/$repository/releases',
        queryParameters: const {'per_page': '30'},
      );
      final request = await client
          .getUrl(uri)
          .timeout(const Duration(seconds: 20));
      request.headers.set(
        HttpHeaders.acceptHeader,
        'application/vnd.github+json',
      );
      request.headers.set(HttpHeaders.userAgentHeader, 'NeoRF/$currentVersion');
      request.headers.set('X-GitHub-Api-Version', '2022-11-28');
      final response = await request.close().timeout(
        const Duration(seconds: 20),
      );
      if (response.statusCode == 403 || response.statusCode == 429) {
        throw const NeoRFUpdateException('GitHub 更新检查被限流，请稍后重试');
      }
      if (response.statusCode != 200) {
        throw NeoRFUpdateException(
          'GitHub Releases 请求失败（HTTP ${response.statusCode}）',
        );
      }
      final body = await response
          .transform(utf8.decoder)
          .join()
          .timeout(const Duration(seconds: 20));
      final decoded = jsonDecode(body);
      if (decoded is! List) {
        throw const NeoRFUpdateException('GitHub Releases 返回了无法识别的数据');
      }
      return NeoRFUpdateCheckResult(
        update: neorfFindUpdateFromReleases(decoded, currentVersion),
      );
    } on NeoRFUpdateException {
      rethrow;
    } on TimeoutException {
      throw const NeoRFUpdateException('检查更新超时，请稍后重试');
    } on SocketException {
      throw const NeoRFUpdateException('无法连接 GitHub，请检查网络后重试');
    } catch (error) {
      throw NeoRFUpdateException('检查更新失败：${_neorfErrorText(error)}');
    } finally {
      client.close(force: true);
    }
  }

  @override
  Future<void> downloadAndInstall(
    NeoRFUpdateInfo update, {
    required NeoRFUpdateProgress onProgress,
  }) async {
    if (!Platform.isWindows) {
      throw const NeoRFUpdateException('自动更新仅支持 Windows');
    }
    final target = File(p.join(homeDirectory.path, neorfUpdateAssetName));
    if (!await target.exists()) {
      throw const NeoRFUpdateException('当前运行方式无法替换启动器，请使用发布版 NeoRF.exe');
    }
    final downloadDirectory = Directory(
      p.join(homeDirectory.path, 'NeoRF', 'update'),
    );
    await downloadDirectory.create(recursive: true);
    final safeVersion = update.version.replaceAll(
      RegExp(r'[^0-9A-Za-z._-]'),
      '_',
    );
    final download = File(
      p.join(downloadDirectory.path, 'NeoRF-$safeVersion.download.exe'),
    );
    if (await download.exists()) {
      await download.delete();
    }
    final client = HttpClient()
      ..connectionTimeout = const Duration(seconds: 15);
    try {
      final request = await client
          .getUrl(update.downloadUrl)
          .timeout(const Duration(seconds: 20));
      request.headers.set(HttpHeaders.userAgentHeader, 'NeoRF/$currentVersion');
      final response = await request.close().timeout(
        const Duration(seconds: 30),
      );
      if (response.statusCode != 200) {
        throw NeoRFUpdateException('更新文件下载失败（HTTP ${response.statusCode}）');
      }
      final total = response.contentLength > 0 ? response.contentLength : null;
      var received = 0;
      final sink = download.openWrite();
      try {
        onProgress(total == null ? null : 0);
        await for (final chunk in response.timeout(
          const Duration(seconds: 30),
        )) {
          sink.add(chunk);
          received += chunk.length;
          onProgress(total == null ? null : (received / total).clamp(0.0, 1.0));
        }
      } finally {
        await sink.close();
      }
      onProgress(1);
    } on NeoRFUpdateException {
      await _removeFile(download);
      rethrow;
    } on TimeoutException {
      await _removeFile(download);
      throw const NeoRFUpdateException('下载更新超时，请稍后重试');
    } on SocketException {
      await _removeFile(download);
      throw const NeoRFUpdateException('无法连接 GitHub，请检查网络后重试');
    } catch (error) {
      await _removeFile(download);
      throw NeoRFUpdateException('下载更新失败：${_neorfErrorText(error)}');
    } finally {
      client.close(force: true);
    }
    try {
      await verifyFile(download, update.version);
      await _replaceLauncher(download, target);
    } on NeoRFUpdateException {
      await _removeFile(download);
      rethrow;
    } catch (error) {
      await _removeFile(download);
      throw NeoRFUpdateException('安装更新失败：${_neorfErrorText(error)}');
    }
  }

  Future<void> _replaceLauncher(File download, File target) async {
    final backup = File('${target.path}.old');
    if (await backup.exists()) {
      await backup.delete();
    }
    try {
      await target.rename(backup.path);
    } catch (_) {
      throw const NeoRFUpdateException('无法替换 NeoRF.exe，请关闭其他实例后重试');
    }
    try {
      await download.rename(target.path);
    } catch (_) {
      if (!await target.exists() && await backup.exists()) {
        await backup.rename(target.path);
      }
      throw const NeoRFUpdateException('无法写入新的 NeoRF.exe，请检查目录权限');
    }
    try {
      await backup.delete();
    } catch (_) {}
  }

  Future<void> _removeFile(File file) async {
    try {
      if (await file.exists()) {
        await file.delete();
      }
    } catch (_) {}
  }
}

Future<void> neorfVerifyUpdateFile(File file, String expectedVersion) async {
  if (!Platform.isWindows) {
    throw const NeoRFUpdateException('自动更新仅支持 Windows');
  }
  final systemRoot = Platform.environment['SystemRoot'];
  final executable = systemRoot == null || systemRoot.isEmpty
      ? 'powershell.exe'
      : p.join(
          systemRoot,
          'System32',
          'WindowsPowerShell',
          'v1.0',
          'powershell.exe',
        );
  const script = r'''
$ErrorActionPreference = 'Stop'
$signature = Get-AuthenticodeSignature -LiteralPath $env:NEORF_UPDATE_FILE
if ($signature.Status -ne 'Valid' -or $null -eq $signature.SignerCertificate -or $signature.SignerCertificate.Subject -notmatch '^CN=SignPath Foundation, O=SignPath Foundation, ') { exit 2 }
$info = (Get-Item -LiteralPath $env:NEORF_UPDATE_FILE).VersionInfo
if ($info.ProductName -ne 'NeoRF') { exit 3 }
if ($info.ProductVersion -ne $env:NEORF_UPDATE_VERSION) { exit 4 }
exit 0
''';
  final result = await Process.run(
    executable,
    const [
      '-NoProfile',
      '-NonInteractive',
      '-WindowStyle',
      'Hidden',
      '-Command',
      script,
    ],
    environment: {
      ...Platform.environment,
      'NEORF_UPDATE_FILE': file.path,
      'NEORF_UPDATE_VERSION': expectedVersion,
    },
  );
  if (result.exitCode == 0) {
    return;
  }
  throw NeoRFUpdateException(switch (result.exitCode) {
    2 => '更新文件签名无效或不是 SignPath Foundation 签名',
    3 => '更新文件的产品名称不正确',
    4 => '更新文件版本与发布版本不一致',
    _ => '无法验证更新文件签名',
  });
}

String _neorfErrorText(Object error) {
  final text = error.toString();
  if (text.startsWith('Exception: ')) {
    return text.substring('Exception: '.length);
  }
  return text;
}

enum NeoRFUpdateState {
  idle,
  checking,
  available,
  downloading,
  ready,
  upToDate,
}

class NeoRFUpdateController extends ChangeNotifier {
  NeoRFUpdateController({required this.service});

  final NeoRFUpdateService service;
  NeoRFUpdateInfo? _update;
  NeoRFUpdateState _state = NeoRFUpdateState.idle;
  double? _progress;
  String? _error;
  bool _disposed = false;

  NeoRFUpdateInfo? get update => _update;
  NeoRFUpdateState get state => _state;
  double? get progress => _progress;
  String? get error => _error;

  Future<bool> check({bool silent = false}) async {
    if (_state == NeoRFUpdateState.checking ||
        _state == NeoRFUpdateState.downloading ||
        _state == NeoRFUpdateState.ready) {
      return _update != null;
    }
    _state = NeoRFUpdateState.checking;
    _error = null;
    _notify();
    try {
      final result = await service.checkForUpdate();
      _update = result.update;
      _state = result.available
          ? NeoRFUpdateState.available
          : NeoRFUpdateState.upToDate;
      return result.available;
    } catch (error) {
      _error = _neorfErrorText(error);
      _state = NeoRFUpdateState.idle;
      if (!silent) {
        rethrow;
      }
      return false;
    } finally {
      _notify();
    }
  }

  Future<void> install() async {
    final pending = _update;
    if (pending == null || _state != NeoRFUpdateState.available) {
      return;
    }
    _state = NeoRFUpdateState.downloading;
    _progress = 0;
    _error = null;
    _notify();
    try {
      await service.downloadAndInstall(
        pending,
        onProgress: (progress) {
          _progress = progress;
          _notify();
        },
      );
      _progress = 1;
      _state = NeoRFUpdateState.ready;
    } catch (error) {
      _error = _neorfErrorText(error);
      _state = NeoRFUpdateState.available;
      rethrow;
    } finally {
      _notify();
    }
  }

  void _notify() {
    if (!_disposed) {
      notifyListeners();
    }
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}
