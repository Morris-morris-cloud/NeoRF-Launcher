import 'dart:math' as math;

import 'src/rust/api/types.dart';

const neorfDownloadSources = <String, String>{
  'auto': '自动选择',
  'official': 'Mojang 官方',
  'bmclapi': 'BMC 镜像',
  'hkmirror': 'HK 镜像',
};

const neorfLoaderLabels = <String, String>{
  'vanilla': '原版',
  'fabric': 'Fabric',
  'legacyfabric': 'Legacy Fabric',
  'quilt': 'Quilt',
  'forge': 'Forge',
  'neoforge': 'NeoForge',
};

const neorfAccountKindLabels = <String, String>{
  'offline': '离线账号',
  'microsoft': '微软账号',
  'authlib': '第三方账号',
  'azauth': '第三方账号',
};

String neorfLoaderLabel(String? kind) {
  final normalized = (kind ?? 'vanilla').toLowerCase();
  return neorfLoaderLabels[normalized] ?? kind ?? '原版';
}

NeoRFLoaderKindView? neorfLoaderKindView(String? kind) {
  return switch ((kind ?? '').toLowerCase()) {
    'fabric' => NeoRFLoaderKindView.fabric,
    'legacyfabric' => NeoRFLoaderKindView.legacyFabric,
    'quilt' => NeoRFLoaderKindView.quilt,
    'forge' => NeoRFLoaderKindView.forge,
    'neoforge' => NeoRFLoaderKindView.neoForge,
    _ => null,
  };
}

String neorfAccountKindLabel(NeoRFAccountView account) {
  return neorfAccountKindLabels[account.provider.toLowerCase()] ??
      neorfAccountKindLabels[account.kind.toLowerCase()] ??
      account.provider;
}

String neorfContentKindLabel(String? value) {
  return switch (value?.toLowerCase()) {
    'mod' => 'Mod',
    'modpack' => '整合包',
    'shader' => '光影',
    'resourcepack' || 'resource_pack' || 'resource pack' => '资源包',
    _ => value ?? '内容',
  };
}

List<String> neorfSplitArguments(String text) {
  final result = <String>[];
  final current = StringBuffer();
  String? quote;
  var escaping = false;
  for (final rune in text.runes) {
    final character = String.fromCharCode(rune);
    if (escaping) {
      current.write(character);
      escaping = false;
      continue;
    }
    if (character == '\\') {
      escaping = true;
      continue;
    }
    if (quote != null) {
      if (character == quote) {
        quote = null;
      } else {
        current.write(character);
      }
      continue;
    }
    if (character == '"' || character == "'") {
      quote = character;
    } else if (character.trim().isEmpty) {
      if (current.isNotEmpty) {
        result.add(current.toString());
        current.clear();
      }
    } else {
      current.write(character);
    }
  }
  if (escaping) {
    current.write('\\');
  }
  if (current.isNotEmpty) {
    result.add(current.toString());
  }
  return result;
}

String neorfFormatBytes(num value) {
  var bytes = value.toDouble();
  const units = <String>['B', 'KB', 'MB', 'GB', 'TB'];
  var unit = 0;
  while (bytes.abs() >= 1024 && unit < units.length - 1) {
    bytes /= 1024;
    unit++;
  }
  final digits = unit == 0 || bytes >= 100
      ? 0
      : bytes >= 10
      ? 1
      : 2;
  return '${bytes.toStringAsFixed(digits)} ${units[unit]}';
}

String neorfSafeInstanceId(String input) {
  final ascii = input.toLowerCase().replaceAll(RegExp(r'[^a-z0-9._-]+'), '-');
  final trimmed = ascii.replaceAll(RegExp(r'^[-.]+|[-.]+$'), '');
  if (trimmed.isEmpty || trimmed == '..' || trimmed == '.') {
    return 'neorf-${DateTime.now().millisecondsSinceEpoch}';
  }
  return trimmed.length > 48 ? trimmed.substring(0, 48) : trimmed;
}

bool neorfValidInstanceId(String id) {
  return id.isNotEmpty &&
      id != '.' &&
      id != '..' &&
      !id.contains('/') &&
      !id.contains('\\') &&
      !id.contains('\u0000');
}

class NeoRFInstanceInfo {
  const NeoRFInstanceInfo({
    required this.id,
    required this.name,
    required this.version,
    this.loaderKind,
    this.loaderBuild = 'latest',
    this.loaderPath = './loader',
    this.createdAt = '',
  });

  final String id;
  final String name;
  final String version;
  final String? loaderKind;
  final String loaderBuild;
  final String loaderPath;
  final String createdAt;

  bool get hasLoader => loaderKind != null && loaderKind != 'vanilla';

  NeoRFInstanceInfo copyWith({
    String? id,
    String? name,
    String? version,
    String? loaderKind,
    bool clearLoader = false,
    String? loaderBuild,
    String? loaderPath,
    String? createdAt,
  }) {
    return NeoRFInstanceInfo(
      id: id ?? this.id,
      name: name ?? this.name,
      version: version ?? this.version,
      loaderKind: clearLoader ? null : loaderKind ?? this.loaderKind,
      loaderBuild: loaderBuild ?? this.loaderBuild,
      loaderPath: loaderPath ?? this.loaderPath,
      createdAt: createdAt ?? this.createdAt,
    );
  }

  Map<String, dynamic> toMetadataJson() {
    return <String, dynamic>{
      'schemaVersion': 1,
      'id': id,
      'name': name,
      'version': version,
      'loaderKind': loaderKind,
      'loaderBuild': loaderBuild,
      'loaderPath': loaderPath,
      'createdAt': createdAt,
    };
  }

  factory NeoRFInstanceInfo.fromJson(
    Map<String, dynamic> json, {
    String fallbackId = '',
  }) {
    final loader = json['loaderKind']?.toString().trim();
    return NeoRFInstanceInfo(
      id: (json['id'] ?? fallbackId).toString(),
      name: (json['name'] ?? json['id'] ?? fallbackId).toString(),
      version: (json['version'] ?? '').toString(),
      loaderKind: loader == null || loader.isEmpty || loader == 'vanilla'
          ? null
          : loader.toLowerCase(),
      loaderBuild: (json['loaderBuild'] ?? 'latest').toString(),
      loaderPath: (json['loaderPath'] ?? './loader').toString(),
      createdAt: (json['createdAt'] ?? '').toString(),
    );
  }
}

class NeoRFSettings {
  const NeoRFSettings({
    required this.gameRoot,
    this.downloadSource = 'auto',
    this.downloadConcurrency = 16,
    this.timeoutSeconds = 30,
    this.memoryMin = '1G',
    this.memoryMax = '2G',
    this.screenWidth = 854,
    this.screenHeight = 480,
    this.fullscreen = false,
    this.autoChinese = true,
    this.javaPath = '',
    this.javaVersion = '',
    this.javaKind = '',
    this.jvmArgs = '',
    this.gameArgs = '',
    this.ignoredRaw = '',
    this.customUrl = '',
    this.mcp = '',
    this.intelEnabledMac = false,
    this.ignoreLog4j = false,
    this.bypassOffline = false,
    this.detached = false,
    this.selectedInstanceId = '',
    this.selectedAccountId = '',
  });

  factory NeoRFSettings.defaults(String gameRoot) =>
      NeoRFSettings(gameRoot: gameRoot);

  final String gameRoot;
  final String downloadSource;
  final int downloadConcurrency;
  final int timeoutSeconds;
  final String memoryMin;
  final String memoryMax;
  final int screenWidth;
  final int screenHeight;
  final bool fullscreen;
  final bool autoChinese;
  final String javaPath;
  final String javaVersion;
  final String javaKind;
  final String jvmArgs;
  final String gameArgs;
  final String ignoredRaw;
  final String customUrl;
  final String mcp;
  final bool intelEnabledMac;
  final bool ignoreLog4j;
  final bool bypassOffline;
  final bool detached;
  final String selectedInstanceId;
  final String selectedAccountId;

  NeoRFSettings copyWith({
    String? gameRoot,
    String? downloadSource,
    int? downloadConcurrency,
    int? timeoutSeconds,
    String? memoryMin,
    String? memoryMax,
    int? screenWidth,
    int? screenHeight,
    bool? fullscreen,
    bool? autoChinese,
    String? javaPath,
    String? javaVersion,
    String? javaKind,
    String? jvmArgs,
    String? gameArgs,
    String? ignoredRaw,
    String? customUrl,
    String? mcp,
    bool? intelEnabledMac,
    bool? ignoreLog4j,
    bool? bypassOffline,
    bool? detached,
    String? selectedInstanceId,
    String? selectedAccountId,
  }) {
    return NeoRFSettings(
      gameRoot: gameRoot ?? this.gameRoot,
      downloadSource: downloadSource ?? this.downloadSource,
      downloadConcurrency: downloadConcurrency ?? this.downloadConcurrency,
      timeoutSeconds: timeoutSeconds ?? this.timeoutSeconds,
      memoryMin: memoryMin ?? this.memoryMin,
      memoryMax: memoryMax ?? this.memoryMax,
      screenWidth: screenWidth ?? this.screenWidth,
      screenHeight: screenHeight ?? this.screenHeight,
      fullscreen: fullscreen ?? this.fullscreen,
      autoChinese: autoChinese ?? this.autoChinese,
      javaPath: javaPath ?? this.javaPath,
      javaVersion: javaVersion ?? this.javaVersion,
      javaKind: javaKind ?? this.javaKind,
      jvmArgs: jvmArgs ?? this.jvmArgs,
      gameArgs: gameArgs ?? this.gameArgs,
      ignoredRaw: ignoredRaw ?? this.ignoredRaw,
      customUrl: customUrl ?? this.customUrl,
      mcp: mcp ?? this.mcp,
      intelEnabledMac: intelEnabledMac ?? this.intelEnabledMac,
      ignoreLog4j: ignoreLog4j ?? this.ignoreLog4j,
      bypassOffline: bypassOffline ?? this.bypassOffline,
      detached: detached ?? this.detached,
      selectedInstanceId: selectedInstanceId ?? this.selectedInstanceId,
      selectedAccountId: selectedAccountId ?? this.selectedAccountId,
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'gameRoot': gameRoot,
      'downloadSource': downloadSource,
      'downloadConcurrency': downloadConcurrency,
      'timeoutSeconds': timeoutSeconds,
      'memoryMin': memoryMin,
      'memoryMax': memoryMax,
      'screenWidth': screenWidth,
      'screenHeight': screenHeight,
      'fullscreen': fullscreen,
      'autoChinese': autoChinese,
      'javaPath': javaPath,
      'javaVersion': javaVersion,
      'javaKind': javaKind,
      'jvmArgs': jvmArgs,
      'gameArgs': gameArgs,
      'ignoredRaw': ignoredRaw,
      'customUrl': customUrl,
      'mcp': mcp,
      'intelEnabledMac': intelEnabledMac,
      'ignoreLog4j': ignoreLog4j,
      'bypassOffline': bypassOffline,
      'detached': detached,
      'selectedInstanceId': selectedInstanceId,
      'selectedAccountId': selectedAccountId,
    };
  }

  factory NeoRFSettings.fromJson(
    Map<String, dynamic> json, {
    required String fallbackRoot,
  }) {
    String text(String key, String fallback) {
      final value = json[key];
      return value is String ? value : fallback;
    }

    int integer(String key, int fallback) {
      final value = json[key];
      return value is num ? value.toInt() : fallback;
    }

    bool boolean(String key, bool fallback) {
      final value = json[key];
      return value is bool ? value : fallback;
    }

    return NeoRFSettings(
      gameRoot: text('gameRoot', fallbackRoot),
      downloadSource: text('downloadSource', 'auto'),
      downloadConcurrency: integer('downloadConcurrency', 16),
      timeoutSeconds: integer('timeoutSeconds', 30),
      memoryMin: text('memoryMin', '1G'),
      memoryMax: text('memoryMax', '2G'),
      screenWidth: integer('screenWidth', 854),
      screenHeight: integer('screenHeight', 480),
      fullscreen: boolean('fullscreen', false),
      autoChinese: boolean('autoChinese', true),
      javaPath: text('javaPath', ''),
      javaVersion: text('javaVersion', ''),
      javaKind: text('javaKind', ''),
      jvmArgs: text('jvmArgs', ''),
      gameArgs: text('gameArgs', ''),
      ignoredRaw: text('ignoredRaw', ''),
      customUrl: text('customUrl', ''),
      mcp: text('mcp', ''),
      intelEnabledMac: boolean('intelEnabledMac', false),
      ignoreLog4j: boolean('ignoreLog4j', false),
      bypassOffline: boolean('bypassOffline', false),
      detached: boolean('detached', false),
      selectedInstanceId: text('selectedInstanceId', ''),
      selectedAccountId: text('selectedAccountId', ''),
    );
  }
}

NeoRFLaunchOptionsView neorfBuildLaunchOptions(
  NeoRFSettings settings,
  NeoRFInstanceInfo instance,
) {
  String? optional(String value) {
    final trimmed = value.trim();
    return trimmed.isEmpty ? null : trimmed;
  }

  final javaPath = optional(settings.javaPath);
  final javaVersion = optional(settings.javaVersion);
  final javaKind = optional(settings.javaKind);
  final width = settings.screenWidth > 0 ? settings.screenWidth : null;
  final height = settings.screenHeight > 0 ? settings.screenHeight : null;
  final concurrency = math.min(64, math.max(1, settings.downloadConcurrency));
  final ignored = settings.ignoredRaw
      .split(RegExp(r'[\r\n]+'))
      .map((value) => value.trim())
      .where((value) => value.isNotEmpty)
      .toList(growable: false);

  return NeoRFLaunchOptionsView(
    root: settings.gameRoot.trim(),
    version: instance.version,
    instance: instance.id,
    url: optional(settings.customUrl),
    loaderKind: neorfLoaderKindView(instance.loaderKind),
    loaderBuild: instance.loaderBuild.isEmpty ? 'latest' : instance.loaderBuild,
    loaderPath: instance.loaderPath.isEmpty ? './loader' : instance.loaderPath,
    loaderEnable: instance.hasLoader,
    mcp: optional(settings.mcp),
    verify: false,
    ignored: ignored,
    jvmArgs: neorfSplitArguments(settings.jvmArgs),
    gameArgs: neorfSplitArguments(settings.gameArgs),
    javaPath: javaPath,
    javaVersion: javaVersion,
    javaKind: javaKind,
    memoryMin: settings.memoryMin.trim().isEmpty
        ? '1G'
        : settings.memoryMin.trim(),
    memoryMax: settings.memoryMax.trim().isEmpty
        ? '2G'
        : settings.memoryMax.trim(),
    screenWidth: width,
    screenHeight: height,
    fullscreen: settings.fullscreen,
    downloadConcurrency: math.max(1, concurrency),
    timeoutSecs: BigInt.from(math.max(1, settings.timeoutSeconds)),
    intelEnabledMac: settings.intelEnabledMac,
    ignoreLog4J: settings.ignoreLog4j,
    bypassOffline: settings.bypassOffline,
    detached: settings.detached,
    downloadSource: neorfDownloadSources.containsKey(settings.downloadSource)
        ? settings.downloadSource
        : 'auto',
  );
}

String neorfStatusText(NeoRFProcessStatusView status) {
  if (status.stopping) {
    return '正在停止';
  }
  if (status.running) {
    return '游戏运行中';
  }
  if (status.starting) {
    return '正在加载';
  }
  return switch (status.exitReason) {
    'crashed' => '游戏异常退出',
    'launch_failed' => '启动失败',
    'cancelled' => '启动已取消',
    'normal' => '游戏已退出',
    'stopped' || 'force_stopped' => '游戏已结束',
    _ => '等待启动',
  };
}

String neorfLaunchEventText(NeoRFLaunchEventView event) {
  return switch (event) {
    NeoRFLaunchEventView_AccountUpdated() => '账号信息已更新',
    NeoRFLaunchEventView_Progress(:final element) => '正在下载 $element',
    NeoRFLaunchEventView_Check(:final element) => '正在校验 $element',
    NeoRFLaunchEventView_Resolve(:final done, :final total) =>
      '正在解析加载器 $done/$total',
    NeoRFLaunchEventView_Prepare(:final phase) => switch (phase) {
      'download' => '正在准备所需文件',
      'install-loader' => '正在安装加载器',
      'launch' => '正在准备启动',
      'content-download' => '正在下载内容',
      'content-modpack-files' => '正在解压整合包文件',
      _ => '正在准备',
    },
    NeoRFLaunchEventView_Speed(:final bytesPerSec) =>
      '下载速度 ${neorfFormatBytes(bytesPerSec)}/s',
    NeoRFLaunchEventView_Estimated(:final seconds) =>
      '预计剩余 ${seconds.toStringAsFixed(0)} 秒',
    NeoRFLaunchEventView_Extract(:final element) => '正在解压 $element',
    NeoRFLaunchEventView_Patch(:final line) => line,
    NeoRFLaunchEventView_Error(:final message) => message,
  };
}
