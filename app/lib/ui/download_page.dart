import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../app_controller.dart';
import '../app_models.dart';
import '../download_metadata_cache.dart';
import '../src/rust/api/content.dart' as rust_content;
import '../src/rust/api/content.dart'
    show
        NeoRFContentInstallRequest,
        NeoRFContentInstallResult,
        NeoRFContentKind,
        NeoRFContentProject,
        NeoRFContentSearchPage,
        NeoRFContentSource,
        NeoRFContentVersionInfo;
import '../src/rust/api/types.dart';
import '../src/rust/api/versions.dart' as rust_versions;
import 'content_filters.dart';
import 'install_task_controller.dart';
import 'neorf_icons.dart';
import 'neorf_loading_card.dart';
import 'neorf_side_page.dart';
import 'neorf_widgets.dart';
import 'smooth_scroll_controller.dart';

class DownloadPage extends StatefulWidget {
  const DownloadPage({super.key, required this.controller, this.installTask});

  final AppController controller;
  final NeoRFInstallTaskController? installTask;

  @override
  State<DownloadPage> createState() => _DownloadPageState();
}

class _DownloadPageState extends State<DownloadPage> {
  int _selection = 0;
  final Set<int> _visitedSections = <int>{0};
  late final NeoRFInstallTaskController _installTask;
  late final bool _ownsInstallTask;
  late final NeoRFDownloadMetadataCache _metadata;
  final _installerKey = GlobalKey<_GameInstallerPanelState>();

  @override
  void initState() {
    super.initState();
    _ownsInstallTask = widget.installTask == null;
    _installTask =
        widget.installTask ??
        NeoRFInstallTaskController(controller: widget.controller);
    _metadata = NeoRFDownloadMetadataCache();
    unawaited(_metadata.prefetch());
  }

  @override
  void dispose() {
    if (_ownsInstallTask) {
      _installTask.dispose();
    }
    super.dispose();
  }

  void _select(int value) {
    if (_selection != value) {
      setState(() {
        _selection = value;
        _visitedSections.add(value);
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return NeoRFSidePage(
      sidebar: _DownloadSidebar(
        selection: _selection,
        onSelected: _select,
        onRefreshInstaller: () {
          _installerKey.currentState?._refreshManifest();
        },
      ),
      child: IndexedStack(
        index: _selection,
        sizing: StackFit.expand,
        children: [
          _GameInstallerPanel(
            key: _installerKey,
            controller: widget.controller,
            task: _installTask,
            metadata: _metadata,
          ),
          if (_visitedSections.contains(1))
            _ContentCenterPanel(
              key: const ValueKey(NeoRFContentKind.mod),
              controller: widget.controller,
              kind: NeoRFContentKind.mod,
              metadata: _metadata,
              task: _installTask,
            )
          else
            const SizedBox.shrink(),
          if (_visitedSections.contains(2))
            _ContentCenterPanel(
              key: const ValueKey(NeoRFContentKind.modpack),
              controller: widget.controller,
              kind: NeoRFContentKind.modpack,
              metadata: _metadata,
              task: _installTask,
            )
          else
            const SizedBox.shrink(),
          if (_visitedSections.contains(3))
            _ContentCenterPanel(
              key: const ValueKey(NeoRFContentKind.shader),
              controller: widget.controller,
              kind: NeoRFContentKind.shader,
              metadata: _metadata,
              task: _installTask,
            )
          else
            const SizedBox.shrink(),
          if (_visitedSections.contains(4))
            _ContentCenterPanel(
              key: const ValueKey(NeoRFContentKind.resourcePack),
              controller: widget.controller,
              kind: NeoRFContentKind.resourcePack,
              metadata: _metadata,
              task: _installTask,
            )
          else
            const SizedBox.shrink(),
        ],
      ),
    );
  }
}

class _DownloadSidebar extends StatelessWidget {
  const _DownloadSidebar({
    required this.selection,
    required this.onSelected,
    required this.onRefreshInstaller,
  });

  final int selection;
  final ValueChanged<int> onSelected;
  final VoidCallback onRefreshInstaller;

  @override
  Widget build(BuildContext context) {
    const entries = <({String label, String icon})>[
      (label: '游戏下载', icon: NeoRFLucideIcons.box),
      (label: 'Mod', icon: NeoRFLucideIcons.puzzle),
      (label: '整合包', icon: NeoRFLucideIcons.package),
      (label: '光影', icon: NeoRFLucideIcons.sun),
      (label: '资源包', icon: NeoRFLucideIcons.image),
    ];
    return NeoRFSidebarCard(
      groups: [
        NeoRFSidebarGroup(
          label: '官方资源',
          items: [
            NeoRFSidebarItem(
              label: entries[0].label,
              icon: entries[0].icon,
              selected: selection == 0,
              onTap: () => onSelected(0),
              trailing: selection == 0
                  ? NeoRFSidebarAction(
                      tooltip: '刷新版本清单',
                      onPressed: onRefreshInstaller,
                    )
                  : null,
            ),
          ],
        ),
        NeoRFSidebarGroup(
          label: '社区资源',
          items: [
            for (var index = 1; index < entries.length; index++)
              NeoRFSidebarItem(
                label: entries[index].label,
                icon: entries[index].icon,
                selected: selection == index,
                onTap: () => onSelected(index),
              ),
          ],
        ),
      ],
    );
  }
}

class _LabeledDropdown<T> extends StatelessWidget {
  const _LabeledDropdown({
    required this.label,
    required this.value,
    required this.items,
    required this.onChanged,
    this.hint,
    this.enabled = true,
    this.maxHeight = 360,
  });

  final String label;
  final T? value;
  final List<DropdownMenuItem<T>> items;
  final ValueChanged<T?>? onChanged;
  final String? hint;
  final bool enabled;
  final double maxHeight;

  @override
  Widget build(BuildContext context) {
    return InputDecorator(
      decoration: InputDecoration(
        labelText: label,
        enabled: enabled,
        contentPadding: const EdgeInsets.symmetric(horizontal: 12, vertical: 4),
      ),
      child: DropdownButtonHideUnderline(
        child: DropdownButton<T>(
          value: value,
          isExpanded: true,
          isDense: false,
          menuMaxHeight: maxHeight,
          hint: hint == null ? null : Text(hint!),
          items: items,
          onChanged: enabled ? onChanged : null,
          icon: const NeoRFIcon(
            icon: NeoRFLucideIcons.chevronDown,
            color: NeoRFColors.textMuted,
          ),
          style: Theme.of(context).textTheme.bodyMedium?.copyWith(
            fontSize: 14,
            fontWeight: FontWeight.w500,
            color: enabled ? NeoRFColors.textPrimary : NeoRFColors.textMuted,
          ),
        ),
      ),
    );
  }
}

class _GameInstallerPanel extends StatefulWidget {
  const _GameInstallerPanel({
    super.key,
    required this.controller,
    required this.task,
    required this.metadata,
  });

  final AppController controller;
  final NeoRFInstallTaskController task;
  final NeoRFDownloadMetadataCache metadata;

  @override
  State<_GameInstallerPanel> createState() => _GameInstallerPanelState();
}

class _GameInstallerPanelState extends State<_GameInstallerPanel> {
  final _name = TextEditingController();
  final _scroll = NeoRFSmoothScrollController();
  final _configScroll = NeoRFSmoothScrollController();
  NeoRFVersionManifestView? _manifest;
  bool _loadingManifest = false;
  String? _manifestError;
  String? _selectedVersion;
  String? _selectedVersionKind;
  String _loader = 'vanilla';
  String? _expandedLoader;
  String? _selectedBuild;
  List<_InstallerBuildOption> _builds = <_InstallerBuildOption>[];
  bool _loadingBuilds = false;
  String? _buildError;
  int _buildRequest = 0;
  bool _configuring = false;
  bool _starting = false;
  bool _taskRunning = false;
  bool _taskVisible = false;
  bool _showBackToTop = false;
  String? _installError;

  @override
  void initState() {
    super.initState();
    _taskRunning = widget.task.running;
    _taskVisible = widget.task.visible;
    widget.task.addListener(_onTaskChanged);
    _scroll.addListener(_onScrollChanged);
    _configScroll.addListener(_onScrollChanged);
    final cached = widget.metadata.cachedManifest;
    if (cached != null) {
      _applyManifest(cached);
      unawaited(widget.metadata.prefetchForVersion(cached.latestRelease));
    } else {
      unawaited(_loadManifest());
    }
  }

  @override
  void didUpdateWidget(covariant _GameInstallerPanel oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.task != widget.task) {
      oldWidget.task.removeListener(_onTaskChanged);
      widget.task.addListener(_onTaskChanged);
      _taskRunning = widget.task.running;
      _taskVisible = widget.task.visible;
    }
  }

  @override
  void dispose() {
    widget.task.removeListener(_onTaskChanged);
    _scroll.removeListener(_onScrollChanged);
    _configScroll.removeListener(_onScrollChanged);
    _name.dispose();
    _scroll.dispose();
    _configScroll.dispose();
    super.dispose();
  }

  void _onTaskChanged() {
    final running = widget.task.running;
    final visible = widget.task.visible;
    if ((running != _taskRunning || visible != _taskVisible) && mounted) {
      setState(() {
        _taskRunning = running;
        _taskVisible = visible;
      });
    }
  }

  void _onScrollChanged() {
    if (!mounted) {
      return;
    }
    final controller = _configuring ? _configScroll : _scroll;
    if (!controller.hasClients) {
      return;
    }
    final position = controller.position;
    final threshold = position.viewportDimension + (_showBackToTop ? 0 : 700);
    final visible = position.pixels > threshold;
    if (visible != _showBackToTop) {
      setState(() => _showBackToTop = visible);
    }
  }

  void _backToTop() {
    final controller = _configuring ? _configScroll : _scroll;
    controller.scrollToTopAnimated();
  }

  void _scrollToTop() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && _scroll.hasClients) {
        _scroll.jumpTo(0);
      }
      if (mounted && _configScroll.hasClients) {
        _configScroll.jumpTo(0);
      }
    });
  }

  void _refreshManifest() {
    if (_loadingManifest || _starting || _taskRunning) {
      return;
    }
    unawaited(_loadManifest(forceRefresh: true));
  }

  void _applyManifest(NeoRFVersionManifestView manifest) {
    _manifest = manifest;
    _selectedVersion = null;
    _selectedVersionKind = null;
    _name.text = manifest.latestRelease;
  }

  Future<void> _loadManifest({bool forceRefresh = false}) async {
    setState(() {
      _loadingManifest = true;
      _manifestError = null;
    });
    try {
      final manifest = forceRefresh
          ? await widget.metadata.refreshManifest()
          : await widget.metadata.manifest();
      if (!mounted) {
        return;
      }
      setState(() => _applyManifest(manifest));
    } catch (error) {
      if (mounted) {
        setState(() => _manifestError = neorfErrorMessage(error));
      }
    } finally {
      if (mounted) {
        setState(() => _loadingManifest = false);
      }
    }
  }

  void _openVersionConfig(NeoRFVersionSummary version) {
    if (_starting || _taskRunning) {
      return;
    }
    _buildRequest++;
    setState(() {
      _selectedVersion = version.id;
      _selectedVersionKind = _installerVersionCategory(version);
      _loader = 'vanilla';
      _expandedLoader = null;
      _selectedBuild = null;
      _builds = <_InstallerBuildOption>[];
      _buildError = null;
      _loadingBuilds = false;
      _installError = null;
      _configuring = true;
      _showBackToTop = false;
      _name.text = version.id;
    });
    _scrollToTop();
    unawaited(widget.metadata.prefetchForVersion(version.id));
  }

  void _cancelSelection() {
    if (_starting) {
      return;
    }
    _buildRequest++;
    setState(() {
      _configuring = false;
      _selectedVersion = null;
      _selectedVersionKind = null;
      _loader = 'vanilla';
      _expandedLoader = null;
      _selectedBuild = null;
      _builds = <_InstallerBuildOption>[];
      _buildError = null;
      _loadingBuilds = false;
      _installError = null;
      _showBackToTop = false;
      _name.clear();
    });
    _scrollToTop();
  }

  void _toggleLoader(String loader) {
    if (_starting) {
      return;
    }
    if (_expandedLoader == loader) {
      _buildRequest++;
      setState(() {
        _expandedLoader = null;
        _loadingBuilds = false;
      });
      return;
    }
    final request = ++_buildRequest;
    setState(() {
      _expandedLoader = loader;
      _builds = <_InstallerBuildOption>[];
      _buildError = null;
      _loadingBuilds = false;
      _installError = null;
    });
    unawaited(_loadBuilds(loader, request));
  }

  void _selectBuild(_InstallerBuildOption build) {
    final loader = _expandedLoader;
    if (loader == null || _starting) {
      return;
    }
    setState(() {
      _loader = loader;
      _selectedBuild = build.version;
      _expandedLoader = null;
      _installError = null;
    });
    _setNameFromParts();
  }

  void _clearLoader() {
    if (_starting) {
      return;
    }
    final version = _selectedVersion;
    _buildRequest++;
    setState(() {
      _loader = 'vanilla';
      _expandedLoader = null;
      _selectedBuild = null;
      _builds = <_InstallerBuildOption>[];
      _buildError = null;
      _loadingBuilds = false;
      _installError = null;
      if (version != null) {
        _name.text = version;
      }
    });
  }

  Future<void> _loadBuilds(String loader, int request) async {
    final version = _selectedVersion;
    if (loader == 'vanilla' || version == null || version.isEmpty) {
      return;
    }
    setState(() {
      if (request == _buildRequest) {
        _loadingBuilds = true;
        _buildError = null;
      }
    });
    try {
      final builds = <_InstallerBuildOption>[];
      switch (loader) {
        case 'fabric':
        case 'legacyfabric':
        case 'quilt':
          final kind = neorfLoaderKindView(loader);
          if (kind == null) {
            throw StateError('无效的加载器');
          }
          final loaderBuilds = await widget.metadata.fabricLoaderVersions(kind);
          for (final item in loaderBuilds) {
            builds.add((
              version: item.version.replaceAll('+build', ''),
              info: item.stable ? '稳定版' : '测试版',
            ));
          }
          builds.sort((a, b) => _compareInstallerBuilds(b.version, a.version));
        case 'forge':
          final forgeBuildsFuture = widget.metadata.forgeBuilds(version);
          final promotionsFuture = widget.metadata.forgePromotions();
          final forgeResults = await Future.wait<Object>([
            forgeBuildsFuture,
            promotionsFuture,
          ]);
          final forgeBuilds = forgeResults[0] as List<String>;
          final promotions = forgeResults[1] as List<(String, String)>;
          final recommended = <String>{};
          for (final item in promotions) {
            if (item.$1.startsWith('$version-')) {
              recommended.add(item.$1.substring(version.length + 1));
            }
          }
          forgeBuilds.sort((a, b) => _compareInstallerBuilds(b, a));
          for (var index = 0; index < forgeBuilds.length; index++) {
            final build = forgeBuilds[index];
            final suffix = build.startsWith('$version-')
                ? build.substring(version.length + 1)
                : build;
            builds.add((
              version: build,
              info: recommended.contains(suffix)
                  ? '推荐版'
                  : index == 0
                  ? '最新版'
                  : '',
            ));
          }
        case 'neoforge':
          final candidates = await widget.metadata.neoforgeBuilds(version);
          for (final candidate in candidates) {
            builds.add((
              version: candidate,
              info: candidate.toLowerCase().contains('beta') ? '测试版' : '稳定版',
            ));
          }
          builds.sort((a, b) => _compareInstallerBuilds(b.version, a.version));
      }
      if (!mounted || request != _buildRequest) {
        return;
      }
      setState(() {
        _builds = builds;
        _buildError = builds.isEmpty ? '没有找到适用于当前版本的构建' : null;
      });
    } catch (error) {
      if (mounted && request == _buildRequest) {
        setState(() => _buildError = neorfErrorMessage(error));
      }
    } finally {
      if (mounted && request == _buildRequest) {
        setState(() => _loadingBuilds = false);
      }
    }
  }

  void _setNameFromParts() {
    final version = _selectedVersion;
    if (version == null) {
      return;
    }
    final suffix = _loader == 'vanilla' ? '' : ' ${neorfLoaderLabel(_loader)}';
    _name.text = '$version$suffix';
  }

  Future<void> _startInstall() async {
    final version = _selectedVersion;
    if (version == null || _starting || _taskRunning) {
      return;
    }
    final name = _name.text.trim();
    if (name.isEmpty) {
      setState(() => _installError = '请输入实例名称');
      return;
    }
    if (_loader != 'vanilla' &&
        (_selectedBuild == null || _selectedBuild!.isEmpty)) {
      setState(() => _installError = '请选择加载器构建版本');
      return;
    }
    if (widget.controller.settings.gameRoot.trim().isEmpty) {
      setState(() => _installError = '请先在设置中填写游戏目录');
      return;
    }
    final id = neorfSafeInstanceId(name);
    if (widget.controller.instances.any((item) => item.id == id)) {
      setState(() => _installError = '同名实例已经存在，请更换实例名称，或到设置中管理该实例');
      return;
    }
    setState(() {
      _starting = true;
      _installError = null;
    });
    try {
      final instance = NeoRFInstanceInfo(
        id: id,
        name: name,
        version: version,
        loaderKind: _loader == 'vanilla' ? null : _loader,
        loaderBuild: _loader == 'vanilla' ? 'latest' : _selectedBuild!,
        createdAt: DateTime.now().toUtc().toIso8601String(),
      );
      await widget.controller.upsertInstance(instance);
      final started = await widget.task.start(instance);
      if (!mounted) {
        return;
      }
      if (started) {
        setState(() {
          _starting = false;
          _configuring = false;
          _showBackToTop = false;
          _selectedVersion = null;
          _selectedVersionKind = null;
          _loader = 'vanilla';
          _expandedLoader = null;
          _selectedBuild = null;
          _builds = <_InstallerBuildOption>[];
          _buildError = null;
          _loadingBuilds = false;
          _buildRequest++;
          _installError = null;
          _name.clear();
        });
        _scrollToTop();
      } else {
        setState(() {
          _starting = false;
          _installError = widget.task.error ?? '无法开始下载';
        });
      }
    } catch (error) {
      if (mounted) {
        setState(() {
          _starting = false;
          _installError = neorfErrorMessage(error);
        });
      }
    }
  }

  Widget _catalogPage(BuildContext context) {
    final versions = _manifest?.versions ?? const <NeoRFVersionSummary>[];
    final grouped = <String, List<NeoRFVersionSummary>>{};
    for (final version in versions) {
      grouped
          .putIfAbsent(_installerVersionCategory(version), () => [])
          .add(version);
    }
    for (final group in grouped.values) {
      group.sort((a, b) => b.releaseTime.compareTo(a.releaseTime));
    }
    final releases = grouped['release'] ?? const <NeoRFVersionSummary>[];
    NeoRFVersionSummary? latestRelease;
    final latestId = _manifest?.latestRelease;
    for (final version in releases) {
      if (version.id == latestId) {
        latestRelease = version;
        break;
      }
    }
    latestRelease ??= releases.isEmpty ? null : releases.first;
    final disabled = _starting || _taskRunning;
    final slivers = <Widget>[];
    if (_loadingManifest) {
      slivers.add(
        const SliverToBoxAdapter(
          child: Padding(
            padding: EdgeInsets.only(top: 8, bottom: 8),
            child: NeoRFLoadingLine(label: '正在获取 Mojang 版本清单'),
          ),
        ),
      );
    }
    if (_manifestError != null) {
      slivers.add(
        SliverToBoxAdapter(
          child: Padding(
            padding: const EdgeInsets.only(top: 12),
            child: NeoRFNotice(
              message: _manifestError!,
              kind: NeoRFNoticeKind.error,
            ),
          ),
        ),
      );
    }
    if (_manifest != null) {
      if (latestRelease != null) {
        final date = _installerReleaseDate(latestRelease.releaseTime);
        final info = date.isEmpty ? '最新正式版' : '最新正式版，发布于 $date';
        slivers.add(
          _InstallerVersionSection(
            key: const ValueKey('installer-section-latest'),
            label: '最新版本',
            category: 'release',
            versions: [latestRelease],
            initiallyExpanded: true,
            subtitleFor: (_) => info,
            enabled: !disabled,
            onSelected: _openVersionConfig,
          ),
        );
      }
      for (final (category, label) in <(String, String)>[
        ('release', '正式版'),
        ('snapshot', '预览版'),
        ('old', '远古版'),
        ('special', '愚人节版'),
      ]) {
        final group = grouped[category];
        if (group == null || group.isEmpty) {
          continue;
        }
        slivers.add(
          _InstallerVersionSection(
            key: ValueKey('installer-section-$category'),
            label: label,
            category: category,
            versions: group,
            enabled: !disabled,
            onSelected: _openVersionConfig,
          ),
        );
      }
    }
    slivers.add(const SliverToBoxAdapter(child: SizedBox(height: 8)));
    return CustomScrollView(controller: _scroll, slivers: slivers);
  }

  Widget _configPage(BuildContext context) {
    const loaders = <String>[
      'forge',
      'neoforge',
      'fabric',
      'legacyfabric',
      'quilt',
    ];
    final actionTextStyle = Theme.of(context).textTheme.labelLarge
        ?.copyWith(fontSize: 14, fontWeight: FontWeight.w600);
    return Stack(
      clipBehavior: Clip.none,
      children: [
        Positioned.fill(
          child: SingleChildScrollView(
            controller: _configScroll,
            padding: const EdgeInsets.only(bottom: 92),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                NeoRFCard(
                  padding: const EdgeInsets.fromLTRB(6, 5, 6, 5),
                  child: Row(
                    children: [
                      SizedBox(
                        width: 36,
                        height: 36,
                        child: IconButton(
                          key: const ValueKey('installer-back'),
                          padding: EdgeInsets.zero,
                          tooltip: '返回版本列表',
                          onPressed: _starting ? null : _cancelSelection,
                          icon: const NeoRFIcon(
                            icon: NeoRFLucideIcons.arrowLeft,
                            size: 20,
                          ),
                        ),
                      ),
                      const SizedBox(width: 2),
                      _InstallerAssetIcon(
                        path: _installerVersionIcon(_selectedVersionKind ?? ''),
                        size: 32,
                      ),
                      const SizedBox(width: 12),
                      Expanded(
                        child: TextField(
                          key: const ValueKey('installer-name'),
                          controller: _name,
                          enabled: !_starting,
                          style: const TextStyle(
                            color: NeoRFColors.textPrimary,
                            fontSize: 15,
                            fontWeight: FontWeight.w500,
                          ),
                          decoration: const InputDecoration(
                            hintText: '实例名称',
                            filled: false,
                            isDense: true,
                            border: InputBorder.none,
                            enabledBorder: InputBorder.none,
                            focusedBorder: InputBorder.none,
                            disabledBorder: InputBorder.none,
                            contentPadding: EdgeInsets.symmetric(
                              horizontal: 6,
                              vertical: 10,
                            ),
                          ),
                          onSubmitted: (_) => unawaited(_startInstall()),
                        ),
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: 12),
                for (var index = 0; index < loaders.length; index++) ...[
                  _InstallerLoaderCard(
                    label: neorfLoaderLabel(loaders[index]),
                    iconPath: _installerLoaderIcon(loaders[index]),
                    expanded: _expandedLoader == loaders[index],
                    selectedBuild: _loader == loaders[index]
                        ? _selectedBuild
                        : null,
                    onToggle: _starting
                        ? null
                        : () => _toggleLoader(loaders[index]),
                    onClear: _loader == loaders[index] ? _clearLoader : null,
                    child: _expandedLoader == loaders[index]
                        ? _loaderExpandedContent(context, loaders[index])
                        : const SizedBox.shrink(),
                  ),
                  if (index < loaders.length - 1) const SizedBox(height: 10),
                ],
              ],
            ),
          ),
        ),
        if (_installError != null)
          Positioned(
            left: 24,
            right: 24,
            bottom: 72,
            child: NeoRFNotice(
              message: _installError!,
              kind: NeoRFNoticeKind.error,
            ),
          ),
        Positioned(
          left: 0,
          right: 0,
          bottom: 14,
          child: Center(
            child: FilledButton.icon(
              key: const ValueKey('installer-download'),
              onPressed: _starting ? null : () => unawaited(_startInstall()),
              style: FilledButton.styleFrom(
                minimumSize: const Size(124, 44),
                padding: const EdgeInsets.symmetric(
                  horizontal: 16,
                  vertical: 12,
                ),
                textStyle: actionTextStyle,
                side: const BorderSide(color: NeoRFColors.accent),
                elevation: 0,
                shadowColor: Colors.transparent,
              ),
              icon: _starting
                  ? const SizedBox(
                      width: 17,
                      height: 17,
                      child: CircularProgressIndicator(
                        strokeWidth: 2,
                        color: Colors.white,
                      ),
                    )
                  : const NeoRFIcon(icon: NeoRFLucideIcons.download, size: 18),
              label: Text(_starting ? '正在准备' : '开始下载'),
            ),
          ),
        ),
      ],
    );
  }

  Widget _loaderExpandedContent(BuildContext context, String loader) {
    final children = <Widget>[];
    if (_loadingBuilds && _builds.isEmpty) {
      children.add(
        Padding(
          padding: const EdgeInsets.fromLTRB(6, 4, 6, 8),
          child: NeoRFLoadingLine(
            label: '正在获取 ${neorfLoaderLabel(loader)} 版本列表',
          ),
        ),
      );
    }
    if (_buildError != null) {
      children.add(
        Padding(
          padding: const EdgeInsets.only(bottom: 6),
          child: NeoRFNotice(
            message: _buildError!,
            kind: NeoRFNoticeKind.warning,
          ),
        ),
      );
    }
    if (_builds.isNotEmpty) {
      final hasPinned = loader == 'forge' || loader == 'neoforge';
      if (hasPinned) {
        children.add(
          _InstallerBuildTile(
            option: _builds.first,
            iconPath: _installerLoaderIcon(loader),
            info: _installerPinnedBuildInfo(_builds.first),
            onTap: _starting ? null : () => _selectBuild(_builds.first),
          ),
        );
        children.add(
          Padding(
            padding: const EdgeInsets.fromLTRB(6, 10, 6, 4),
            child: Text(
              '全部版本 (${_builds.length})',
              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                color: NeoRFColors.textPrimary,
                fontWeight: FontWeight.w600,
              ),
            ),
          ),
        );
      }
      for (final build in _builds) {
        children.add(
          _InstallerBuildTile(
            key: ValueKey('installer-build-$loader-${build.version}'),
            option: build,
            iconPath: _installerLoaderIcon(loader),
            selected: _loader == loader && _selectedBuild == build.version,
            onTap: _starting ? null : () => _selectBuild(build),
          ),
        );
      }
      if (_loadingBuilds) {
        children.add(
          const Padding(
            padding: EdgeInsets.only(top: 8),
            child: LinearProgressIndicator(minHeight: 2),
          ),
        );
      }
    } else if (!_loadingBuilds && _buildError == null) {
      children.add(
        const Padding(
          padding: EdgeInsets.fromLTRB(6, 4, 6, 8),
          child: Text(
            '暂无可用版本',
            style: TextStyle(color: NeoRFColors.textMuted, fontSize: 13),
          ),
        ),
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: children,
    );
  }

  @override
  Widget build(BuildContext context) {
    final initialLoading = _loadingManifest && _manifest == null;
    final switcher = AnimatedSwitcher(
      duration: const Duration(milliseconds: 260),
      switchInCurve: Curves.easeOutCubic,
      switchOutCurve: Curves.easeInCubic,
      layoutBuilder: (currentChild, previousChildren) => Stack(
        alignment: Alignment.topCenter,
        children: [...previousChildren, ?currentChild],
      ),
      transitionBuilder: (child, animation) {
        final slide = Tween<Offset>(
          begin: const Offset(0.06, 0),
          end: Offset.zero,
        ).animate(animation);
        return ClipRect(
          child: FadeTransition(
            opacity: animation,
            child: SlideTransition(position: slide, child: child),
          ),
        );
      },
      child: initialLoading
          ? const KeyedSubtree(
              key: ValueKey('installer-loading'),
              child: SizedBox.expand(
                child: Center(
                  child: NeoRFLoadingCard(
                    key: ValueKey('installer-loading-card'),
                  ),
                ),
              ),
            )
          : _configuring
          ? KeyedSubtree(
              key: const ValueKey('installer-config'),
              child: _configPage(context),
            )
          : KeyedSubtree(
              key: const ValueKey('installer-catalog'),
              child: _catalogPage(context),
            ),
    );
    return Stack(
      clipBehavior: Clip.none,
      children: [
        Positioned.fill(child: switcher),
        _ScrollTopLayer(
          visible: _showBackToTop,
          taskVisible: _taskVisible,
          onPressed: _backToTop,
        ),
      ],
    );
  }
}

class _ScrollTopLayer extends StatelessWidget {
  const _ScrollTopLayer({
    required this.visible,
    required this.taskVisible,
    required this.onPressed,
  });

  final bool visible;
  final bool taskVisible;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    return Positioned(
      right: 0,
      bottom: taskVisible ? 52 : 6,
      child: AnimatedSwitcher(
        duration: const Duration(milliseconds: 180),
        switchInCurve: Curves.easeOutCubic,
        switchOutCurve: Curves.easeInCubic,
        transitionBuilder: (child, animation) {
          return FadeTransition(
            opacity: animation,
            child: ScaleTransition(
              scale: Tween<double>(begin: 0.85, end: 1).animate(animation),
              child: child,
            ),
          );
        },
        child: visible
            ? _BackToTopButton(
                key: const ValueKey('back-to-top'),
                onPressed: onPressed,
              )
            : const SizedBox.shrink(key: ValueKey('back-to-top-hidden')),
      ),
    );
  }
}

class _BackToTopButton extends StatelessWidget {
  const _BackToTopButton({super.key, required this.onPressed});

  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: '返回顶部',
      child: SizedBox(
        width: 46,
        height: 46,
        child: DecoratedBox(
          decoration: const BoxDecoration(
            shape: BoxShape.circle,
            boxShadow: [
              BoxShadow(
                color: Color(0x26000000),
                blurRadius: 14,
                offset: Offset(0, 5),
              ),
            ],
          ),
          child: Material(
            color: NeoRFColors.accent,
            shape: const CircleBorder(),
            clipBehavior: Clip.antiAlias,
            child: InkWell(
              onTap: onPressed,
              child: const NeoRFIcon(
                icon: NeoRFLucideIcons.arrowUp,
                color: Colors.white,
                size: 22,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _InstallerAssetIcon extends StatelessWidget {
  const _InstallerAssetIcon({required this.path, required this.size});

  final String path;
  final double size;

  @override
  Widget build(BuildContext context) {
    return Image.asset(
      path,
      width: size,
      height: size,
      filterQuality: FilterQuality.high,
    );
  }
}

class _InstallerVersionTile extends StatefulWidget {
  const _InstallerVersionTile({
    super.key,
    required this.version,
    required this.onTap,
    this.subtitle,
  });

  final NeoRFVersionSummary version;
  final VoidCallback? onTap;
  final String? subtitle;

  @override
  State<_InstallerVersionTile> createState() => _InstallerVersionTileState();
}

class _InstallerVersionTileState extends State<_InstallerVersionTile>
    with SingleTickerProviderStateMixin {
  late final AnimationController _hoverController;
  late final Animation<double> _highlightOpacity;
  late final Animation<double> _highlightScale;
  late final Animation<double> _actionsOpacity;
  bool _hovered = false;

  @override
  void initState() {
    super.initState();
    _hoverController = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 240),
      reverseDuration: const Duration(milliseconds: 200),
    );
    _highlightOpacity = CurvedAnimation(
      parent: _hoverController,
      curve: Curves.easeOut,
      reverseCurve: Curves.easeIn,
    );
    _highlightScale = Tween<double>(begin: 0.9, end: 1).animate(
      CurvedAnimation(
        parent: _hoverController,
        curve: Curves.easeOutCubic,
        reverseCurve: Curves.easeInOutCubic,
      ),
    );
    _actionsOpacity = CurvedAnimation(
      parent: _hoverController,
      curve: const Interval(0.25, 0.8, curve: Curves.easeOut),
    );
  }

  @override
  void dispose() {
    _hoverController.dispose();
    super.dispose();
  }

  void _setHovered(bool value) {
    if (_hovered == value) {
      return;
    }
    _hovered = value;
    if (value) {
      _hoverController.forward();
    } else {
      _hoverController.reverse();
    }
  }

  Future<void> _openWiki() async {
    final uri = _installerVersionWikiUri(widget.version);
    if (uri == null) {
      neorfShowMessage(context, '没有找到该版本对应的 Wiki 条目', error: true);
      return;
    }
    var opened = false;
    try {
      opened = await launchUrl(uri, mode: LaunchMode.externalApplication);
    } catch (_) {
      opened = false;
    }
    if (!opened && mounted) {
      neorfShowMessage(context, '无法打开版本 Wiki', error: true);
    }
  }

  void _showUnavailable(String action) {
    showDialog<void>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: Text(action),
        content: const Text('当前内核暂未提供这个版本操作。'),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(dialogContext),
            child: const Text('关闭'),
          ),
        ],
      ),
    );
  }

  Widget _buildActions() {
    return SizedBox(
      width: 84,
      child: AnimatedBuilder(
        animation: _hoverController,
        builder: (context, _) {
          if (_hoverController.value == 0) {
            return const SizedBox.shrink();
          }
          return IgnorePointer(
            ignoring: !_hovered,
            child: Opacity(
              opacity: _actionsOpacity.value,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  _InstallerVersionAction(
                    icon: NeoRFLucideIcons.download,
                    tooltip: '另存为',
                    onTap: () => _showUnavailable('另存为'),
                  ),
                  _InstallerVersionAction(
                    icon: NeoRFLucideIcons.info,
                    tooltip: '详情',
                    onTap: () => unawaited(_openWiki()),
                  ),
                  _InstallerVersionAction(
                    icon: NeoRFLucideIcons.server,
                    tooltip: '下载服务端',
                    onTap: () => _showUnavailable('下载服务端'),
                  ),
                ],
              ),
            ),
          );
        },
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final info = widget.subtitle;
    return MouseRegion(
      onEnter: (_) => _setHovered(true),
      onExit: (_) => _setHovered(false),
      child: Stack(
        children: [
          Positioned.fill(
            child: IgnorePointer(
              child: FadeTransition(
                opacity: _highlightOpacity,
                child: ScaleTransition(
                  scale: _highlightScale,
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: NeoRFColors.accentSoft,
                      borderRadius: BorderRadius.circular(12),
                      border: Border.all(
                        color: NeoRFColors.accent.withValues(alpha: 0.35),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
          Material(
            color: Colors.transparent,
            borderRadius: BorderRadius.circular(12),
            clipBehavior: Clip.antiAlias,
            child: InkWell(
              onTap: widget.onTap,
              child: Padding(
                padding: const EdgeInsets.fromLTRB(12, 6, 8, 6),
                child: Row(
                  children: [
                    _InstallerAssetIcon(
                      path: _installerVersionIcon(
                        _installerVersionCategory(widget.version),
                      ),
                      size: 36,
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            _installerVersionDisplayId(widget.version),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: const TextStyle(
                              color: NeoRFColors.textPrimary,
                              fontSize: 14,
                              fontWeight: FontWeight.w500,
                            ),
                          ),
                          if (info != null && info.isNotEmpty) ...[
                            const SizedBox(height: 2),
                            Text(
                              info,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: const TextStyle(
                                color: NeoRFColors.textMuted,
                                fontSize: 12,
                              ),
                            ),
                          ],
                        ],
                      ),
                    ),
                    _buildActions(),
                  ],
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _InstallerVersionAction extends StatelessWidget {
  const _InstallerVersionAction({
    required this.icon,
    required this.tooltip,
    required this.onTap,
  });

  final String icon;
  final String tooltip;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: tooltip,
      child: SizedBox(
        width: 28,
        height: 28,
        child: Material(
          color: Colors.transparent,
          borderRadius: BorderRadius.circular(7),
          clipBehavior: Clip.antiAlias,
          child: InkWell(
            onTap: onTap,
            child: NeoRFIcon(icon: icon, size: 18, color: NeoRFColors.accent),
          ),
        ),
      ),
    );
  }
}

class _InstallerVersionSection extends StatefulWidget {
  const _InstallerVersionSection({
    super.key,
    required this.label,
    required this.category,
    required this.versions,
    required this.enabled,
    required this.onSelected,
    this.initiallyExpanded = false,
    this.subtitleFor,
  });

  final String label;
  final String category;
  final List<NeoRFVersionSummary> versions;
  final bool enabled;
  final ValueChanged<NeoRFVersionSummary> onSelected;
  final bool initiallyExpanded;
  final String Function(NeoRFVersionSummary version)? subtitleFor;

  @override
  State<_InstallerVersionSection> createState() =>
      _InstallerVersionSectionState();
}

class _InstallerVersionSectionState extends State<_InstallerVersionSection> {
  late bool _expanded;

  @override
  void initState() {
    super.initState();
    _expanded = widget.initiallyExpanded;
  }

  void _toggle() {
    setState(() => _expanded = !_expanded);
  }

  @override
  Widget build(BuildContext context) {
    final borderRadius = BorderRadius.circular(NeoRFRadii.card);
    return SliverPadding(
      padding: const EdgeInsets.only(bottom: 12),
      sliver: SliverClipRRect(
        borderRadius: borderRadius,
        sliver: DecoratedSliver(
          decoration: BoxDecoration(
            color: NeoRFColors.surface,
            borderRadius: borderRadius,
            border: Border.all(color: NeoRFColors.border),
          ),
          sliver: SliverMainAxisGroup(
            slivers: [
              SliverToBoxAdapter(
                child: Material(
                  color: Colors.transparent,
                  child: InkWell(
                    onTap: _toggle,
                    child: Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 20,
                        vertical: 15,
                      ),
                      child: Row(
                        children: [
                          Expanded(
                            child: Text(
                              widget.label,
                              style: Theme.of(context).textTheme.titleMedium
                                  ?.copyWith(fontWeight: FontWeight.w600),
                            ),
                          ),
                          AnimatedRotation(
                            turns: _expanded ? 0.5 : 0,
                            duration: const Duration(milliseconds: 140),
                            curve: Curves.easeOut,
                            child: const NeoRFIcon(
                              icon: NeoRFLucideIcons.chevronDown,
                              size: 22,
                              color: NeoRFColors.textPrimary,
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
              if (_expanded)
                SliverPadding(
                  padding: const EdgeInsets.fromLTRB(16, 0, 16, 16),
                  sliver: SliverList(
                    delegate: SliverChildBuilderDelegate(
                      (context, index) {
                        final version = widget.versions[index];
                        return _InstallerVersionTile(
                          key: ValueKey('installer-version-${version.id}'),
                          version: version,
                          subtitle:
                              widget.subtitleFor?.call(version) ??
                              _installerVersionSubtitle(
                                version,
                                widget.category,
                              ),
                          onTap: widget.enabled
                              ? () => widget.onSelected(version)
                              : null,
                        );
                      },
                      childCount: widget.versions.length,
                      addAutomaticKeepAlives: false,
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _InstallerLoaderCard extends StatelessWidget {
  const _InstallerLoaderCard({
    required this.label,
    required this.iconPath,
    required this.expanded,
    required this.selectedBuild,
    required this.onToggle,
    required this.onClear,
    required this.child,
  });

  final String label;
  final String iconPath;
  final bool expanded;
  final String? selectedBuild;
  final VoidCallback? onToggle;
  final VoidCallback? onClear;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return NeoRFCard(
      padding: EdgeInsets.zero,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          InkWell(
            onTap: onToggle,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(20, 11, 10, 11),
              child: SizedBox(
                height: 30,
                child: Row(
                  children: [
                    Text(
                      label,
                      style: Theme.of(context).textTheme.titleMedium
                          ?.copyWith(fontWeight: FontWeight.w600),
                    ),
                    const SizedBox(width: 20),
                    Expanded(
                      child: selectedBuild != null && !expanded
                          ? Row(
                              children: [
                                _InstallerAssetIcon(path: iconPath, size: 22),
                                const SizedBox(width: 8),
                                Expanded(
                                  child: Text(
                                    selectedBuild!,
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: const TextStyle(
                                      color: NeoRFColors.textPrimary,
                                      fontSize: 14,
                                      fontWeight: FontWeight.w500,
                                    ),
                                  ),
                                ),
                              ],
                            )
                          : expanded
                          ? const SizedBox.shrink()
                          : const Text(
                              '可以添加',
                              style: TextStyle(
                                color: NeoRFColors.textMuted,
                                fontSize: 14,
                              ),
                            ),
                    ),
                    if (selectedBuild != null)
                      SizedBox(
                        width: 28,
                        height: 28,
                        child: IconButton(
                          padding: EdgeInsets.zero,
                          tooltip: '移除加载器',
                          onPressed: onClear,
                          icon: const NeoRFIcon(
                            icon: NeoRFLucideIcons.x,
                            size: 18,
                          ),
                        ),
                      ),
                    NeoRFIcon(
                      icon: expanded
                          ? NeoRFLucideIcons.chevronUp
                          : NeoRFLucideIcons.chevronRight,
                      size: 22,
                      color: NeoRFColors.textPrimary,
                    ),
                  ],
                ),
              ),
            ),
          ),
          AnimatedSize(
            duration: const Duration(milliseconds: 200),
            curve: Curves.easeOutCubic,
            alignment: Alignment.topCenter,
            child: expanded
                ? Padding(
                    padding: const EdgeInsets.fromLTRB(14, 0, 14, 14),
                    child: child,
                  )
                : const SizedBox(width: double.infinity),
          ),
        ],
      ),
    );
  }
}

class _InstallerBuildTile extends StatelessWidget {
  const _InstallerBuildTile({
    super.key,
    required this.option,
    required this.iconPath,
    required this.onTap,
    this.info,
    this.selected = false,
  });

  final _InstallerBuildOption option;
  final String iconPath;
  final VoidCallback? onTap;
  final String? info;
  final bool selected;

  @override
  Widget build(BuildContext context) {
    final subtitle = info ?? option.info;
    return Material(
      color: selected ? NeoRFColors.accentSoft : Colors.transparent,
      borderRadius: BorderRadius.circular(12),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 7),
          child: Row(
            children: [
              _InstallerAssetIcon(path: iconPath, size: 30),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      option.version,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        color: NeoRFColors.textPrimary,
                        fontSize: 14,
                        fontWeight: FontWeight.w500,
                      ),
                    ),
                    if (subtitle.isNotEmpty) ...[
                      const SizedBox(height: 2),
                      Text(
                        subtitle,
                        style: const TextStyle(
                          color: NeoRFColors.textMuted,
                          fontSize: 12,
                        ),
                      ),
                    ],
                  ],
                ),
              ),
              if (selected)
                const NeoRFIcon(
                  icon: NeoRFLucideIcons.check,
                  size: 18,
                  color: NeoRFColors.accent,
                ),
            ],
          ),
        ),
      ),
    );
  }
}

typedef _InstallerBuildOption = ({String version, String info});

const _installerGrassIcon = 'assets/icons/installer/grass.png';
const _installerCommandBlockIcon = 'assets/icons/installer/command_block.png';
const _installerCobblestoneIcon = 'assets/icons/installer/cobblestone.png';
const _installerGoldBlockIcon = 'assets/icons/installer/gold_block.png';
const _installerAnvilIcon = 'assets/icons/installer/anvil.png';
const _installerFabricIcon = 'assets/icons/installer/fabric.png';
const _installerNeoForgeIcon = 'assets/icons/installer/neoforge.png';

const _installerAprilFoolsIds = <String>{
  '20w14infinite',
  '20w14∞',
  '3d shareware v1.34',
  '1.rv-pre1',
  '15w14a',
  '2.0',
  '22w13oneblockatatime',
  '23w13a_or_b',
  '24w14potato',
  '25w14craftmine',
  '26w14a',
};

String _installerVersionCategory(NeoRFVersionSummary version) {
  final lowerId = version.id.toLowerCase();
  if (version.kind == 'snapshot') {
    if (lowerId.startsWith('1.') &&
        !lowerId.contains('combat') &&
        !lowerId.contains('rc') &&
        !lowerId.contains('experimental') &&
        !lowerId.contains('pre')) {
      return 'release';
    }
    if (_installerAprilFoolsIds.contains(lowerId)) {
      return 'special';
    }
    final date = DateTime.tryParse(version.releaseTime);
    if (date != null) {
      final releaseDate = date.toUtc().add(const Duration(hours: 2));
      if (releaseDate.month == 4 && releaseDate.day == 1) {
        return 'special';
      }
    }
    return 'snapshot';
  }
  if (version.kind == 'release') {
    return 'release';
  }
  if (version.kind == 'special') {
    return 'special';
  }
  return 'old';
}

String _installerVersionIcon(String kind) {
  return switch (kind) {
    'release' => _installerGrassIcon,
    'snapshot' => _installerCommandBlockIcon,
    'special' => _installerGoldBlockIcon,
    _ => _installerCobblestoneIcon,
  };
}

String _installerLoaderIcon(String loader) {
  return switch (loader) {
    'forge' => _installerAnvilIcon,
    'neoforge' => _installerNeoForgeIcon,
    _ => _installerFabricIcon,
  };
}

String _installerReleaseDate(String raw) {
  final date = DateTime.tryParse(raw)?.toLocal();
  if (date == null) {
    return '';
  }
  String two(int value) => value.toString().padLeft(2, '0');
  return '${date.year}/${two(date.month)}/${two(date.day)} ${two(date.hour)}:${two(date.minute)}';
}

String _installerVersionDisplayId(NeoRFVersionSummary version) {
  return version.id.toLowerCase() == '20w14infinite' ? '20w14∞' : version.id;
}

String _installerVersionSubtitle(NeoRFVersionSummary version, String category) {
  if (category == 'special') {
    final description = _installerFoolDescription(version.id);
    if (description.isNotEmpty) {
      return description;
    }
  }
  return _installerReleaseDate(version.releaseTime);
}

String _installerFoolDescription(String raw) {
  final id = raw.toLowerCase();
  if (id.startsWith('2.0')) {
    return '2013 | 这个秘密计划了两年的更新将游戏推向了一个新高度！';
  }
  if (id.startsWith('20w14inf') || id == '20w14∞') {
    return '2020 | 我们加入了 20 亿个新的维度，让无限的想象变成了现实！';
  }
  return _installerFoolDescriptions[id] ?? '';
}

const _installerFoolDescriptions = <String, String>{
  '15w14a': '2015 | 作为一款全年龄向的游戏，我们需要和平，需要爱与拥抱。',
  '1.rv-pre1': '2016 | 是时候将现代科技带入 Minecraft 了！',
  '3d shareware v1.34': '2019 | 我们从地下室的废墟里找到了这个开发于 1994 年的杰作！',
  '22w13oneblockatatime': '2022 | 一次一个方块更新！迎接全新的挖掘、合成与骑乘玩法吧！',
  '23w13a_or_b': '2023 | 研究表明：玩家喜欢作出选择——越多越好！',
  '24w14potato': '2024 | 毒马铃薯一直都被大家忽视和低估，于是我们超级加强了它！',
  '25w14craftmine': '2025 | 你可以合成任何东西——包括合成你的世界！',
  '26w14a': '2026 | 为什么需要物品栏？让方块们跟着你走吧！',
};

String _installerPinnedBuildInfo(_InstallerBuildOption build) {
  return switch (build.info) {
    '稳定版' || '测试版' => '最新${build.info}',
    '' => '最新版本',
    _ => build.info,
  };
}

Uri? _installerVersionWikiUri(NeoRFVersionSummary version) {
  final id = version.id.toLowerCase();
  String name;
  if (id == '3d shareware v1.34') {
    name = '3D_Shareware_v1.34';
  } else if (id.startsWith('20w14inf') || id == '20w14∞') {
    name = '20w14∞';
  } else if (id == '2.0') {
    name = 'Java版2.0';
  } else if (id == '1.rv-pre1') {
    name = 'Java版1.RV-Pre1';
  } else if (id == 'combat test 1' ||
      id.contains('combat-1') ||
      id.contains('combat-212796')) {
    name = 'Java版1.14.3_-_Combat_Test';
  } else if (id == 'combat test 2' ||
      id.contains('combat-2') ||
      id.contains('combat-0')) {
    name = 'Java版Combat_Test_2';
  } else if (id == 'combat test 3' || id == '1.14_combat-3') {
    name = 'Java版Combat_Test_3';
  } else if (id == 'combat test 4' || id == '1.15_combat-1') {
    name = 'Java版Combat_Test_4';
  } else if (id == 'combat test 5' || id == '1.15_combat-6') {
    name = 'Java版Combat_Test_5';
  } else if (id == 'combat test 6' || id == '1.16_combat-0') {
    name = 'Java版Combat_Test_6';
  } else if (id == 'combat test 7c' || id == '1.16_combat-3') {
    name = 'Java版Combat_Test_7c';
  } else if (id == 'combat test 8b' || id == '1.16_combat-5') {
    name = 'Java版Combat_Test_8b';
  } else if (id == 'combat test 8c' || id == '1.16_combat-6') {
    name = 'Java版Combat_Test_8c';
  } else if (id == '1.0.0-rc2-2') {
    name = 'Java版RC2';
  } else if (id.startsWith('1.19_deep_dark_experimental_snapshot-') ||
      id.startsWith('1_19_deep_dark_experimental_snapshot-')) {
    name = id
        .replaceAll('1_19', '1.19')
        .replaceAll(
          '1.19_deep_dark_experimental_snapshot-',
          'Java版Deep_Dark_Experimental_Snapshot_',
        );
  } else if (id == 'b1.9-pre6') {
    name = 'Java版Beta_1.9_Prerelease_6';
  } else if (id.contains('b1.9')) {
    name = 'Java版Beta_1.9_Prerelease';
  } else if (version.kind == 'release' ||
      version.kind == 'snapshot' ||
      version.kind == 'special') {
    name = id.contains('w')
        ? version.id.replaceAll(' Pre-Release ', '-pre')
        : 'Java版${version.id.replaceAll(' Pre-Release ', '-pre')}';
  } else if (id.startsWith('b')) {
    name = 'Java版${_installerTrimVersionEnd(id).replaceAll('b', 'Beta_')}';
  } else if (id.startsWith('a')) {
    name = 'Java版${_installerTrimVersionEnd(id).replaceAll('a', 'Alpha_v')}';
  } else if (id == 'inf-20100618') {
    name = 'Java版Infdev_20100618';
  } else if (id == 'c0.30_01c' ||
      id == 'c0.30_survival' ||
      id.contains('生存测试')) {
    name = 'Java版Classic_0.30（生存模式）';
  } else if (id.startsWith('c0.31')) {
    name = 'Java版Indev_0.31_20100130';
  } else if (id.startsWith('c')) {
    name = 'Java版${id.replaceAll('c', 'Classic_')}';
  } else if (id.startsWith('rd-')) {
    name = 'Java版Pre-classic_$id';
  } else {
    return null;
  }
  return Uri.https(
    'zh.minecraft.wiki',
    '/w/${name.replaceAll('_experimental-snapshot-', '-exp')}',
  );
}

String _installerTrimVersionEnd(String value) {
  return value.replaceFirst(RegExp(r'[abcde]+$'), '');
}

int _compareInstallerBuilds(String a, String b) {
  final left = _installerBuildTokens(a);
  final right = _installerBuildTokens(b);
  final count = left.length < right.length ? left.length : right.length;
  for (var index = 0; index < count; index++) {
    final leftPart = left[index];
    final rightPart = right[index];
    final leftNumber = int.tryParse(leftPart);
    final rightNumber = int.tryParse(rightPart);
    int result;
    if (leftNumber != null && rightNumber != null) {
      result = leftNumber.compareTo(rightNumber);
    } else {
      final leftLower = leftPart.toLowerCase();
      final rightLower = rightPart.toLowerCase();
      final leftPreview = _installerPreviewTokens.contains(leftLower);
      final rightPreview = _installerPreviewTokens.contains(rightLower);
      if (leftPreview != rightPreview) {
        result = leftPreview ? -1 : 1;
      } else {
        result = leftLower.compareTo(rightLower);
      }
    }
    if (result != 0) {
      return result;
    }
  }
  if (left.length != right.length) {
    final remaining = left.length > right.length
        ? left.sublist(count)
        : right.sublist(count);
    final preview = remaining.any(_installerPreviewTokens.contains);
    if (preview) {
      return left.length > right.length ? -1 : 1;
    }
    return left.length.compareTo(right.length);
  }
  return a.compareTo(b);
}

List<String> _installerBuildTokens(String version) {
  return version
      .split(RegExp(r'[^0-9A-Za-z]+'))
      .where((part) => part.isNotEmpty)
      .toList(growable: false);
}

const _installerPreviewTokens = <String>{
  'alpha',
  'beta',
  'pre',
  'preview',
  'rc',
  'snapshot',
  'test',
};

class _VersionDetailDialog extends StatefulWidget {
  const _VersionDetailDialog({required this.version});

  final String version;

  @override
  State<_VersionDetailDialog> createState() => _VersionDetailDialogState();
}

class _VersionDetailDialogState extends State<_VersionDetailDialog> {
  NeoRFVersionDetail? _detail;
  bool _loading = true;
  String? _error;

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final detail = await rust_versions.neorfFetchVersionDetail(
        requested: widget.version,
      );
      if (mounted) {
        setState(() => _detail = detail);
      }
    } catch (error) {
      if (mounted) {
        setState(() => _error = neorfErrorMessage(error));
      }
    } finally {
      if (mounted) {
        setState(() => _loading = false);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final detail = _detail;
    return AlertDialog(
      title: Text('版本详情 · ${widget.version}'),
      content: SizedBox(
        width: 760,
        height: 560,
        child: _loading
            ? Center(
                child: NeoRFLoadingLine(label: '正在获取 ${widget.version} 的版本详情'),
              )
            : _error != null
            ? Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  NeoRFNotice(message: _error!, kind: NeoRFNoticeKind.error),
                  const SizedBox(height: 12),
                  OutlinedButton(onPressed: _load, child: const Text('重试')),
                ],
              )
            : detail == null
            ? const SizedBox.shrink()
            : SingleChildScrollView(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      children: [
                        Chip(label: Text('类型 ${detail.kind}')),
                        Chip(
                          label: Text(
                            'Java 主版本 ${detail.javaMajorVersion ?? '自动'}',
                          ),
                        ),
                        Chip(label: Text('依赖库 ${detail.libraryCount} 个')),
                        Chip(label: Text(detail.isOld ? '旧版本' : '现代版本')),
                      ],
                    ),
                    const SizedBox(height: 14),
                    for (final item in <(String, String)>[
                      ('版本 ID', detail.id),
                      ('主类', detail.mainClass),
                      ('继承版本', detail.inheritsFrom ?? '无'),
                      ('资源索引', detail.assetIndexId ?? '无'),
                      ('资源版本', detail.assets ?? '无'),
                      ('Java 组件', detail.javaComponent ?? '无'),
                    ]) ...[
                      SelectableText.rich(
                        TextSpan(
                          children: [
                            TextSpan(
                              text: '${item.$1}：',
                              style: const TextStyle(
                                color: NeoRFColors.textMuted,
                              ),
                            ),
                            TextSpan(text: item.$2),
                          ],
                        ),
                      ),
                      const SizedBox(height: 8),
                    ],
                    const SizedBox(height: 6),
                    Text(
                      '原始版本 JSON',
                      style: Theme.of(context).textTheme.titleSmall,
                    ),
                    const SizedBox(height: 6),
                    Container(
                      constraints: const BoxConstraints(maxHeight: 230),
                      padding: const EdgeInsets.all(10),
                      decoration: BoxDecoration(
                        color: NeoRFColors.textPrimary,
                        borderRadius: BorderRadius.circular(NeoRFRadii.control),
                      ),
                      child: SingleChildScrollView(
                        child: SelectableText(
                          detail.raw,
                          style: const TextStyle(
                            fontFamily: 'Cascadia Mono',
                            fontFamilyFallback: NeoRFFonts.codeFallback,
                            fontSize: 11.5,
                            height: 1.4,
                            color: Colors.white,
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
      ),
      actions: [
        TextButton(
          onPressed: _loading ? null : _load,
          child: const Text('重新获取'),
        ),
        FilledButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('关闭'),
        ),
      ],
    );
  }
}

class _ContentCenterPanel extends StatefulWidget {
  const _ContentCenterPanel({
    super.key,
    required this.controller,
    required this.kind,
    required this.metadata,
    required this.task,
  });

  final AppController controller;
  final NeoRFContentKind kind;
  final NeoRFDownloadMetadataCache metadata;
  final NeoRFInstallTaskController task;

  @override
  State<_ContentCenterPanel> createState() => _ContentCenterPanelState();
}

class _ContentCenterPanelState extends State<_ContentCenterPanel> {
  final _query = TextEditingController();
  final _gameVersion = TextEditingController();
  final _scroll = NeoRFSmoothScrollController();
  String? _loader;
  String _category = neorfAllContentType;
  List<String> _availableVersions = const <String>[];
  NeoRFContentSearchPage? _page;
  bool _loading = false;
  bool _hasMore = false;
  String? _error;
  int _offset = 0;
  bool _taskVisible = false;
  bool _showBackToTop = false;

  @override
  void initState() {
    super.initState();
    _taskVisible = widget.task.visible;
    widget.task.addListener(_onTaskVisibilityChanged);
    _scroll.addListener(_onScrollChanged);
    final instance = widget.controller.selectedInstance;
    if (instance != null) {
      _gameVersion.text = instance.version;
      final loader = instance.loaderKind;
      if (loader != null &&
          loader != 'vanilla' &&
          neorfLoaderLabels.containsKey(loader)) {
        _loader = loader;
      }
    }
    unawaited(_loadVersions());
    unawaited(_search(reset: true));
  }

  @override
  void dispose() {
    widget.task.removeListener(_onTaskVisibilityChanged);
    _scroll.removeListener(_onScrollChanged);
    _query.dispose();
    _gameVersion.dispose();
    _scroll.dispose();
    super.dispose();
  }

  void _onTaskVisibilityChanged() {
    final visible = widget.task.visible;
    if (visible != _taskVisible && mounted) {
      setState(() => _taskVisible = visible);
    }
  }

  void _onScrollChanged() {
    if (!mounted || !_scroll.hasClients) {
      return;
    }
    final position = _scroll.position;
    final threshold = position.viewportDimension + (_showBackToTop ? 0 : 700);
    final visible = position.pixels > threshold;
    if (visible != _showBackToTop) {
      setState(() => _showBackToTop = visible);
    }
  }

  void _backToTop() {
    _scroll.scrollToTopAnimated();
  }

  Future<void> _loadVersions() async {
    try {
      final manifest = await widget.metadata.manifest();
      if (!mounted) {
        return;
      }
      final versions = <String>[];
      final selected = widget.controller.selectedInstance?.version.trim() ?? '';
      if (selected.isNotEmpty) {
        versions.add(selected);
      }
      for (final version in manifest.versions) {
        if (!versions.contains(version.id)) {
          versions.add(version.id);
        }
      }
      setState(() => _availableVersions = versions);
    } catch (_) {}
  }

  List<NeoRFContentTypeFilter> get _typeFilters {
    return switch (widget.kind) {
      NeoRFContentKind.mod => neorfModTypeFilters,
      NeoRFContentKind.modpack => neorfModpackTypeFilters,
      NeoRFContentKind.shader => neorfShaderTypeFilters,
      NeoRFContentKind.resourcePack => neorfResourcePackTypeFilters,
    };
  }

  Future<({NeoRFContentSearchPage? page, String? error})> _fetchSource(
    NeoRFContentSource source,
    int offset,
  ) async {
    try {
      final page = await rust_content.neorfSearchContentExt(
        query: _query.text.trim(),
        kind: widget.kind,
        gameVersion: _gameVersion.text.trim().isEmpty
            ? null
            : _gameVersion.text.trim(),
        loader: _loader,
        offset: offset,
        source: source,
        category: _category == neorfAllContentType ? null : _category,
      );
      return (page: page, error: null);
    } catch (error) {
      return (page: null, error: neorfErrorMessage(error));
    }
  }

  Future<void> _search({required bool reset}) async {
    if (_loading) {
      return;
    }
    if (reset) {
      _offset = 0;
    }
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final result = await _fetchSource(NeoRFContentSource.modrinth, _offset);
      final page = result.page;
      if (page == null) {
        throw StateError(result.error ?? '内容搜索失败');
      }
      if (!mounted) {
        return;
      }
      setState(() {
        _page = page;
        _hasMore = _offset + 20 < page.totalHits.toInt();
        _error = null;
      });
    } catch (error) {
      if (mounted) {
        setState(() => _error = neorfErrorMessage(error));
      }
    } finally {
      if (mounted) {
        setState(() => _loading = false);
      }
    }
  }

  Future<void> _openVersions(NeoRFContentProject project) async {
    await showDialog<void>(
      context: context,
      builder: (dialogContext) => _ContentVersionsDialog(
        controller: widget.controller,
        project: project,
        kind: widget.kind,
        gameVersion: _gameVersion.text.trim().isEmpty
            ? null
            : _gameVersion.text.trim(),
        loader: _loader,
      ),
    );
  }

  void _resetConditions() {
    _query.clear();
    _gameVersion.clear();
    setState(() {
      _loader = null;
      _category = neorfAllContentType;
      _offset = 0;
    });
    unawaited(_search(reset: true));
  }

  Future<void> _changePage(int direction) async {
    setState(() => _offset += direction * 20);
    await _search(reset: false);
    if (mounted && _scroll.hasClients) {
      await _scroll.animateTo(
        0,
        duration: const Duration(milliseconds: 180),
        curve: Curves.easeOutCubic,
      );
    }
  }

  Widget _versionField() {
    return LayoutBuilder(
      builder: (context, constraints) => DropdownMenu<String>(
        controller: _gameVersion,
        width: constraints.maxWidth,
        label: const Text('游戏版本'),
        hintText: '全部',
        trailingIcon: const NeoRFIcon(
          icon: NeoRFLucideIcons.chevronDown,
          color: NeoRFColors.textMuted,
        ),
        enableFilter: false,
        requestFocusOnTap: true,
        menuHeight: 320,
        textStyle: Theme.of(context).textTheme.bodyMedium?.copyWith(
          fontSize: 14,
          fontWeight: FontWeight.w500,
          color: NeoRFColors.textPrimary,
        ),
        dropdownMenuEntries: [
          const DropdownMenuEntry<String>(value: '', label: '全部'),
          for (final version in _availableVersions)
            DropdownMenuEntry<String>(value: version, label: version),
        ],
        onSelected: (value) {
          if (value != null) {
            _gameVersion.text = value;
            setState(() => _offset = 0);
          }
        },
      ),
    );
  }

  Widget _results(NeoRFContentSearchPage? page) {
    if (page == null) {
      if (_loading) {
        return const SizedBox.shrink();
      }
      return Padding(
        padding: const EdgeInsets.only(top: 48),
        child: NeoRFEmptyState(
          icon: NeoRFLucideIcons.compass,
          title: _error == null ? '还没有结果' : '加载失败',
          message: _error == null ? '设置条件后开始搜索' : '检查网络后重试',
        ),
      );
    }
    if (page.hits.isEmpty) {
      return const Padding(
        padding: EdgeInsets.only(top: 48),
        child: NeoRFEmptyState(
          icon: NeoRFLucideIcons.searchX,
          title: '没有找到内容',
          message: '可以更换关键词、游戏版本、加载器或类型',
        ),
      );
    }
    return Column(
      children: [
        for (final project in page.hits)
          Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: _ContentProjectTile(
              project: project,
              kind: widget.kind,
              onOpen: () => unawaited(_openVersions(project)),
            ),
          ),
        Padding(
          padding: const EdgeInsets.only(top: 4),
          child: Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              IconButton(
                tooltip: '上一页',
                onPressed: _loading || _offset == 0
                    ? null
                    : () => _changePage(-1),
                icon: const NeoRFIcon(icon: NeoRFLucideIcons.chevronLeft),
                style: _pageButtonStyle(),
              ),
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 10),
                child: Text(
                  '第 ${_offset ~/ 20 + 1} 页',
                  style: Theme.of(context).textTheme.bodySmall,
                ),
              ),
              IconButton(
                tooltip: '下一页',
                onPressed: _loading || !_hasMore ? null : () => _changePage(1),
                icon: const NeoRFIcon(icon: NeoRFLucideIcons.chevronRight),
                style: _pageButtonStyle(),
              ),
            ],
          ),
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final queryField = TextField(
      controller: _query,
      textInputAction: TextInputAction.search,
      decoration: const InputDecoration(
        labelText: '搜索内容',
        hintText: '名称或中文别名',
        prefixIcon: NeoRFIcon(icon: NeoRFLucideIcons.search, size: 20),
        prefixIconColor: NeoRFColors.textMuted,
      ),
      onSubmitted: (_) => unawaited(_search(reset: true)),
    );
    final loaderField = _LabeledDropdown<String?>(
      label: '加载器',
      value: _loader,
      hint: '全部',
      items: [
        const DropdownMenuItem<String?>(value: null, child: Text('全部')),
        for (final entry in neorfLoaderLabels.entries.where(
          (entry) => entry.key != 'vanilla',
        ))
          DropdownMenuItem<String?>(value: entry.key, child: Text(entry.value)),
      ],
      onChanged: (value) => setState(() {
        _loader = value;
        _offset = 0;
      }),
    );
    final typeField = _LabeledDropdown<String>(
      label: '类型',
      value: _category,
      items: [
        for (final item in _typeFilters)
          DropdownMenuItem<String>(
            value: item.group ? '__group_${item.label}' : item.value,
            enabled: !item.group,
            child: Padding(
              padding: EdgeInsets.only(left: item.group ? 0 : 14),
              child: Text(
                item.label,
                style: item.group
                    ? const TextStyle(
                        color: NeoRFColors.textMuted,
                        fontSize: 13,
                        fontWeight: FontWeight.w600,
                      )
                    : null,
              ),
            ),
          ),
      ],
      onChanged: (value) {
        if (value != null) {
          setState(() {
            _category = value;
            _offset = 0;
          });
        }
      },
    );
    final content = SingleChildScrollView(
      controller: _scroll,
      padding: const EdgeInsets.only(bottom: 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          NeoRFCard(
            padding: const EdgeInsets.all(18),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                queryField,
                const SizedBox(height: 12),
                Row(
                  children: [
                    Expanded(flex: 3, child: _versionField()),
                    const SizedBox(width: 10),
                    Expanded(flex: 3, child: loaderField),
                    const SizedBox(width: 10),
                    Expanded(flex: 2, child: typeField),
                  ],
                ),
                const SizedBox(height: 12),
                Row(
                  children: [
                    FilledButton.icon(
                      onPressed: _loading
                          ? null
                          : () => unawaited(_search(reset: true)),
                      icon: const NeoRFIcon(
                        icon: NeoRFLucideIcons.search,
                        size: 19,
                      ),
                      label: const Text('搜索'),
                    ),
                    const SizedBox(width: 10),
                    OutlinedButton.icon(
                      onPressed: _loading ? null : _resetConditions,
                      icon: const NeoRFIcon(
                        icon: NeoRFLucideIcons.rotateCcw,
                        size: 19,
                      ),
                      label: const Text('重置条件'),
                    ),
                  ],
                ),
              ],
            ),
          ),
          if (_loading)
            const Padding(
              padding: EdgeInsets.only(top: 12),
              child: NeoRFLoadingLine(label: '正在获取内容'),
            ),
          if (_error != null)
            Padding(
              padding: const EdgeInsets.only(top: 12),
              child: NeoRFNotice(message: _error!, kind: NeoRFNoticeKind.error),
            ),
          const SizedBox(height: 14),
          _results(_page),
        ],
      ),
    );
    return Stack(
      clipBehavior: Clip.none,
      children: [
        Positioned.fill(child: content),
        _ScrollTopLayer(
          visible: _showBackToTop,
          taskVisible: _taskVisible,
          onPressed: _backToTop,
        ),
      ],
    );
  }
}

String _contentSourceLabel(NeoRFContentSource source) {
  return switch (source) {
    NeoRFContentSource.modrinth => 'Modrinth',
    NeoRFContentSource.curseForge => 'CurseForge',
  };
}

String _contentTypeLabel(NeoRFContentProject project) {
  final labels = project.source == NeoRFContentSource.curseForge
      ? neorfCurseForgeTypeLabels
      : neorfModrinthTypeLabels;
  final matched = <String>[];
  for (final category in project.categories) {
    final label = labels[category];
    if (label != null && !matched.contains(label)) {
      matched.add(label);
      if (matched.length == 2) {
        break;
      }
    }
  }
  if (matched.isNotEmpty) {
    return matched.join(' / ');
  }
  return neorfContentKindLabel(project.projectType);
}

String _contentVersionLabel(NeoRFContentProject project) {
  for (final version in project.versions) {
    if (version.trim().isNotEmpty) {
      return version;
    }
  }
  return '版本未知';
}

ButtonStyle _pageButtonStyle() {
  return IconButton.styleFrom(
    backgroundColor: NeoRFColors.surfaceAlt,
    foregroundColor: NeoRFColors.accent,
    disabledBackgroundColor: NeoRFColors.surfaceAlt.withValues(alpha: 0.55),
    disabledForegroundColor: NeoRFColors.textMuted.withValues(alpha: 0.38),
    fixedSize: const Size(38, 38),
    padding: EdgeInsets.zero,
    shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
  );
}

String _contentKindIcon(NeoRFContentKind kind) {
  return switch (kind) {
    NeoRFContentKind.mod => NeoRFLucideIcons.puzzle,
    NeoRFContentKind.modpack => NeoRFLucideIcons.package,
    NeoRFContentKind.shader => NeoRFLucideIcons.sun,
    NeoRFContentKind.resourcePack => NeoRFLucideIcons.image,
  };
}

class _ContentProjectTile extends StatelessWidget {
  const _ContentProjectTile({
    required this.project,
    required this.kind,
    required this.onOpen,
  });

  final NeoRFContentProject project;
  final NeoRFContentKind kind;
  final VoidCallback onOpen;

  @override
  Widget build(BuildContext context) {
    final title = (project.localizedTitle?.trim().isNotEmpty ?? false)
        ? project.localizedTitle!
        : project.title;
    final fallback = Container(
      color: NeoRFColors.accentSoft,
      alignment: Alignment.center,
      child: NeoRFIcon(
        icon: _contentKindIcon(kind),
        color: NeoRFColors.accent,
        size: 22,
      ),
    );
    return Material(
      color: NeoRFColors.surface,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(NeoRFRadii.card),
        side: const BorderSide(color: NeoRFColors.border),
      ),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: onOpen,
        overlayColor: WidgetStatePropertyAll(
          NeoRFColors.accent.withValues(alpha: 0.045),
        ),
        child: Padding(
          padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
          child: Row(
            children: [
              ClipRRect(
                borderRadius: BorderRadius.circular(12),
                child: SizedBox(
                  width: 46,
                  height: 46,
                  child: project.iconUrl == null || project.iconUrl!.isEmpty
                      ? fallback
                      : Image.network(
                          project.iconUrl!,
                          fit: BoxFit.cover,
                          errorBuilder: (_, _, _) => fallback,
                        ),
                ),
              ),
              const SizedBox(width: 14),
              Expanded(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: Text(
                            title,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: Theme.of(context).textTheme.titleMedium
                                ?.copyWith(
                                  fontSize: 16,
                                  fontWeight: FontWeight.w600,
                                ),
                          ),
                        ),
                        const SizedBox(width: 12),
                        Text(
                          _contentSourceLabel(project.source),
                          maxLines: 1,
                          style: const TextStyle(
                            color: NeoRFColors.accent,
                            fontSize: 12.5,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 10),
                    Row(
                      children: [
                        Expanded(
                          child: Text(
                            _contentVersionLabel(project),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: Theme.of(context).textTheme.bodySmall
                                ?.copyWith(fontSize: 12.5),
                          ),
                        ),
                        const SizedBox(width: 12),
                        Expanded(
                          child: Text(
                            _contentTypeLabel(project),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            textAlign: TextAlign.end,
                            style: Theme.of(context).textTheme.bodySmall
                                ?.copyWith(fontSize: 12.5),
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _ContentVersionsDialog extends StatefulWidget {
  const _ContentVersionsDialog({
    required this.controller,
    required this.project,
    required this.kind,
    required this.gameVersion,
    required this.loader,
  });

  final AppController controller;
  final NeoRFContentProject project;
  final NeoRFContentKind kind;
  final String? gameVersion;
  final String? loader;

  @override
  State<_ContentVersionsDialog> createState() => _ContentVersionsDialogState();
}

class _ContentVersionsDialogState extends State<_ContentVersionsDialog> {
  List<NeoRFContentVersionInfo>? _versions;
  bool _loading = true;
  String? _error;

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final versions = await rust_content.neorfListContentVersionsExt(
        projectId: widget.project.id,
        gameVersion: widget.gameVersion,
        loader: widget.loader,
        source: widget.project.source,
      );
      if (mounted) {
        setState(() => _versions = versions);
      }
    } catch (error) {
      if (mounted) {
        setState(() => _error = neorfErrorMessage(error));
      }
    } finally {
      if (mounted) {
        setState(() => _loading = false);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final title = (widget.project.localizedTitle?.trim().isNotEmpty ?? false)
        ? widget.project.localizedTitle!
        : widget.project.title;
    final unsupported =
        widget.project.source == NeoRFContentSource.curseForge &&
        widget.kind == NeoRFContentKind.modpack;
    return AlertDialog(
      title: SizedBox(
        width: 680,
        child: Row(
          children: [
            Expanded(
              child: Text(
                '$title · ${neorfContentKindLabel(widget.kind.name)}',
              ),
            ),
            IconButton(
              tooltip: '关闭',
              onPressed: () => Navigator.pop(context),
              icon: const NeoRFIcon(icon: NeoRFLucideIcons.x),
            ),
          ],
        ),
      ),
      content: SizedBox(
        width: 680,
        height: 500,
        child: _loading
            ? const Center(child: NeoRFLoadingLine(label: '正在获取版本列表'))
            : _error != null
            ? Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  NeoRFNotice(message: _error!, kind: NeoRFNoticeKind.error),
                  const SizedBox(height: 12),
                  OutlinedButton(onPressed: _load, child: const Text('重试')),
                ],
              )
            : _versions == null || _versions!.isEmpty
            ? const NeoRFEmptyState(
                icon: NeoRFLucideIcons.package,
                title: '没有匹配的版本',
                message: '请更换游戏版本或加载器筛选条件后重试',
              )
            : Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (unsupported) ...[
                    const NeoRFNotice(
                      message: 'CurseForge 整合包安装暂未支持，可以先查看版本信息',
                      kind: NeoRFNoticeKind.warning,
                    ),
                    const SizedBox(height: 12),
                  ],
                  Expanded(
                    child: ListView.separated(
                      itemCount: _versions!.length,
                      separatorBuilder: (_, _) => const Divider(height: 1),
                      itemBuilder: (context, index) {
                        final version = _versions![index];
                        return Padding(
                          padding: const EdgeInsets.symmetric(
                            vertical: 12,
                            horizontal: 4,
                          ),
                          child: Row(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Text(
                                      version.name,
                                      style: Theme.of(context)
                                          .textTheme
                                          .titleMedium,
                                    ),
                                    const SizedBox(height: 4),
                                    Text(
                                      '版本 ${version.versionNumber} · ${version.versionType} · 下载 ${version.downloads}',
                                      style: Theme.of(context)
                                          .textTheme
                                          .bodySmall,
                                    ),
                                    const SizedBox(height: 4),
                                    Text(
                                      '游戏版本 ${version.gameVersions.join(', ')}',
                                      style: Theme.of(context)
                                          .textTheme
                                          .bodySmall,
                                    ),
                                    const SizedBox(height: 4),
                                    Text(
                                      '加载器 ${version.loaders.isEmpty ? '无' : version.loaders.join(', ')}',
                                      style: Theme.of(context)
                                          .textTheme
                                          .bodySmall,
                                    ),
                                    if (version.dependencies.isNotEmpty) ...[
                                      const SizedBox(height: 4),
                                      Text(
                                        '依赖 ${version.dependencies.map((item) => '${item.dependencyType}:${item.projectId ?? item.versionId ?? '?'}').join(', ')}',
                                        style: Theme.of(context)
                                            .textTheme
                                            .bodySmall,
                                      ),
                                    ],
                                  ],
                                ),
                              ),
                              const SizedBox(width: 12),
                              FilledButton(
                                onPressed: unsupported
                                    ? null
                                    : () {
                                        showDialog<void>(
                                          context: context,
                                          builder: (_) => _ContentInstallDialog(
                                            controller: widget.controller,
                                            project: widget.project,
                                            version: version,
                                            kind: widget.kind,
                                          ),
                                        );
                                      },
                                child: const Text('安装'),
                              ),
                            ],
                          ),
                        );
                      },
                    ),
                  ),
                ],
              ),
      ),
      actions: [
        TextButton(onPressed: _load, child: const Text('刷新')),
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('关闭'),
        ),
      ],
    );
  }
}

class _ContentInstallDialog extends StatefulWidget {
  const _ContentInstallDialog({
    required this.controller,
    required this.project,
    required this.version,
    required this.kind,
  });

  final AppController controller;
  final NeoRFContentProject project;
  final NeoRFContentVersionInfo version;
  final NeoRFContentKind kind;

  @override
  State<_ContentInstallDialog> createState() => _ContentInstallDialogState();
}

class _ContentInstallDialogState extends State<_ContentInstallDialog> {
  String? _targetId;
  bool _installing = false;
  String _stage = '选择目标实例后开始安装';
  BigInt _downloaded = BigInt.zero;
  BigInt _total = BigInt.zero;
  String? _error;
  NeoRFContentInstallResult? _result;
  StreamSubscription<rust_content.NeoRFContentStreamEvent>? _subscription;

  @override
  void initState() {
    super.initState();
    final instances = widget.controller.instances;
    if (instances.isNotEmpty) {
      _targetId =
          instances.any(
            (item) => item.id == widget.controller.settings.selectedInstanceId,
          )
          ? widget.controller.settings.selectedInstanceId
          : instances.first.id;
    }
  }

  @override
  void dispose() {
    unawaited(_subscription?.cancel());
    super.dispose();
  }

  Future<void> _install() async {
    NeoRFInstanceInfo? target;
    for (final instance in widget.controller.instances) {
      if (instance.id == _targetId) {
        target = instance;
        break;
      }
    }
    if (target == null) {
      setState(() => _error = '请先在游戏下载中创建并安装一个实例');
      return;
    }
    setState(() {
      _installing = true;
      _error = null;
      _result = null;
      _stage = '正在准备内容安装';
      _downloaded = BigInt.zero;
      _total = BigInt.zero;
    });
    try {
      final request = NeoRFContentInstallRequest(
        root: widget.controller.settings.gameRoot,
        instance: target.id,
        projectId: widget.project.id,
        versionId: widget.version.id,
        kind: widget.kind,
        gameVersion: target.version,
        loader: target.loaderKind,
        downloadConcurrency: widget.controller.settings.downloadConcurrency,
      );
      await _subscription?.cancel();
      final stream = widget.project.source == NeoRFContentSource.curseForge
          ? rust_content.neorfInstallCurseforgeContentStream(request: request)
          : rust_content.neorfInstallContentStream(request: request);
      _subscription = stream.listen(
        (event) {
          if (!mounted) {
            return;
          }
          switch (event) {
            case rust_content.NeoRFContentStreamEvent_Event(:final event):
              setState(() {
                _stage = neorfLaunchEventText(event);
                if (event is NeoRFLaunchEventView_Progress) {
                  _downloaded = event.downloaded;
                  _total = event.total;
                } else if (event is NeoRFLaunchEventView_Patch) {
                  _stage = event.line;
                }
              });
            case rust_content.NeoRFContentStreamEvent_Completed(:final result):
              setState(() {
                _installing = false;
                _result = result;
                _stage = '安装完成';
              });
            case rust_content.NeoRFContentStreamEvent_Failed(:final message):
              setState(() {
                _installing = false;
                _error = message;
              });
          }
        },
        onError: (Object error, StackTrace stackTrace) {
          if (mounted) {
            setState(() {
              _installing = false;
              _error = neorfErrorMessage(error);
            });
          }
        },
      );
    } catch (error) {
      setState(() {
        _installing = false;
        _error = neorfErrorMessage(error);
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final title = (widget.project.localizedTitle?.trim().isNotEmpty ?? false)
        ? widget.project.localizedTitle!
        : widget.project.title;
    final progress = _total > BigInt.zero
        ? _downloaded.toDouble() / _total.toDouble()
        : null;
    final result = _result;
    return AlertDialog(
      title: Text('安装 $title'),
      content: SizedBox(
        width: 560,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                '${widget.version.name} · ${neorfContentKindLabel(widget.kind.name)}',
                style: Theme.of(context).textTheme.bodySmall,
              ),
              const SizedBox(height: 14),
              if (widget.controller.instances.isEmpty)
                const NeoRFNotice(
                  message: '还没有实例。请先到“下载 > 游戏下载”创建实例，再回到这里安装内容。',
                  kind: NeoRFNoticeKind.warning,
                )
              else
                _LabeledDropdown<String>(
                  label: '安装到实例',
                  value: _targetId,
                  enabled: !_installing,
                  items: [
                    for (final instance in widget.controller.instances)
                      DropdownMenuItem(
                        value: instance.id,
                        child: Text(
                          '${instance.name} · ${instance.version} · ${neorfLoaderLabel(instance.loaderKind)}',
                        ),
                      ),
                  ],
                  onChanged: (value) => setState(() => _targetId = value),
                ),
              const SizedBox(height: 14),
              if (_installing) ...[
                Row(
                  children: [
                    const SizedBox(
                      width: 16,
                      height: 16,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    ),
                    const SizedBox(width: 10),
                    Expanded(child: Text(_stage)),
                  ],
                ),
                const SizedBox(height: 10),
                LinearProgressIndicator(value: progress),
                if (_total > BigInt.zero) ...[
                  const SizedBox(height: 6),
                  Text(
                    '${neorfFormatBytes(_downloaded.toDouble())} / ${neorfFormatBytes(_total.toDouble())}',
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                ],
              ],
              if (_error != null)
                NeoRFNotice(message: _error!, kind: NeoRFNoticeKind.error),
              if (result != null) ...[
                NeoRFNotice(
                  message:
                      '已安装 ${result.installedPaths.length} 个文件，共 ${neorfFormatBytes(result.bytes.toDouble())}。',
                  kind: NeoRFNoticeKind.success,
                ),
                for (final warning in result.warnings) ...[
                  const SizedBox(height: 8),
                  NeoRFNotice(message: warning, kind: NeoRFNoticeKind.warning),
                ],
              ],
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: _installing ? null : () => Navigator.pop(context),
          child: const Text('关闭'),
        ),
        FilledButton.icon(
          onPressed:
              _installing ||
                  widget.controller.instances.isEmpty ||
                  result != null
              ? null
              : _install,
          icon: const NeoRFIcon(icon: NeoRFLucideIcons.download, size: 19),
          label: Text(_installing ? '正在安装' : '开始安装'),
        ),
      ],
    );
  }
}
