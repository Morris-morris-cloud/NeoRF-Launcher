import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../app_models.dart';
import 'install_task_controller.dart';
import 'neorf_icons.dart';
import 'neorf_widgets.dart';

class NeoRFInstallTaskButton extends StatelessWidget {
  const NeoRFInstallTaskButton({super.key, required this.task});

  final NeoRFInstallTaskController task;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: task,
      builder: (context, _) {
        if (!task.visible) {
          return const SizedBox.shrink();
        }
        final failed = task.error != null;
        final color = failed ? NeoRFColors.textMuted : NeoRFColors.accent;
        return Tooltip(
          message: '查看下载详情',
          child: SizedBox(
            key: const ValueKey('install-task-button'),
            width: 46,
            height: 46,
            child: Stack(
              alignment: Alignment.center,
              children: [
                Positioned.fill(
                  child: CircularProgressIndicator(
                    value: task.running ? task.progress : 1,
                    strokeWidth: 3,
                    color: color,
                    backgroundColor: NeoRFColors.border,
                  ),
                ),
                Positioned(
                  left: 6,
                  top: 6,
                  right: 6,
                  bottom: 6,
                  child: Material(
                    color: color,
                    shape: const CircleBorder(),
                    clipBehavior: Clip.antiAlias,
                    child: InkWell(
                      customBorder: const CircleBorder(),
                      onTap: () => showDialog<void>(
                        context: context,
                        builder: (_) => _InstallTaskDialog(task: task),
                      ),
                      child: NeoRFIcon(
                        icon: task.running
                            ? NeoRFLucideIcons.download
                            : failed
                            ? NeoRFLucideIcons.circleAlert
                            : NeoRFLucideIcons.check,
                        color: Colors.white,
                        size: 18,
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}

class _InstallTaskDialog extends StatelessWidget {
  const _InstallTaskDialog({required this.task});

  final NeoRFInstallTaskController task;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: task,
      builder: (context, _) {
        final progress = task.progress;
        final error = task.error;
        final result = task.result;
        return AlertDialog(
          title: const Text('下载任务'),
          content: SizedBox(
            width: 460,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  task.title,
                  style: Theme.of(context).textTheme.titleMedium
                      ?.copyWith(fontWeight: FontWeight.w600),
                ),
                const SizedBox(height: 14),
                if (error != null)
                  NeoRFNotice(message: error, kind: NeoRFNoticeKind.error)
                else if (result != null)
                  NeoRFNotice(message: result, kind: NeoRFNoticeKind.success)
                else ...[
                  Row(
                    children: [
                      const NeoRFIcon(
                        icon: NeoRFLucideIcons.download,
                        size: 17,
                        color: NeoRFColors.accent,
                      ),
                      const SizedBox(width: 8),
                      Expanded(child: Text(task.stage)),
                      if (task.speed != null)
                        Text(
                          '${neorfFormatBytes(task.speed!)}/s',
                          style: Theme.of(context).textTheme.bodySmall,
                        ),
                    ],
                  ),
                  const SizedBox(height: 10),
                  ClipRRect(
                    borderRadius: BorderRadius.circular(4),
                    child: LinearProgressIndicator(
                      value: progress,
                      minHeight: 7,
                    ),
                  ),
                  if (task.total > BigInt.zero) ...[
                    const SizedBox(height: 8),
                    Text(
                      '${neorfFormatBytes(task.downloaded.toDouble())} / ${neorfFormatBytes(task.total.toDouble())}'
                      '${progress == null ? '' : ' · ${(progress * 100).toStringAsFixed(0)}%'}',
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                  ],
                ],
              ],
            ),
          ),
          actions: task.running
              ? [
                  TextButton(
                    onPressed: task.canCancel
                        ? () => unawaited(task.cancel())
                        : null,
                    child: const Text('取消下载'),
                  ),
                  FilledButton(
                    onPressed: () => Navigator.pop(context),
                    child: const Text('收起'),
                  ),
                ]
              : [
                  FilledButton(
                    onPressed: () {
                      task.dismiss();
                      Navigator.pop(context);
                    },
                    child: const Text('关闭'),
                  ),
                ],
        );
      },
    );
  }
}
