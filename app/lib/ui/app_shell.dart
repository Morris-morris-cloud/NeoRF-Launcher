import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:window_manager/window_manager.dart';

import '../app_controller.dart';
import '../neorf_updates.dart';
import 'download_page.dart';
import 'home_page.dart';
import 'install_task_button.dart';
import 'install_task_controller.dart';
import 'neorf_icons.dart';
import 'neorf_widgets.dart';
import 'settings_page.dart';

class AppShell extends StatefulWidget {
  const AppShell({
    super.key,
    required this.controller,
    this.updateController,
    this.onMinimize,
    this.onClose,
    this.onDrag,
  });

  final AppController controller;
  final NeoRFUpdateController? updateController;
  final VoidCallback? onMinimize;
  final VoidCallback? onClose;
  final VoidCallback? onDrag;

  @override
  State<AppShell> createState() => _AppShellState();
}

class _AppShellState extends State<AppShell> {
  int _tab = 0;
  int _settingsSection = 0;
  final Set<int> _visitedTabs = <int>{0};
  late NeoRFInstallTaskController _installTask;
  NeoRFUpdateController? _updateController;
  bool _ownsUpdateController = false;

  @override
  void initState() {
    super.initState();
    _installTask = NeoRFInstallTaskController(controller: widget.controller);
    _setupUpdateController();
  }

  @override
  void didUpdateWidget(covariant AppShell oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.controller != widget.controller) {
      _installTask.dispose();
      _installTask = NeoRFInstallTaskController(controller: widget.controller);
    }
    if (oldWidget.controller != widget.controller ||
        oldWidget.updateController != widget.updateController) {
      _disposeOwnedUpdateController();
      _setupUpdateController();
    }
  }

  @override
  void dispose() {
    _installTask.dispose();
    _disposeOwnedUpdateController();
    super.dispose();
  }

  void _setupUpdateController() {
    final provided = widget.updateController;
    if (provided != null) {
      _updateController = provided;
      _ownsUpdateController = false;
      _scheduleUpdateCheck(provided);
      return;
    }
    final root = widget.controller.portableRoot;
    if (root == null) {
      _updateController = null;
      return;
    }
    final update = NeoRFUpdateController(
      service: GithubNeoRFUpdateService(homeDirectory: root),
    );
    _updateController = update;
    _ownsUpdateController = true;
    _scheduleUpdateCheck(update);
  }

  void _scheduleUpdateCheck(NeoRFUpdateController update) {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        unawaited(update.check(silent: true));
      }
    });
  }

  void _disposeOwnedUpdateController() {
    if (_ownsUpdateController) {
      _updateController?.dispose();
    }
    _updateController = null;
    _ownsUpdateController = false;
  }

  void _selectTab(int value) {
    setState(() {
      _tab = value;
      _visitedTabs.add(value);
    });
  }

  @override
  Widget build(BuildContext context) {
    final controller = widget.controller;
    return Scaffold(
      backgroundColor: NeoRFColors.background,
      body: Stack(
        children: [
          Positioned.fill(
            child: Column(
              children: [
                _TitleBar(
                  selectedTab: _tab,
                  onTabSelected: _selectTab,
                  onMinimize: widget.onMinimize,
                  onClose: widget.onClose,
                  onDrag: widget.onDrag,
                ),
                if (controller.startupError != null)
                  Padding(
                    padding: const EdgeInsets.fromLTRB(22, 0, 22, 10),
                    child: NeoRFNotice(
                      message: controller.startupError!,
                      kind: NeoRFNoticeKind.error,
                    ),
                  ),
                Expanded(
                  child: IndexedStack(
                    index: _tab,
                    children: [
                      TickerMode(
                        enabled: _tab == 0,
                        child: HomePage(
                          controller: controller,
                          onOpenDownload: () => _selectTab(1),
                        ),
                      ),
                      TickerMode(
                        enabled: _tab == 1,
                        child: _visitedTabs.contains(1)
                            ? DownloadPage(
                                controller: controller,
                                installTask: _installTask,
                              )
                            : const SizedBox.shrink(),
                      ),
                      TickerMode(
                        enabled: _tab == 2,
                        child: _visitedTabs.contains(2)
                            ? SettingsPage(
                                controller: controller,
                                section: _settingsSection,
                                onSectionChanged: (value) =>
                                    setState(() => _settingsSection = value),
                                updateController: _updateController,
                              )
                            : const SizedBox.shrink(),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
          Positioned(
            right: 24,
            bottom: 18,
            child: NeoRFInstallTaskButton(task: _installTask),
          ),
        ],
      ),
    );
  }
}

class _TitleBar extends StatelessWidget {
  const _TitleBar({
    required this.selectedTab,
    required this.onTabSelected,
    this.onMinimize,
    this.onClose,
    this.onDrag,
  });

  final int selectedTab;
  final ValueChanged<int> onTabSelected;
  final VoidCallback? onMinimize;
  final VoidCallback? onClose;
  final VoidCallback? onDrag;

  @override
  Widget build(BuildContext context) {
    const tabs = <String>['启动', '下载', '设置'];
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onPanStart: (_) {
        if (onDrag != null) {
          onDrag!();
        } else {
          WindowManager.instance.getCurrent()?.startDragging();
        }
      },
      child: SizedBox(
        height: 80,
        child: Stack(
          children: [
            Positioned.fill(
              child: Padding(
                padding: const EdgeInsets.only(
                  left: NeoRFInsets.screen,
                  right: NeoRFInsets.screen - _WindowButton.inset,
                ),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.center,
                  children: [
                    Image.asset(
                      'assets/logo.png',
                      key: const ValueKey('titlebar-logo'),
                      width: 48,
                      height: 48,
                    ),
                    const Spacer(),
                    _WindowButton(
                      icon: NeoRFLucideIcons.minus,
                      tooltip: '最小化',
                      onPressed:
                          onMinimize ??
                          () => WindowManager.instance.getCurrent()?.minimize(),
                    ),
                    const SizedBox(width: 4),
                    _WindowButton(
                      icon: NeoRFLucideIcons.x,
                      tooltip: '关闭',
                      danger: true,
                      onPressed:
                          onClose ??
                          () => WindowManager.instance.getCurrent()?.close(),
                    ),
                  ],
                ),
              ),
            ),
            Positioned.fill(
              child: Center(
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    for (var index = 0; index < tabs.length; index++)
                      _TitleTab(
                        label: tabs[index],
                        selected: selectedTab == index,
                        onTap: () => onTabSelected(index),
                      ),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _TitleTab extends StatelessWidget {
  const _TitleTab({
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final String label;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final labelStyle =
        (Theme.of(context).textTheme.titleMedium ?? const TextStyle()).copyWith(
          color: selected
              ? NeoRFColors.accent
              : NeoRFColors.textMuted.withValues(alpha: 0.78),
          fontSize: NeoRFType.label,
          fontWeight: FontWeight.w500,
          letterSpacing: 0.2,
          height: 1.3,
        );
    return TextButton(
      key: ValueKey('title-tab-$label'),
      onPressed: onTap,
      style: ButtonStyle(
        minimumSize: const WidgetStatePropertyAll(Size(0, 80)),
        padding: const WidgetStatePropertyAll(
          EdgeInsets.symmetric(horizontal: 20),
        ),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
        overlayColor: WidgetStateProperty.resolveWith((states) {
          if (states.contains(WidgetState.pressed)) {
            return const Color(0x10111310);
          }
          if (states.contains(WidgetState.hovered) ||
              states.contains(WidgetState.focused)) {
            return const Color(0x08111310);
          }
          return Colors.transparent;
        }),
        backgroundColor: const WidgetStatePropertyAll(Colors.transparent),
        shape: const WidgetStatePropertyAll(
          RoundedRectangleBorder(
            borderRadius: BorderRadius.all(Radius.circular(NeoRFRadii.control)),
          ),
        ),
      ),
      child: SizedBox(
        height: 80,
        child: Stack(
          alignment: Alignment.center,
          children: [
            AnimatedDefaultTextStyle(
              duration: const Duration(milliseconds: 180),
              curve: Curves.easeOutCubic,
              style: labelStyle,
              child: Text(label),
            ),
            if (selected)
              Positioned(
                left: 0,
                right: 0,
                bottom: 18,
                child: Center(
                  child: SizedBox(
                    key: ValueKey('title-tab-indicator-$label'),
                    width: NeoRFControls.indicatorWidth,
                    height: NeoRFControls.indicatorHeight,
                    child: const DecoratedBox(
                      decoration: BoxDecoration(
                        color: NeoRFColors.accent,
                        borderRadius: BorderRadius.all(Radius.circular(2)),
                      ),
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _WindowButton extends StatelessWidget {
  const _WindowButton({
    required this.icon,
    required this.tooltip,
    required this.onPressed,
    this.danger = false,
  });

  static const double inset = 8;

  final String icon;
  final String tooltip;
  final VoidCallback onPressed;
  final bool danger;

  @override
  Widget build(BuildContext context) {
    return IconButton(
      tooltip: tooltip,
      onPressed: onPressed,
      icon: NeoRFIcon(icon: icon),
      style: ButtonStyle(
        backgroundColor: WidgetStateProperty.resolveWith((states) {
          final highlighted =
              states.contains(WidgetState.hovered) ||
              states.contains(WidgetState.pressed);
          if (!highlighted) {
            return Colors.transparent;
          }
          return danger ? const Color(0x16C0392B) : const Color(0x0F111411);
        }),
        foregroundColor: WidgetStateProperty.resolveWith((states) {
          if (states.contains(WidgetState.hovered) ||
              states.contains(WidgetState.pressed) ||
              states.contains(WidgetState.focused)) {
            return danger ? const Color(0xFFB42318) : NeoRFColors.textPrimary;
          }
          return NeoRFColors.textMuted;
        }),
        overlayColor: const WidgetStatePropertyAll(Colors.transparent),
        shape: const WidgetStatePropertyAll(CircleBorder()),
        padding: const WidgetStatePropertyAll(EdgeInsets.zero),
        minimumSize: const WidgetStatePropertyAll(Size(40, 40)),
        fixedSize: const WidgetStatePropertyAll(Size(40, 40)),
        iconSize: const WidgetStatePropertyAll(24),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
        animationDuration: const Duration(milliseconds: 160),
      ),
    );
  }
}
