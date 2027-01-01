import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../app_controller.dart';
import '../app_models.dart';
import '../src/rust/api/instances.dart' as rust_instances;
import '../src/rust/api/launch.dart' as rust_launch;
import '../src/rust/api/types.dart';
import 'neorf_icons.dart';
import 'neorf_widgets.dart';
import 'smooth_scroll_controller.dart';

class InstancesPanel extends StatefulWidget {
  const InstancesPanel({
    super.key,
    required this.controller,
    required this.onOpenDownload,
  });

  final AppController controller;
  final VoidCallback onOpenDownload;

  @override
  State<InstancesPanel> createState() => _InstancesPanelState();
}

class _InstancesPanelState extends State<InstancesPanel> {
  final Map<String, BigInt> _usage = <String, BigInt>{};
  final Set<String> _loadingUsage = <String>{};
  final _scroll = NeoRFSmoothScrollController();

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  Future<void> _measure(NeoRFInstanceInfo instance) async {
    setState(() => _loadingUsage.add(instance.id));
    try {
      final bytes = await rust_instances.neorfInstanceDiskUsage(
        root: widget.controller.settings.gameRoot,
        id: instance.id,
      );
      if (mounted) {
        setState(() => _usage[instance.id] = bytes);
      }
    } catch (error) {
      if (mounted) {
        neorfShowMessage(context, neorfErrorMessage(error), error: true);
      }
    } finally {
      if (mounted) {
        setState(() => _loadingUsage.remove(instance.id));
      }
    }
  }

  Future<void> _delete(NeoRFInstanceInfo instance) async {
    final mode = await showDialog<String>(
      context: context,
      builder: (dialogContext) {
        return AlertDialog(
          title: Text('删除实例 ${instance.name}'),
          content: const SizedBox(
            width: 500,
            child: SelectableText(
              '实例目录中的存档、配置、模组和日志都会一并删除。移至回收站后仍可从系统回收站恢复；永久删除不可恢复。',
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(dialogContext),
              child: const Text('取消'),
            ),
            OutlinedButton(
              onPressed: () => Navigator.pop(dialogContext, 'permanent'),
              child: const Text('永久删除'),
            ),
            FilledButton(
              style: FilledButton.styleFrom(
                backgroundColor: NeoRFColors.running,
              ),
              onPressed: () => Navigator.pop(dialogContext, 'recycle'),
              child: const Text('移至回收站'),
            ),
          ],
        );
      },
    );
    if (mode == null || !mounted) {
      return;
    }
    try {
      final result = await widget.controller.deleteInstance(
        instance,
        permanent: mode == 'permanent',
      );
      if (mounted) {
        _usage.remove(instance.id);
        neorfShowMessage(context, '已删除 ${result.id}，方式：${result.method}');
      }
    } catch (error) {
      if (mounted) {
        neorfShowMessage(context, neorfErrorMessage(error), error: true);
      }
    }
  }

  Future<void> _edit(NeoRFInstanceInfo instance) async {
    final changed = await showDialog<NeoRFInstanceInfo>(
      context: context,
      builder: (_) => _InstanceEditDialog(instance: instance),
    );
    if (changed == null || !mounted) {
      return;
    }
    try {
      await widget.controller.upsertInstance(changed);
      if (mounted) {
        neorfShowMessage(context, '实例信息已保存');
      }
    } catch (error) {
      if (mounted) {
        neorfShowMessage(context, neorfErrorMessage(error), error: true);
      }
    }
  }

  Future<void> _repair(NeoRFInstanceInfo instance) async {
    await showDialog<void>(
      context: context,
      builder: (_) => _InstanceRepairDialog(
        controller: widget.controller,
        instance: instance,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final controller = widget.controller;
    return Stack(
      children: [
        Positioned.fill(
          child: SingleChildScrollView(
            controller: _scroll,
            padding: const EdgeInsets.only(bottom: 92),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                const NeoRFSectionLabel(title: '实例'),
                controller.instances.isEmpty
                    ? NeoRFCard(
                        padding: const EdgeInsets.all(12),
                        child: NeoRFEmptyState(
                          icon: NeoRFLucideIcons.package,
                          title: '还没有实例',
                          message: '选择版本和加载器即可安装',
                          action: FilledButton.icon(
                            onPressed: widget.onOpenDownload,
                            icon: const NeoRFIcon(
                              icon: NeoRFLucideIcons.download,
                              size: 19,
                            ),
                            label: const Text('前往下载'),
                          ),
                        ),
                      )
                    : Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          for (final instance in controller.instances) ...[
                            _InstanceCard(
                              instance: instance,
                              selected:
                                  instance.id ==
                                  controller.settings.selectedInstanceId,
                              usage: _usage[instance.id],
                              measuring: _loadingUsage.contains(instance.id),
                              onSelect: () => unawaited(
                                controller.selectInstance(instance.id),
                              ),
                              onEdit: () => unawaited(_edit(instance)),
                              onMeasure: () => unawaited(_measure(instance)),
                              onDelete: () => unawaited(_delete(instance)),
                              onRepair: () => unawaited(_repair(instance)),
                            ),
                            const SizedBox(height: 12),
                          ],
                        ],
                      ),
              ],
            ),
          ),
        ),
        Positioned(
          left: 0,
          right: 0,
          bottom: 14,
          child: Center(
            child: FilledButton.icon(
              key: const ValueKey('instance-install-new'),
              onPressed: widget.onOpenDownload,
              icon: const NeoRFIcon(icon: NeoRFLucideIcons.plus, size: 19),
              label: const Text('安装新实例'),
            ),
          ),
        ),
      ],
    );
  }
}

class _InstanceCard extends StatelessWidget {
  const _InstanceCard({
    required this.instance,
    required this.selected,
    required this.usage,
    required this.measuring,
    required this.onSelect,
    required this.onEdit,
    required this.onMeasure,
    required this.onDelete,
    required this.onRepair,
  });

  final NeoRFInstanceInfo instance;
  final bool selected;
  final BigInt? usage;
  final bool measuring;
  final VoidCallback onSelect;
  final VoidCallback onEdit;
  final VoidCallback onMeasure;
  final VoidCallback onDelete;
  final VoidCallback onRepair;

  @override
  Widget build(BuildContext context) {
    return NeoRFCard(
      padding: const EdgeInsets.all(24),
      color: selected ? NeoRFColors.accentSoft : NeoRFColors.surface,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        Flexible(
                          child: Text(
                            instance.name,
                            style: Theme.of(context).textTheme.titleMedium
                                ?.copyWith(fontSize: 18),
                          ),
                        ),
                        const SizedBox(width: 10),
                        if (selected)
                          Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              const NeoRFIcon(
                                icon: NeoRFLucideIcons.circleCheck,
                                size: 16,
                                color: NeoRFColors.accent,
                              ),
                              const SizedBox(width: 4),
                              Text(
                                '当前实例',
                                style: Theme.of(context).textTheme.bodySmall
                                    ?.copyWith(
                                      color: NeoRFColors.accent,
                                      fontWeight: FontWeight.w600,
                                    ),
                              ),
                            ],
                          ),
                      ],
                    ),
                    const SizedBox(height: 8),
                    Text(
                      'Minecraft ${instance.version} · ${neorfLoaderLabel(instance.loaderKind)}'
                      '${instance.hasLoader ? ' · ${instance.loaderBuild}' : ''}',
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: NeoRFColors.accent,
                        fontWeight: FontWeight.w600,
                        fontSize: 13.5,
                      ),
                    ),
                    const SizedBox(height: 10),
                    SelectableText(
                      '${instance.id}  ·  instances/${instance.id}',
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                    if (instance.hasLoader) ...[
                      const SizedBox(height: 4),
                      SelectableText(
                        instance.loaderPath,
                        style: Theme.of(context).textTheme.bodySmall,
                      ),
                    ],
                  ],
                ),
              ),
              if (usage != null)
                Text(
                  neorfFormatBytes(usage!.toDouble()),
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                    fontWeight: FontWeight.w600,
                    color: NeoRFColors.accent,
                  ),
                ),
            ],
          ),
          const SizedBox(height: 16),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              if (!selected)
                FilledButton.tonal(
                  onPressed: onSelect,
                  child: const Text('设为当前'),
                ),
              OutlinedButton(onPressed: onEdit, child: const Text('编辑')),
              OutlinedButton(onPressed: onRepair, child: const Text('重新安装或修复')),
              OutlinedButton(
                onPressed: measuring ? null : onMeasure,
                child: Text(
                  measuring ? '正在统计' : (usage == null ? '计算占用' : '重新统计占用'),
                ),
              ),
              OutlinedButton(
                style: OutlinedButton.styleFrom(
                  foregroundColor: NeoRFColors.running,
                ),
                onPressed: onDelete,
                child: const Text('删除实例'),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _InstanceEditDialog extends StatefulWidget {
  const _InstanceEditDialog({required this.instance});

  final NeoRFInstanceInfo instance;

  @override
  State<_InstanceEditDialog> createState() => _InstanceEditDialogState();
}

class _InstanceEditDialogState extends State<_InstanceEditDialog> {
  late final TextEditingController _name;
  late final TextEditingController _version;
  late final TextEditingController _build;
  late final TextEditingController _loaderPath;
  late String _loader;
  String? _error;

  @override
  void initState() {
    super.initState();
    _name = TextEditingController(text: widget.instance.name);
    _version = TextEditingController(text: widget.instance.version);
    _build = TextEditingController(text: widget.instance.loaderBuild);
    _loaderPath = TextEditingController(text: widget.instance.loaderPath);
    _loader = widget.instance.loaderKind ?? 'vanilla';
  }

  @override
  void dispose() {
    _name.dispose();
    _version.dispose();
    _build.dispose();
    _loaderPath.dispose();
    super.dispose();
  }

  void _save() {
    final name = _name.text.trim();
    final version = _version.text.trim();
    if (name.isEmpty || version.isEmpty) {
      setState(() => _error = '名称和 Minecraft 版本不能为空');
      return;
    }
    final vanilla = _loader == 'vanilla';
    Navigator.pop(
      context,
      widget.instance.copyWith(
        name: name,
        version: version,
        loaderKind: vanilla ? null : _loader,
        clearLoader: vanilla,
        loaderBuild: vanilla
            ? 'latest'
            : (_build.text.trim().isEmpty ? 'latest' : _build.text.trim()),
        loaderPath: _loaderPath.text.trim().isEmpty
            ? './loader'
            : _loaderPath.text.trim(),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: Text('编辑实例 ${widget.instance.id}'),
      content: SizedBox(
        width: 540,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              TextField(
                controller: _name,
                decoration: const InputDecoration(labelText: '实例名称'),
              ),
              const SizedBox(height: 12),
              TextField(
                controller: _version,
                decoration: const InputDecoration(labelText: 'Minecraft 版本'),
              ),
              const SizedBox(height: 12),
              NeoRFDropdown<String>(
                label: '加载器',
                value: _loader,
                items: [
                  for (final entry in neorfLoaderLabels.entries)
                    DropdownMenuItem(
                      value: entry.key,
                      child: Text(entry.value),
                    ),
                ],
                onChanged: (value) =>
                    setState(() => _loader = value ?? 'vanilla'),
              ),
              if (_loader != 'vanilla') ...[
                const SizedBox(height: 12),
                TextField(
                  controller: _build,
                  decoration: const InputDecoration(labelText: '加载器构建'),
                ),
                const SizedBox(height: 12),
                TextField(
                  controller: _loaderPath,
                  decoration: const InputDecoration(labelText: '加载器目录'),
                ),
              ],
              const SizedBox(height: 12),
              const NeoRFNotice(
                message: '修改游戏版本或加载器后，需要执行“重新安装或修复”来补齐对应文件。',
                kind: NeoRFNoticeKind.info,
              ),
              if (_error != null) ...[
                const SizedBox(height: 10),
                NeoRFNotice(message: _error!, kind: NeoRFNoticeKind.error),
              ],
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('取消'),
        ),
        FilledButton(onPressed: _save, child: const Text('保存')),
      ],
    );
  }
}

class _InstanceRepairDialog extends StatefulWidget {
  const _InstanceRepairDialog({
    required this.controller,
    required this.instance,
  });

  final AppController controller;
  final NeoRFInstanceInfo instance;

  @override
  State<_InstanceRepairDialog> createState() => _InstanceRepairDialogState();
}

class _InstanceRepairDialogState extends State<_InstanceRepairDialog> {
  bool _installing = false;
  int? _taskId;
  String _stage = '将校验并补齐游戏、运行时、加载器和资源文件';
  BigInt _downloaded = BigInt.zero;
  BigInt _total = BigInt.zero;
  String? _error;
  String? _result;
  StreamSubscription<rust_launch.NeoRFInstallerStreamEvent>? _subscription;

  @override
  void dispose() {
    if (_installing && _taskId != null) {
      unawaited(rust_launch.neorfCancelDownloadTask(taskId: _taskId!));
    }
    unawaited(_subscription?.cancel());
    super.dispose();
  }

  Future<void> _start() async {
    setState(() {
      _installing = true;
      _error = null;
      _result = null;
      _downloaded = BigInt.zero;
      _total = BigInt.zero;
      _stage = '正在准备';
    });
    try {
      final taskId = await rust_launch.neorfStartDownloadTask();
      if (!mounted) {
        await rust_launch.neorfCancelDownloadTask(taskId: taskId);
        return;
      }
      _taskId = taskId;
      final options = neorfBuildLaunchOptions(
        widget.controller.settings,
        widget.instance,
      );
      await _subscription?.cancel();
      _subscription = rust_launch
          .neorfPrepareInstallStream(
            options: options,
            accountJson: '',
            taskId: taskId,
          )
          .listen(
            (event) {
              if (!mounted) {
                return;
              }
              switch (event) {
                case rust_launch.NeoRFInstallerStreamEvent_Event(:final event):
                  setState(() {
                    _stage = neorfLaunchEventText(event);
                    if (event is NeoRFLaunchEventView_Progress) {
                      _downloaded = event.downloaded;
                      _total = event.total;
                    } else if (event is NeoRFLaunchEventView_Speed) {
                      _stage =
                          '${neorfLaunchEventText(event)} · ${event.bytesPerSec}';
                    }
                  });
                case rust_launch.NeoRFInstallerStreamEvent_Completed(
                  :final message,
                ):
                  setState(() {
                    _installing = false;
                    _taskId = null;
                    _result = message;
                  });
                  unawaited(widget.controller.reloadInstances());
                case rust_launch.NeoRFInstallerStreamEvent_Failed(
                  :final message,
                ):
                  setState(() {
                    _installing = false;
                    _taskId = null;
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
      if (mounted) {
        setState(() {
          _installing = false;
          _error = neorfErrorMessage(error);
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final progress = _total > BigInt.zero
        ? _downloaded.toDouble() / _total.toDouble()
        : null;
    return AlertDialog(
      title: Text('重新安装或修复 ${widget.instance.name}'),
      content: SizedBox(
        width: 560,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                '${widget.instance.version} · ${neorfLoaderLabel(widget.instance.loaderKind)}',
                style: Theme.of(context).textTheme.bodySmall,
              ),
              const SizedBox(height: 14),
              const NeoRFNotice(
                message: '保留实例中的存档、配置和模组；缺失或损坏的版本文件会重新下载。',
                kind: NeoRFNoticeKind.info,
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
              if (_result != null)
                NeoRFNotice(message: _result!, kind: NeoRFNoticeKind.success),
            ],
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: _installing && _taskId != null
              ? () => unawaited(
                  rust_launch.neorfCancelDownloadTask(taskId: _taskId!),
                )
              : () => Navigator.pop(context),
          child: Text(_installing ? '取消安装' : '关闭'),
        ),
        FilledButton(
          onPressed: _installing ? null : _start,
          child: Text(_result != null ? '再次校验' : '开始'),
        ),
      ],
    );
  }
}
