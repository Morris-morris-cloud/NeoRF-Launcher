import 'package:material_ui/material_ui.dart';

import '../app_controller.dart';
import '../app_models.dart';
import '../src/rust/api/types.dart';
import 'accounts_panel.dart';
import 'instances_panel.dart';
import 'neorf_icons.dart';
import 'neorf_management_dialog.dart';
import 'neorf_widgets.dart';

class HomePage extends StatelessWidget {
  const HomePage({
    super.key,
    required this.controller,
    required this.onOpenDownload,
  });

  final AppController controller;
  final VoidCallback onOpenDownload;

  Future<void> _openAccountManager(BuildContext context) {
    return showNeoRFManagementDialog(
      context: context,
      controller: controller,
      title: '账号管理',
      builder: (_) => AccountsPanel(controller: controller),
    );
  }

  Future<void> _openInstanceManager(BuildContext context) {
    return showNeoRFManagementDialog(
      context: context,
      controller: controller,
      title: '实例管理',
      builder: (dialogContext) => InstancesPanel(
        controller: controller,
        onOpenDownload: () {
          Navigator.pop(dialogContext);
          onOpenDownload();
        },
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final instance = controller.selectedInstance;
    final account = controller.selectedAccount;
    return Padding(
      padding: const EdgeInsets.fromLTRB(
        NeoRFInsets.screen,
        0,
        NeoRFInsets.screen,
        NeoRFInsets.screen,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (controller.operationError != null) ...[
            NeoRFNotice(
              message: controller.operationError!,
              kind: NeoRFNoticeKind.error,
              action: TextButton(
                onPressed: controller.clearOperationError,
                child: const Text('关闭'),
              ),
            ),
            const SizedBox(height: NeoRFSpacing.md),
          ],
          const Spacer(),
          Row(
            crossAxisAlignment: CrossAxisAlignment.end,
            children: [
              Expanded(
                child: _LaunchVersion(
                  key: const ValueKey('launch-status'),
                  instance: instance,
                  onManage: () => _openInstanceManager(context),
                ),
              ),
              const SizedBox(width: NeoRFSpacing.lg),
              SizedBox(
                width: NeoRFControls.compactActionWidth,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Row(
                      mainAxisAlignment: MainAxisAlignment.center,
                      children: [
                        Flexible(
                          child: _DropdownShell(
                            key: const ValueKey('account-choice'),
                            alignEnd: true,
                            menuWidth: 280,
                            triggerBuilder: (context, toggle) {
                              return _AccountSwitchButton(
                                account: account,
                                onTap: () {
                                  if (controller.accounts.isEmpty) {
                                    _openAccountManager(context);
                                  } else {
                                    toggle();
                                  }
                                },
                              );
                            },
                            menuBuilder: (context, close) {
                              return [
                                for (final option in controller.accounts)
                                  _MenuOption(
                                    selected:
                                        option.accountId ==
                                        controller.settings.selectedAccountId,
                                    title: option.name,
                                    subtitle: neorfAccountKindLabel(option),
                                    onTap: () async {
                                      close();
                                      await controller.selectAccount(
                                        option.accountId,
                                      );
                                    },
                                  ),
                              ];
                            },
                          ),
                        ),
                        const SizedBox(width: 4),
                        Transform.translate(
                          offset: const Offset(0, 1),
                          child: _ManagerButton(
                            small: true,
                            tooltip: '账号管理',
                            onTap: () => _openAccountManager(context),
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 2),
                    _LaunchButton(
                      key: const ValueKey('launch-button'),
                      controller: controller,
                    ),
                  ],
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _ManagerButton extends StatelessWidget {
  const _ManagerButton({
    required this.tooltip,
    required this.onTap,
    this.small = false,
  });

  final String tooltip;
  final VoidCallback onTap;
  final bool small;

  @override
  Widget build(BuildContext context) {
    final iconSize = small ? 8.0 : 14.0;
    final padding = iconSize * 2 / 7;
    final radius = iconSize * 4 / 7;
    final gap = iconSize / 14;
    return Tooltip(
      message: tooltip,
      child: Material(
        color: NeoRFColors.textPrimary.withValues(alpha: 0.06),
        borderRadius: BorderRadius.circular(radius),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: onTap,
          borderRadius: BorderRadius.circular(radius),
          hoverColor: NeoRFColors.textPrimary.withValues(alpha: 0.06),
          highlightColor: NeoRFColors.textPrimary.withValues(alpha: 0.08),
          splashColor: NeoRFColors.accent.withValues(alpha: 0.10),
          child: Padding(
            padding: EdgeInsets.all(padding),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                NeoRFIcon(
                  icon: NeoRFLucideIcons.chevronUp,
                  size: iconSize,
                  color: NeoRFColors.textMuted,
                ),
                SizedBox(height: gap),
                NeoRFIcon(
                  icon: NeoRFLucideIcons.chevronDown,
                  size: iconSize,
                  color: NeoRFColors.textMuted,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _AccountSwitchButton extends StatelessWidget {
  const _AccountSwitchButton({required this.account, required this.onTap});

  final NeoRFAccountView? account;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final name = account?.name.trim();
    final label = name == null || name.isEmpty ? '未选择账户' : name;
    return Material(
      color: Colors.transparent,
      borderRadius: BorderRadius.circular(10),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(10),
        hoverColor: NeoRFColors.textPrimary.withValues(alpha: 0.06),
        highlightColor: NeoRFColors.textPrimary.withValues(alpha: 0.08),
        splashColor: NeoRFColors.accent.withValues(alpha: 0.10),
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 4),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              _SkinAvatar(account: account, size: 24),
              const SizedBox(width: 8),
              Flexible(
                child: Text(
                  label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    color: NeoRFColors.textPrimary,
                    fontSize: NeoRFType.option,
                    fontWeight: FontWeight.w500,
                    letterSpacing: 0.1,
                    height: 1.25,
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

class _LaunchVersion extends StatelessWidget {
  const _LaunchVersion({
    super.key,
    required this.instance,
    required this.onManage,
  });

  final NeoRFInstanceInfo? instance;
  final VoidCallback onManage;

  @override
  Widget build(BuildContext context) {
    final versionStyle = TextStyle(
      color: NeoRFColors.textPrimary,
      fontSize: NeoRFType.display,
      fontWeight: FontWeight.w500,
      fontFeatures: const [FontFeature.tabularFigures()],
      letterSpacing: -1.5,
      height: 1.0,
    );
    final loaderStyle = TextStyle(
      color: NeoRFColors.textMuted,
      fontSize: NeoRFType.compactLoader,
      fontWeight: FontWeight.w500,
      fontFeatures: const [FontFeature.tabularFigures()],
      letterSpacing: 0.25,
      height: 1.0,
    );
    if (instance == null) {
      return Text(
        'Minecraft',
        key: const ValueKey('launch-title'),
        maxLines: 1,
        softWrap: false,
        style: versionStyle.copyWith(color: NeoRFColors.textMuted),
      );
    }
    return Transform.translate(
      offset: const Offset(0, 6),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.baseline,
        textBaseline: TextBaseline.alphabetic,
        children: [
          Flexible(
            child: Text(
              _versionLabel(instance),
              key: const ValueKey('launch-title-version'),
              maxLines: 1,
              softWrap: false,
              overflow: TextOverflow.ellipsis,
              style: versionStyle,
            ),
          ),
          const SizedBox(width: 6),
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                _loaderName(instance),
                key: const ValueKey('launch-title-loader'),
                maxLines: 1,
                softWrap: false,
                style: loaderStyle,
              ),
              const SizedBox(width: 6),
              Transform.translate(
                offset: const Offset(0, 4.5),
                child: _ManagerButton(tooltip: '实例管理', onTap: onManage),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _DropdownShell extends StatefulWidget {
  const _DropdownShell({
    super.key,
    required this.alignEnd,
    required this.menuWidth,
    required this.triggerBuilder,
    required this.menuBuilder,
  });

  final bool alignEnd;
  final double menuWidth;
  final Widget Function(BuildContext context, VoidCallback toggle)
  triggerBuilder;
  final List<Widget> Function(BuildContext context, VoidCallback close)
  menuBuilder;

  @override
  State<_DropdownShell> createState() => _DropdownShellState();
}

class _DropdownShellState extends State<_DropdownShell> {
  final OverlayPortalController _portal = OverlayPortalController();
  final GlobalKey _anchorKey = GlobalKey();
  bool _open = false;

  void _toggle() {
    if (_open) {
      _close();
      return;
    }
    setState(() => _open = true);
    _portal.show();
  }

  void _close() {
    if (!_open) {
      return;
    }
    setState(() => _open = false);
    _portal.hide();
  }

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      key: _anchorKey,
      child: OverlayPortal(
        controller: _portal,
        overlayChildBuilder: (context) {
          final anchorContext = _anchorKey.currentContext;
          final overlayState = Overlay.of(context);
          final anchorBox = anchorContext?.findRenderObject() as RenderBox?;
          final overlayBox =
              overlayState.context.findRenderObject() as RenderBox?;
          if (anchorBox == null ||
              overlayBox == null ||
              !anchorBox.attached ||
              !overlayBox.attached) {
            return const SizedBox.shrink();
          }
          final anchorTopLeft = anchorBox.localToGlobal(
            Offset.zero,
            ancestor: overlayBox,
          );
          final overlaySize = overlayBox.size;
          final left = widget.alignEnd
              ? anchorTopLeft.dx + anchorBox.size.width - widget.menuWidth
              : anchorTopLeft.dx;
          return Positioned.fill(
            child: Stack(
              children: [
                Positioned.fill(
                  child: GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onTap: _close,
                  ),
                ),
                Positioned(
                  left: left.clamp(
                    8.0,
                    overlaySize.width - widget.menuWidth - 8,
                  ),
                  bottom: overlaySize.height - anchorTopLeft.dy + 8,
                  width: widget.menuWidth,
                  child: _DropdownPanel(
                    width: widget.menuWidth,
                    children: widget.menuBuilder(context, _close),
                  ),
                ),
              ],
            ),
          );
        },
        child: widget.triggerBuilder(context, _toggle),
      ),
    );
  }
}

class _DropdownPanel extends StatelessWidget {
  const _DropdownPanel({required this.width, required this.children});

  final double width;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: NeoRFColors.surface,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(NeoRFRadii.card),
        side: const BorderSide(color: NeoRFColors.border),
      ),
      clipBehavior: Clip.antiAlias,
      child: SizedBox(
        width: width,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxHeight: 360),
          child: SingleChildScrollView(
            padding: const EdgeInsets.symmetric(vertical: 6),
            child: Column(mainAxisSize: MainAxisSize.min, children: children),
          ),
        ),
      ),
    );
  }
}

class _MenuOption extends StatelessWidget {
  const _MenuOption({
    required this.selected,
    required this.title,
    required this.subtitle,
    required this.onTap,
  });

  final bool selected;
  final String title;
  final String subtitle;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return InkWell(
      onTap: onTap,
      hoverColor: NeoRFColors.textPrimary.withValues(alpha: 0.05),
      splashColor: NeoRFColors.accentSoft,
      highlightColor: NeoRFColors.accentSoft,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        child: Row(
          children: [
            NeoRFIcon(
              icon: selected
                  ? NeoRFLucideIcons.circleDot
                  : NeoRFLucideIcons.circle,
              size: 18,
              color: selected ? NeoRFColors.accent : NeoRFColors.textMuted,
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(
                      color: NeoRFColors.textPrimary,
                      fontSize: 15,
                      fontWeight: FontWeight.w500,
                      height: 1.3,
                    ),
                  ),
                  if (subtitle.isNotEmpty) ...[
                    const SizedBox(height: 2),
                    Text(
                      subtitle,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        color: NeoRFColors.textMuted,
                        fontSize: 12,
                        height: 1.3,
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _SkinAvatar extends StatelessWidget {
  const _SkinAvatar({required this.account, required this.size});

  final NeoRFAccountView? account;
  final double size;

  @override
  Widget build(BuildContext context) {
    final account = this.account;
    final url = account == null ? null : _skinAvatarUrl(account);
    return ClipRRect(
      borderRadius: BorderRadius.circular(size * 0.22),
      child: SizedBox(
        width: size,
        height: size,
        child: Stack(
          fit: StackFit.expand,
          children: [
            DecoratedBox(
              decoration: const BoxDecoration(color: NeoRFColors.surfaceAlt),
              child: Center(
                child: NeoRFIcon(
                  icon: NeoRFLucideIcons.userRound,
                  size: size * 0.62,
                  color: NeoRFColors.textMuted,
                ),
              ),
            ),
            if (url != null)
              ClipRect(
                child: Align(
                  alignment: const Alignment(-0.714285714, -0.714285714),
                  widthFactor: 0.125,
                  heightFactor: 0.125,
                  child: Image.network(
                    url,
                    width: size * 8,
                    height: size * 8,
                    fit: BoxFit.fill,
                    filterQuality: FilterQuality.none,
                    frameBuilder:
                        (context, child, frame, wasSynchronouslyLoaded) {
                          if (wasSynchronouslyLoaded || frame != null) {
                            return child;
                          }
                          return const SizedBox.shrink();
                        },
                    errorBuilder: (context, error, stackTrace) =>
                        const SizedBox.shrink(),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

String? _skinAvatarUrl(NeoRFAccountView account) {
  for (final skin in account.skins) {
    if ((skin.state ?? '').toLowerCase() == 'active' &&
        skin.url.trim().isNotEmpty) {
      return skin.url;
    }
  }
  for (final skin in account.skins) {
    if (skin.url.trim().isNotEmpty) {
      return skin.url;
    }
  }
  return null;
}

String _versionLabel(NeoRFInstanceInfo? instance) {
  if (instance == null) {
    return '未选择版本';
  }
  final version = instance.version.trim();
  if (version.isNotEmpty) {
    return version;
  }
  final name = instance.name.trim();
  return name.isEmpty ? '未选择版本' : name;
}

String _loaderName(NeoRFInstanceInfo? instance) {
  if (instance == null) {
    return '';
  }
  if (!instance.hasLoader) {
    return '纯原版';
  }
  return neorfLoaderLabel(instance.loaderKind);
}

class _LaunchButton extends StatelessWidget {
  const _LaunchButton({super.key, required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final running = controller.isRunning;
    final stopping = controller.isStopping;
    final loading = controller.isLaunching;
    final enabled = controller.canStart || running || stopping;
    const actionWidth = NeoRFControls.compactActionWidth;
    const actionHeight = NeoRFControls.compactActionHeight;
    const radius = NeoRFControls.compactRadius;
    const actionIcon = NeoRFControls.compactActionIcon;
    final VoidCallback? onTap;
    if (stopping) {
      onTap = null;
    } else if (running) {
      onTap = controller.stopGame;
    } else if (loading) {
      onTap = null;
    } else {
      onTap = enabled ? controller.startSelected : null;
    }
    final tooltip = loading
        ? '正在准备并启动游戏'
        : running
        ? '结束游戏'
        : stopping
        ? '正在等待游戏退出'
        : enabled
        ? '启动游戏'
        : controller.selectedInstance == null
        ? '请先安装或选择实例'
        : '请先添加或选择账号';
    final stopMode = running || stopping;
    final available = loading || (!stopMode && enabled);
    final background = stopMode
        ? NeoRFColors.textPrimary
        : available
        ? NeoRFColors.accent
        : NeoRFColors.surfaceAlt;
    final foreground = available || stopMode
        ? Colors.white
        : NeoRFColors.textMuted;
    final borderColor = available || stopMode
        ? Colors.transparent
        : NeoRFColors.border;
    final icon = loading
        ? Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              SizedBox(
                width: 30,
                height: 30,
                child: CircularProgressIndicator(
                  strokeWidth: 2.6,
                  color: foreground,
                  backgroundColor: Colors.transparent,
                ),
              ),
              const SizedBox(width: 12),
              Text(
                '启动中',
                style: TextStyle(
                  color: foreground,
                  fontSize: 28,
                  fontWeight: FontWeight.w500,
                  letterSpacing: 0.3,
                  height: 1.0,
                ),
              ),
            ],
          )
        : NeoRFIcon(
            icon: stopMode ? NeoRFLucideIcons.square : NeoRFLucideIcons.play,
            size: actionIcon,
            color: foreground,
          );
    final style =
        FilledButton.styleFrom(
          fixedSize: Size(actionWidth, actionHeight),
          padding: EdgeInsets.zero,
          backgroundColor: background,
          disabledBackgroundColor: background,
          foregroundColor: foreground,
          disabledForegroundColor: foreground,
          elevation: 0,
          shadowColor: Colors.transparent,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(radius),
            side: BorderSide(color: borderColor),
          ),
          tapTargetSize: MaterialTapTargetSize.shrinkWrap,
        ).copyWith(
          overlayColor: WidgetStateProperty.resolveWith<Color>((states) {
            if (onTap == null) {
              return Colors.transparent;
            }
            if (states.contains(WidgetState.pressed)) {
              return Colors.white.withValues(alpha: 0.12);
            }
            if (states.contains(WidgetState.hovered)) {
              return Colors.white.withValues(alpha: 0.08);
            }
            if (states.contains(WidgetState.focused)) {
              return Colors.white.withValues(alpha: 0.05);
            }
            return Colors.transparent;
          }),
        );
    return Tooltip(
      message: tooltip,
      child: FilledButton(
        onPressed: onTap,
        style: style,
        child: AnimatedOpacity(
          duration: const Duration(milliseconds: 160),
          opacity: stopping ? 0.68 : 1,
          child: icon,
        ),
      ),
    );
  }
}
