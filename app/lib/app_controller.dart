import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';

import 'app_models.dart';
import 'minecraft_options.dart';
import 'src/rust/api/accounts.dart' as rust_accounts;
import 'src/rust/api/instances.dart' as rust_instances;
import 'src/rust/api/launch.dart' as rust_launch;
import 'src/rust/api/types.dart';

const _idleProcessStatus = NeoRFProcessStatusView(
  running: false,
  stopping: false,
  starting: false,
);

class AppController extends ChangeNotifier {
  AppController({
    Directory? supportDirectory,
    this.portableRoot,
    this.enablePolling = true,
  }) : _supportDirectoryOverride = supportDirectory;

  final Directory? _supportDirectoryOverride;
  final Directory? portableRoot;
  final bool enablePolling;

  late Directory supportDirectory;
  NeoRFSettings settings = const NeoRFSettings(gameRoot: '');
  final List<NeoRFInstanceInfo> instances = <NeoRFInstanceInfo>[];
  final List<NeoRFAccountView> accounts = <NeoRFAccountView>[];
  final List<NeoRFLaunchEventView> launchEvents = <NeoRFLaunchEventView>[];
  final List<String> logs = <String>[];

  NeoRFProcessStatusView processStatus = _idleProcessStatus;
  NeoRFProcessStatusView? lastExitStatus;
  String? startupError;
  String? accountStorageError;
  String? operationError;
  bool initialized = false;
  bool logsLoading = false;
  bool _launchRequested = false;
  bool _launchStreamReturned = false;
  bool _stopPending = false;
  bool _disposed = false;
  Timer? _statusTimer;
  StreamSubscription<rust_launch.NeoRFLaunchStreamEvent>? _launchSubscription;
  BigInt _logOffset = BigInt.zero;
  BigInt _logSession = BigInt.zero;

  bool get isLaunching => _launchRequested || processStatus.starting;
  bool get isRunning => processStatus.running;
  bool get isStopping => _stopPending || processStatus.stopping;
  bool get isBusy => isLaunching || isRunning || isStopping;
  bool get canStart =>
      !isBusy && selectedInstance != null && selectedAccount != null;

  String get statusLabel {
    if (isStopping) {
      return '正在停止';
    }
    if (isRunning) {
      return '游戏运行中';
    }
    if (isLaunching) {
      return '正在加载';
    }
    return neorfStatusText(processStatus);
  }

  NeoRFInstanceInfo? get selectedInstance {
    for (final instance in instances) {
      if (instance.id == settings.selectedInstanceId) {
        return instance;
      }
    }
    return null;
  }

  NeoRFAccountView? get selectedAccount {
    for (final account in accounts) {
      if (account.accountId == settings.selectedAccountId) {
        return account;
      }
    }
    return null;
  }

  String get _settingsPath => p.join(supportDirectory.path, 'settings.json');
  String get _accountsPath => p.join(supportDirectory.path, 'accounts.dat');

  Future<void> initialize() async {
    try {
      final override = Platform.environment['NEORF_DATA_DIR'];
      final directory =
          _supportDirectoryOverride ??
          (override != null && override.trim().isNotEmpty
              ? Directory(override)
              : await getApplicationSupportDirectory());
      supportDirectory = directory;
      await supportDirectory.create(recursive: true);
      final root = portableRoot;
      final fallbackRoot = root == null
          ? p.join(supportDirectory.path, 'games')
          : p.join(root.path, '.minecraft');
      settings = NeoRFSettings.defaults(fallbackRoot);
      final file = File(_settingsPath);
      if (await file.exists()) {
        final decoded = jsonDecode(await file.readAsString());
        if (decoded is Map<String, dynamic>) {
          settings = NeoRFSettings.fromJson(
            decoded,
            fallbackRoot: fallbackRoot,
          );
        }
      }
      if (root != null) {
        await _adoptPortableGameRoot(root);
      } else if (settings.gameRoot.trim().isEmpty) {
        settings = settings.copyWith(gameRoot: fallbackRoot);
      }
      await Directory(settings.gameRoot).create(recursive: true);
      await _loadAccounts();
      await reloadInstances();
      await persistSettings();
      await _refreshProcessStatus();
      if (enablePolling) {
        _statusTimer = Timer.periodic(const Duration(milliseconds: 350), (_) {
          unawaited(_refreshProcessStatus());
        });
      }
      initialized = true;
    } catch (error) {
      startupError = error.toString();
      initialized = true;
      supportDirectory = _supportDirectoryOverride ?? Directory.current;
      if (_supportDirectoryOverride == null) {
        rethrow;
      }
    }
    _notify();
  }

  Future<void> _adoptPortableGameRoot(Directory home) async {
    final target = p.normalize(p.join(home.path, '.minecraft'));
    final stored = settings.gameRoot.trim();
    if (stored.isNotEmpty) {
      final previous = p.normalize(
        p.isRelative(stored) ? p.join(home.path, stored) : stored,
      );
      if (!p.equals(previous, target)) {
        final source = Directory(previous);
        if (await source.exists() && !await Directory(target).exists()) {
          try {
            await source.rename(target);
          } catch (_) {}
        }
      }
    }
    settings = settings.copyWith(gameRoot: target);
  }

  Future<void> _loadAccounts() async {
    final file = File(_accountsPath);
    if (!await file.exists()) {
      return;
    }
    try {
      final protectedPayload = await file.readAsString();
      final plaintext = await rust_accounts.neorfUnprotectAccountsPayload(
        payload: protectedPayload.trim(),
      );
      final decoded = jsonDecode(plaintext);
      if (decoded is! Map<String, dynamic>) {
        return;
      }
      final rawAccounts = decoded['accounts'];
      if (rawAccounts is List) {
        for (final raw in rawAccounts) {
          if (raw is! String || raw.isEmpty) {
            continue;
          }
          final account = await rust_accounts.neorfAccountFromJson(json: raw);
          if (!accounts.any((item) => item.accountId == account.accountId)) {
            accounts.add(account);
          }
        }
      }
      final selected = decoded['selectedAccountId'];
      if (selected is String && selected.isNotEmpty) {
        settings = settings.copyWith(selectedAccountId: selected);
      }
      if (selectedAccount == null && accounts.isNotEmpty) {
        settings = settings.copyWith(
          selectedAccountId: accounts.first.accountId,
        );
      }
    } catch (error) {
      accountStorageError = '无法读取受保护的账号数据：$error';
    }
  }

  Future<void> persistSettings() async {
    final rootPath = settings.gameRoot.trim();
    if (rootPath.isEmpty) {
      return;
    }
    final payload = settings.toJson();
    final root = portableRoot;
    if (root != null &&
        (p.isWithin(root.path, rootPath) || p.equals(root.path, rootPath))) {
      payload['gameRoot'] = p
          .relative(rootPath, from: root.path)
          .replaceAll('\\', '/');
    }
    final file = File(_settingsPath);
    await file.parent.create(recursive: true);
    final temporary = File('${file.path}.tmp');
    await temporary.writeAsString(
      const JsonEncoder.withIndent('  ').convert(payload),
      flush: true,
    );
    if (await file.exists()) {
      await file.delete();
    }
    await temporary.rename(file.path);
  }

  Future<void> persistAccounts() async {
    if (supportDirectory.path.isEmpty) {
      return;
    }
    final file = File(_accountsPath);
    if (accounts.isEmpty) {
      if (await file.exists()) {
        await file.delete();
      }
      accountStorageError = null;
      return;
    }
    try {
      final plaintext = jsonEncode(<String, dynamic>{
        'accounts': accounts
            .map((account) => account.json)
            .toList(growable: false),
        'selectedAccountId': settings.selectedAccountId,
      });
      final protectedPayload = await rust_accounts.neorfProtectAccountsPayload(
        plaintext: plaintext,
      );
      await file.parent.create(recursive: true);
      final temporary = File('${file.path}.tmp');
      await temporary.writeAsString(protectedPayload, flush: true);
      if (await file.exists()) {
        await file.delete();
      }
      await temporary.rename(file.path);
      accountStorageError = null;
    } catch (error) {
      accountStorageError = '无法保存受保护的账号数据：$error';
      _notify();
    }
  }

  Future<void> reloadInstances() async {
    final root = settings.gameRoot.trim();
    final found = <NeoRFInstanceInfo>[];
    if (root.isNotEmpty) {
      final base = Directory(p.join(root, 'instances'));
      if (await base.exists()) {
        await for (final entity in base.list(followLinks: false)) {
          if (entity is! Directory) {
            continue;
          }
          final name = p.basename(entity.path);
          if (!neorfValidInstanceId(name)) {
            continue;
          }
          final metadata = File(p.join(entity.path, '.neorf', 'instance.json'));
          if (!await metadata.exists()) {
            continue;
          }
          try {
            final decoded = jsonDecode(await metadata.readAsString());
            if (decoded is! Map<String, dynamic>) {
              continue;
            }
            final info = NeoRFInstanceInfo.fromJson(decoded, fallbackId: name);
            if (info.id == name && info.version.trim().isNotEmpty) {
              found.add(info);
            }
          } catch (_) {
            continue;
          }
        }
      }
    }
    found.sort((a, b) {
      final byDate = b.createdAt.compareTo(a.createdAt);
      return byDate != 0
          ? byDate
          : a.name.toLowerCase().compareTo(b.name.toLowerCase());
    });
    instances
      ..clear()
      ..addAll(found);
    if (selectedInstance == null) {
      settings = settings.copyWith(
        selectedInstanceId: instances.isEmpty ? '' : instances.first.id,
      );
    }
    _notify();
  }

  Future<void> selectInstance(String? id) async {
    settings = settings.copyWith(selectedInstanceId: id ?? '');
    await persistSettings();
    _notify();
  }

  Future<void> selectAccount(String? id) async {
    settings = settings.copyWith(selectedAccountId: id ?? '');
    await persistSettings();
    await persistAccounts();
    _notify();
  }

  Future<void> upsertInstance(NeoRFInstanceInfo instance) async {
    if (settings.gameRoot.trim().isEmpty) {
      throw const FormatException('请先设置游戏目录');
    }
    if (!neorfValidInstanceId(instance.id) || instance.version.trim().isEmpty) {
      throw const FormatException('实例编号或版本无效');
    }
    final directory = Directory(
      p.join(settings.gameRoot, 'instances', instance.id),
    );
    final metadataDir = Directory(p.join(directory.path, '.neorf'));
    await metadataDir.create(recursive: true);
    final createdAt = instance.createdAt.isEmpty
        ? DateTime.now().toUtc().toIso8601String()
        : instance.createdAt;
    final stored = instance.copyWith(createdAt: createdAt);
    final file = File(p.join(metadataDir.path, 'instance.json'));
    final temporary = File('${file.path}.tmp');
    await temporary.writeAsString(
      const JsonEncoder.withIndent('  ').convert(stored.toMetadataJson()),
      flush: true,
    );
    if (await file.exists()) {
      await file.delete();
    }
    await temporary.rename(file.path);
    await reloadInstances();
    settings = settings.copyWith(selectedInstanceId: stored.id);
    await persistSettings();
    _notify();
  }

  Future<rust_instances.NeoRFInstanceDeleteResult> deleteInstance(
    NeoRFInstanceInfo instance, {
    required bool permanent,
  }) async {
    final result = await rust_instances.neorfDeleteInstance(
      root: settings.gameRoot,
      id: instance.id,
      permanent: permanent,
    );
    if (settings.selectedInstanceId == instance.id) {
      settings = settings.copyWith(selectedInstanceId: '');
    }
    await reloadInstances();
    await persistSettings();
    return result;
  }

  Future<void> updateSettings(NeoRFSettings next) async {
    final previousRoot = settings.gameRoot;
    final previousInstance = settings.selectedInstanceId;
    final previousAccount = settings.selectedAccountId;
    var requestedRoot = next.gameRoot.trim();
    final root = portableRoot;
    if (root != null) {
      requestedRoot = p.normalize(p.join(root.path, '.minecraft'));
    }
    var normalized = next.copyWith(
      gameRoot: requestedRoot,
      downloadConcurrency: math.min(64, math.max(1, next.downloadConcurrency)),
      timeoutSeconds: next.timeoutSeconds < 1 ? 1 : next.timeoutSeconds,
      selectedInstanceId: previousInstance,
      selectedAccountId: previousAccount,
    );
    if (normalized.gameRoot.isEmpty) {
      throw const FormatException('游戏目录不能为空');
    }
    await Directory(normalized.gameRoot).create(recursive: true);
    settings = normalized;
    if (previousRoot != settings.gameRoot) {
      await reloadInstances();
    }
    await persistSettings();
    _notify();
  }

  Future<void> addOrReplaceAccount(NeoRFAccountView account) async {
    final index = accounts.indexWhere(
      (item) => item.accountId == account.accountId,
    );
    if (index == -1) {
      accounts.add(account);
    } else {
      accounts[index] = account;
    }
    if (settings.selectedAccountId.isEmpty || selectedAccount == null) {
      settings = settings.copyWith(selectedAccountId: account.accountId);
    }
    _notify();
    await persistAccounts();
    await persistSettings();
    _notify();
  }

  Future<void> removeAccount(NeoRFAccountView account) async {
    await rust_accounts.neorfAccountForget(accountId: account.accountId);
    accounts.removeWhere((item) => item.accountId == account.accountId);
    if (settings.selectedAccountId == account.accountId) {
      settings = settings.copyWith(
        selectedAccountId: accounts.isEmpty ? '' : accounts.first.accountId,
      );
    }
    await persistAccounts();
    await persistSettings();
    _notify();
  }

  Future<void> startSelected() async {
    if (isBusy) {
      return;
    }
    final instance = selectedInstance;
    final account = selectedAccount;
    if (instance == null) {
      operationError = '还没有可启动的实例，请先安装游戏';
      _notify();
      return;
    }
    if (account == null) {
      operationError = '还没有可用账号，请先添加账号';
      _notify();
      return;
    }
    try {
      await neorfEnsureMinecraftChineseLanguage(
        instanceDirectory: p.join(settings.gameRoot, 'instances', instance.id),
        version: instance.version,
        enabled: settings.autoChinese,
      );
    } catch (_) {}
    operationError = null;
    lastExitStatus = null;
    launchEvents.clear();
    logs.clear();
    _logOffset = BigInt.zero;
    _logSession = BigInt.zero;
    _launchRequested = true;
    _launchStreamReturned = false;
    _stopPending = false;
    _notify();
    final options = neorfBuildLaunchOptions(settings, instance);
    try {
      await _launchSubscription?.cancel();
      final stream = rust_launch.neorfLaunchGameStream(
        options: options,
        accountJson: account.json,
      );
      _launchSubscription = stream.listen(
        _handleLaunchStreamEvent,
        onError: (Object error, StackTrace stackTrace) {
          operationError = error.toString();
        },
        onDone: () {
          _launchStreamReturned = true;
          unawaited(_refreshProcessStatus());
        },
      );
    } catch (error) {
      _launchRequested = false;
      operationError = error.toString();
    }
    _notify();
  }

  void clearOperationError() {
    operationError = null;
    _notify();
  }

  void _handleLaunchStreamEvent(rust_launch.NeoRFLaunchStreamEvent event) {
    switch (event) {
      case rust_launch.NeoRFLaunchStreamEvent_Event(:final event):
        unawaited(_handleLaunchEvent(event));
      case rust_launch.NeoRFLaunchStreamEvent_Completed():
        _launchStreamReturned = true;
        unawaited(_refreshProcessStatus());
      case rust_launch.NeoRFLaunchStreamEvent_Failed(:final message):
        _launchStreamReturned = true;
        _launchRequested = false;
        if (!message.contains('取消')) {
          operationError = message;
        }
        _notify();
    }
  }

  Future<void> _handleLaunchEvent(NeoRFLaunchEventView event) async {
    launchEvents.add(event);
    if (launchEvents.length > 120) {
      launchEvents.removeRange(0, launchEvents.length - 120);
    }
    if (event is NeoRFLaunchEventView_AccountUpdated) {
      await addOrReplaceAccount(event.account);
    }
    if (event is NeoRFLaunchEventView_Error) {
      operationError = event.message;
    }
    _notify();
  }

  Future<void> stopGame() async {
    if (_stopPending || !isBusy) {
      return;
    }
    _stopPending = true;
    _notify();
    try {
      final status = await rust_launch.neorfStopGame();
      _applyStatus(status);
      if (!status.running && !status.stopping && !status.starting) {
        lastExitStatus = status;
        _launchRequested = false;
      }
    } catch (error) {
      operationError = error.toString();
    } finally {
      _stopPending = false;
      _notify();
    }
  }

  Future<void> _refreshProcessStatus() async {
    if (_disposed) {
      return;
    }
    try {
      final status = await rust_launch.neorfGameProcessStatus();
      _applyStatus(status);
    } catch (error) {
      if (startupError == null) {
        startupError = error.toString();
        _notify();
      }
    }
  }

  void _applyStatus(NeoRFProcessStatusView status) {
    final previous = processStatus;
    final active = status.starting || status.running || status.stopping;
    processStatus = status;
    if (previous != status) {
      if (active || (status.running != previous.running)) {
        unawaited(refreshLogs());
      }
    }
    if (!active && status.exitReason != null) {
      lastExitStatus = status;
    }
    if (!active && _launchRequested && _launchStreamReturned) {
      _launchRequested = false;
      _stopPending = false;
      if (status.exitReason != null) {
        if (status.exitReason == 'launch_failed') {
          operationError = status.message ?? '启动失败';
        } else if (status.exitReason == 'crashed') {
          operationError = status.message ?? '游戏异常退出';
        }
      }
    }
    if (previous != status) {
      _notify();
    }
  }

  Future<void> refreshLogs() async {
    if (logsLoading) {
      return;
    }
    logsLoading = true;
    try {
      final page = await rust_launch.neorfGameLogs(
        since: _logOffset,
        limit: 3000,
      );
      if (page.sessionId != _logSession || page.reset) {
        logs.clear();
        _logOffset = BigInt.zero;
        _logSession = page.sessionId;
      }
      if (page.lines.isNotEmpty) {
        logs.addAll(page.lines);
        if (logs.length > 12000) {
          logs.removeRange(0, logs.length - 12000);
        }
      }
      _logOffset = page.nextOffset;
    } catch (_) {
    } finally {
      logsLoading = false;
      _notify();
    }
  }

  Future<String> buildCommandPreview() async {
    final instance = selectedInstance;
    final account = selectedAccount;
    if (instance == null || account == null) {
      throw StateError('请先选择实例和账号');
    }
    final command = await rust_launch.neorfBuildCommandLine(
      options: neorfBuildLaunchOptions(settings, instance),
      accountJson: account.json,
    );
    return command.join('\n');
  }

  Future<void> refreshSelectedAccount({required bool profileOnly}) async {
    final account = selectedAccount;
    if (account == null) {
      throw StateError('没有选中的账号');
    }
    final updated = profileOnly
        ? await rust_accounts.neorfAccountRefreshProfile(
            accountJson: account.json,
          )
        : await rust_accounts.neorfAccountRefresh(accountJson: account.json);
    await addOrReplaceAccount(updated);
  }

  @override
  void dispose() {
    _disposed = true;
    _statusTimer?.cancel();
    unawaited(_launchSubscription?.cancel());
    super.dispose();
  }

  void _notify() {
    if (!_disposed) {
      notifyListeners();
    }
  }
}
