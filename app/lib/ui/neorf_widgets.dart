import 'package:material_ui/material_ui.dart';

import 'neorf_palette.dart';
import 'neorf_icons.dart';

export 'neorf_palette.dart';

abstract final class NeoRFRadii {
  static const double card = 16;
  static const double inner = 16;
  static const double control = 16;
}

abstract final class NeoRFInsets {
  static const double screen = 24;
}

abstract final class NeoRFType {
  static const double option = 18;
  static const double label = 20;
  static const double compactLoader = 42;
  static const double display = 76;
}

abstract final class NeoRFSpacing {
  static const double xs = 4;
  static const double sm = 8;
  static const double md = 12;
  static const double lg = 16;
  static const double xl = 20;
  static const double xxl = 28;
}

abstract final class NeoRFControls {
  static const double compactActionWidth = 244;
  static const double compactActionHeight = 80;
  static const double compactActionIcon = 44;
  static const double compactRadius = 16;
  static const double indicatorWidth = 20;
  static const double indicatorHeight = 3;
}

abstract final class NeoRFFonts {
  static const String family = 'MiSans';
  static const List<String> fallback = <String>[
    'Microsoft YaHei UI',
    'Microsoft YaHei',
    'Segoe UI',
  ];
  static const List<String> codeFallback = <String>[
    family,
    'Microsoft YaHei UI',
    'Microsoft YaHei',
    'Segoe UI',
  ];
}

ThemeData neorfThemeData({String? fontFamily}) {
  final family = fontFamily ?? NeoRFFonts.family;
  final baseStyle = TextStyle(
    fontFamily: family,
    fontFamilyFallback: NeoRFFonts.fallback,
  );
  final scheme =
      ColorScheme.fromSeed(
        seedColor: NeoRFColors.accent,
        brightness: Brightness.light,
      ).copyWith(
        primary: NeoRFColors.accent,
        onPrimary: Colors.white,
        secondary: NeoRFColors.amber,
        onSecondary: Colors.white,
        surface: NeoRFColors.surface,
        onSurface: NeoRFColors.textPrimary,
        error: NeoRFColors.running,
        outline: NeoRFColors.border,
      );
  return ThemeData(
    useMaterial3: true,
    fontFamily: family,
    fontFamilyFallback: NeoRFFonts.fallback,
    colorScheme: scheme,
    scaffoldBackgroundColor: NeoRFColors.background,
    canvasColor: NeoRFColors.surface,
    dividerColor: NeoRFColors.border,
    splashFactory: InkRipple.splashFactory,
    visualDensity: VisualDensity.standard,
    cardTheme: CardThemeData(
      color: NeoRFColors.surface,
      surfaceTintColor: Colors.transparent,
      elevation: 0,
      margin: EdgeInsets.zero,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(NeoRFRadii.card),
      ),
    ),
    dialogTheme: DialogThemeData(
      backgroundColor: NeoRFColors.surface,
      surfaceTintColor: Colors.transparent,
      elevation: 0,
      shadowColor: Colors.transparent,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(NeoRFRadii.card),
        side: const BorderSide(color: NeoRFColors.border),
      ),
      titleTextStyle: baseStyle.copyWith(
        color: NeoRFColors.textPrimary,
        fontSize: 22,
        fontWeight: FontWeight.w700,
      ),
      contentTextStyle: baseStyle.copyWith(
        color: NeoRFColors.textPrimary,
        fontSize: 14,
        height: 1.5,
      ),
      insetPadding: const EdgeInsets.all(28),
      actionsPadding: const EdgeInsets.fromLTRB(24, 0, 24, 20),
    ),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: NeoRFColors.surfaceAlt,
      isDense: true,
      contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 15),
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(NeoRFRadii.control),
        borderSide: const BorderSide(color: NeoRFColors.border),
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(NeoRFRadii.control),
        borderSide: const BorderSide(color: NeoRFColors.border),
      ),
      focusedBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(NeoRFRadii.control),
        borderSide: const BorderSide(color: NeoRFColors.accent, width: 1.6),
      ),
      disabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(NeoRFRadii.control),
        borderSide: const BorderSide(color: NeoRFColors.border),
      ),
      errorBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(NeoRFRadii.control),
        borderSide: const BorderSide(color: NeoRFColors.running),
      ),
      labelStyle: baseStyle.copyWith(color: NeoRFColors.textMuted),
      floatingLabelStyle: baseStyle.copyWith(
        color: NeoRFColors.accent,
        fontWeight: FontWeight.w600,
      ),
      hintStyle: baseStyle.copyWith(
        color: NeoRFColors.textMuted.withValues(alpha: 0.72),
      ),
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: FilledButton.styleFrom(
        minimumSize: const Size(92, 44),
        padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 12),
        backgroundColor: NeoRFColors.accent,
        foregroundColor: Colors.white,
        disabledBackgroundColor: NeoRFColors.border,
        disabledForegroundColor: NeoRFColors.textMuted,
        elevation: 0,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(NeoRFRadii.control),
        ),
        textStyle: baseStyle.copyWith(
          fontSize: 14,
          fontWeight: FontWeight.w600,
        ),
      ),
    ),
    outlinedButtonTheme: OutlinedButtonThemeData(
      style: OutlinedButton.styleFrom(
        minimumSize: const Size(84, 44),
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
        side: const BorderSide(color: NeoRFColors.border),
        backgroundColor: NeoRFColors.surface,
        foregroundColor: NeoRFColors.textPrimary,
        disabledForegroundColor: NeoRFColors.textMuted,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(NeoRFRadii.control),
        ),
        textStyle: baseStyle.copyWith(
          fontSize: 14,
          fontWeight: FontWeight.w500,
        ),
      ),
    ),
    textButtonTheme: TextButtonThemeData(
      style: TextButton.styleFrom(
        minimumSize: const Size(48, 40),
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
        foregroundColor: NeoRFColors.accent,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(NeoRFRadii.control),
        ),
        textStyle: baseStyle.copyWith(
          fontSize: 14,
          fontWeight: FontWeight.w600,
        ),
      ),
    ),
    iconButtonTheme: IconButtonThemeData(
      style: IconButton.styleFrom(
        foregroundColor: NeoRFColors.textMuted,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(NeoRFRadii.control),
        ),
      ),
    ),
    chipTheme: ChipThemeData(
      backgroundColor: NeoRFColors.surfaceAlt,
      selectedColor: NeoRFColors.accentSoft,
      disabledColor: NeoRFColors.surfaceAlt,
      side: BorderSide.none,
      elevation: 0,
      pressElevation: 0,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(NeoRFRadii.control),
      ),
      labelStyle: baseStyle.copyWith(
        fontSize: 13,
        fontWeight: FontWeight.w500,
        color: NeoRFColors.textPrimary,
      ),
      padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 2),
    ),
    tooltipTheme: TooltipThemeData(
      waitDuration: const Duration(milliseconds: 500),
      decoration: BoxDecoration(
        color: const Color(0xF2111111),
        borderRadius: BorderRadius.circular(NeoRFRadii.control),
      ),
      textStyle: baseStyle.copyWith(
        color: Colors.white,
        fontSize: 12.5,
        fontWeight: FontWeight.w500,
      ),
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 7),
    ),
    snackBarTheme: SnackBarThemeData(
      backgroundColor: NeoRFColors.textPrimary,
      contentTextStyle: baseStyle.copyWith(color: Colors.white, fontSize: 13.5),
      behavior: SnackBarBehavior.floating,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
      elevation: 0,
    ),
    progressIndicatorTheme: const ProgressIndicatorThemeData(
      color: NeoRFColors.accent,
      linearTrackColor: NeoRFColors.accentSoft,
      circularTrackColor: NeoRFColors.accentSoft,
    ),
    textTheme: TextTheme(
      headlineSmall: baseStyle.copyWith(
        fontSize: 24,
        fontWeight: FontWeight.w700,
        color: NeoRFColors.textPrimary,
      ),
      titleLarge: baseStyle.copyWith(
        fontSize: 22,
        fontWeight: FontWeight.w700,
        color: NeoRFColors.textPrimary,
      ),
      titleMedium: baseStyle.copyWith(
        fontSize: 17,
        fontWeight: FontWeight.w700,
        color: NeoRFColors.textPrimary,
      ),
      titleSmall: baseStyle.copyWith(
        fontSize: 15,
        fontWeight: FontWeight.w600,
        color: NeoRFColors.textPrimary,
      ),
      bodyMedium: baseStyle.copyWith(
        fontSize: 14,
        color: NeoRFColors.textPrimary,
        height: 1.4,
      ),
      bodySmall: baseStyle.copyWith(
        fontSize: 13,
        color: NeoRFColors.textMuted,
        height: 1.45,
      ),
      labelLarge: baseStyle.copyWith(
        fontSize: 14,
        fontWeight: FontWeight.w600,
        color: NeoRFColors.textPrimary,
      ),
    ),
  );
}

class NeoRFCard extends StatelessWidget {
  const NeoRFCard({
    super.key,
    required this.child,
    this.padding = const EdgeInsets.all(24),
    this.color = NeoRFColors.surface,
    this.radius = NeoRFRadii.card,
  });

  final Widget child;
  final EdgeInsetsGeometry padding;
  final Color color;
  final double radius;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: color,
      elevation: 0,
      surfaceTintColor: Colors.transparent,
      clipBehavior: Clip.antiAlias,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(radius),
        side: const BorderSide(color: NeoRFColors.border),
      ),
      child: Padding(padding: padding, child: child),
    );
  }
}

class NeoRFPanelHeader extends StatelessWidget {
  const NeoRFPanelHeader({
    super.key,
    required this.title,
    this.icon,
    this.trailing,
  });

  final String title;
  final String? icon;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    return NeoRFCard(
      padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 18),
      child: Row(
        children: [
          if (icon != null) ...[
            NeoRFIcon(icon: icon!, color: NeoRFColors.accent, size: 24),
            const SizedBox(width: 12),
          ],
          Expanded(
            child: Text(
              title,
              style: Theme.of(context).textTheme.titleLarge
                  ?.copyWith(fontSize: 22, fontWeight: FontWeight.w700),
            ),
          ),
          if (trailing != null) ...[const SizedBox(width: 12), trailing!],
        ],
      ),
    );
  }
}

class NeoRFSidebarTile extends StatefulWidget {
  const NeoRFSidebarTile({
    super.key,
    required this.label,
    required this.icon,
    required this.selected,
    required this.onTap,
    this.trailing,
  });

  final String label;
  final String icon;
  final bool selected;
  final VoidCallback onTap;
  final Widget? trailing;

  @override
  State<NeoRFSidebarTile> createState() => _NeoRFSidebarTileState();
}

class _NeoRFSidebarTileState extends State<NeoRFSidebarTile> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final selected = widget.selected;
    final foreground = selected
        ? (_hovered ? NeoRFColors.accentDark : NeoRFColors.accent)
        : (_hovered ? NeoRFColors.textPrimary : NeoRFColors.textMuted);
    final background = _hovered
        ? NeoRFColors.accent.withValues(alpha: selected ? 0.14 : 0.07)
        : Colors.transparent;
    final radius = BorderRadius.circular(8);
    return MouseRegion(
      cursor: SystemMouseCursors.click,
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: AnimatedContainer(
        duration: const Duration(milliseconds: 180),
        curve: Curves.easeOutCubic,
        decoration: BoxDecoration(color: background, borderRadius: radius),
        child: Material(
          color: Colors.transparent,
          borderRadius: radius,
          clipBehavior: Clip.antiAlias,
          child: InkWell(
            onTap: widget.onTap,
            hoverColor: Colors.transparent,
            highlightColor: Colors.transparent,
            splashColor: NeoRFColors.accent.withValues(alpha: 0.08),
            child: Stack(
              children: [
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 12,
                    vertical: 7,
                  ),
                  child: SizedBox(
                    height: 30,
                    child: Row(
                      children: [
                        NeoRFIcon(
                          icon: widget.icon,
                          size: 24,
                          color: foreground,
                        ),
                        const SizedBox(width: 11),
                        Expanded(
                          child: Text(
                            widget.label,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: TextStyle(
                              color: foreground,
                              fontSize: 16,
                              fontWeight: selected
                                  ? FontWeight.w600
                                  : FontWeight.w500,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
                Positioned(
                  left: 0,
                  top: 11,
                  child: AnimatedContainer(
                    duration: const Duration(milliseconds: 180),
                    curve: Curves.easeOutCubic,
                    width: 3,
                    height: 22,
                    decoration: BoxDecoration(
                      color: selected ? NeoRFColors.accent : Colors.transparent,
                      borderRadius: BorderRadius.circular(2),
                    ),
                  ),
                ),
                if (widget.trailing != null)
                  Positioned(
                    right: 12,
                    top: 10,
                    child: SizedBox(
                      width: 24,
                      height: 24,
                      child: AnimatedSwitcher(
                        duration: const Duration(milliseconds: 150),
                        switchInCurve: Curves.easeOutCubic,
                        switchOutCurve: Curves.easeInCubic,
                        transitionBuilder: (child, animation) => FadeTransition(
                          opacity: animation,
                          child: ScaleTransition(
                            scale: Tween<double>(
                              begin: 0.85,
                              end: 1,
                            ).animate(animation),
                            child: child,
                          ),
                        ),
                        child: _hovered
                            ? KeyedSubtree(
                                key: const ValueKey('sidebar-trailing-visible'),
                                child: widget.trailing!,
                              )
                            : const SizedBox.shrink(
                                key: ValueKey('sidebar-trailing-hidden'),
                              ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class NeoRFSidebarLabel extends StatelessWidget {
  const NeoRFSidebarLabel(this.label, {super.key});

  final String label;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 12.67, 12, 8),
      child: Text(
        label,
        style: const TextStyle(
          color: NeoRFColors.textMuted,
          fontSize: 13,
          fontWeight: FontWeight.w600,
          letterSpacing: 0.6,
        ),
      ),
    );
  }
}

class NeoRFSectionLabel extends StatelessWidget {
  const NeoRFSectionLabel({
    super.key,
    required this.title,
    this.subtitle,
    this.trailing,
  });

  final String title;
  final String? subtitle;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(24, 0, 24, 8),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.center,
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  title,
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                    color: NeoRFColors.textMuted,
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                    letterSpacing: 0.6,
                  ),
                ),
                if (subtitle != null) ...[
                  const SizedBox(height: 4),
                  Text(subtitle!, style: Theme.of(context).textTheme.bodySmall),
                ],
              ],
            ),
          ),
          ?trailing,
        ],
      ),
    );
  }
}

class NeoRFNotice extends StatelessWidget {
  const NeoRFNotice({
    super.key,
    required this.message,
    this.kind = NeoRFNoticeKind.info,
    this.action,
  });

  final String message;
  final NeoRFNoticeKind kind;
  final Widget? action;

  @override
  Widget build(BuildContext context) {
    final color = switch (kind) {
      NeoRFNoticeKind.info => NeoRFColors.accent,
      NeoRFNoticeKind.success => NeoRFColors.success,
      NeoRFNoticeKind.warning => NeoRFColors.textPrimary,
      NeoRFNoticeKind.error => NeoRFColors.textPrimary,
    };
    final background = switch (kind) {
      NeoRFNoticeKind.info => NeoRFColors.accentSoft,
      NeoRFNoticeKind.success => NeoRFColors.successSoft,
      NeoRFNoticeKind.warning => NeoRFColors.surfaceAlt,
      NeoRFNoticeKind.error => NeoRFColors.runningSoft,
    };
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
      decoration: BoxDecoration(
        color: background,
        borderRadius: BorderRadius.circular(16),
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Padding(
            padding: const EdgeInsets.only(top: 1),
            child: NeoRFIcon(
              icon: switch (kind) {
                NeoRFNoticeKind.info => NeoRFLucideIcons.info,
                NeoRFNoticeKind.success => NeoRFLucideIcons.circleCheckBig,
                NeoRFNoticeKind.warning => NeoRFLucideIcons.triangleAlert,
                NeoRFNoticeKind.error => NeoRFLucideIcons.circleAlert,
              },
              size: 18,
              color: color,
            ),
          ),
          const SizedBox(width: 10),
          Expanded(
            child: SelectableText(
              message,
              style: TextStyle(color: color, fontSize: 13, height: 1.45),
            ),
          ),
          if (action != null) ...[const SizedBox(width: 12), action!],
        ],
      ),
    );
  }
}

enum NeoRFNoticeKind { info, success, warning, error }

class NeoRFEmptyState extends StatelessWidget {
  const NeoRFEmptyState({
    super.key,
    required this.icon,
    required this.title,
    required this.message,
    this.action,
  });

  final String icon;
  final String title;
  final String message;
  final Widget? action;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 32, horizontal: 16),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 360),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              NeoRFIcon(icon: icon, size: 40, color: NeoRFColors.accent),
              const SizedBox(height: 14),
              Text(
                title,
                textAlign: TextAlign.center,
                style: Theme.of(context).textTheme.titleMedium,
              ),
              const SizedBox(height: 6),
              Text(
                message,
                textAlign: TextAlign.center,
                style: Theme.of(context).textTheme.bodySmall
                    ?.copyWith(height: 1.55),
              ),
              if (action != null) ...[const SizedBox(height: 18), action!],
            ],
          ),
        ),
      ),
    );
  }
}

class NeoRFLoadingLine extends StatelessWidget {
  const NeoRFLoadingLine({super.key, required this.label});

  final String label;

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        const SizedBox(
          width: 17,
          height: 17,
          child: CircularProgressIndicator(strokeWidth: 2.2),
        ),
        const SizedBox(width: 10),
        Text(label, style: Theme.of(context).textTheme.bodySmall),
      ],
    );
  }
}

class NeoRFDropdown<T> extends StatelessWidget {
  const NeoRFDropdown({
    super.key,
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
        contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 5),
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
          borderRadius: BorderRadius.circular(16),
          dropdownColor: NeoRFColors.surface,
          icon: const NeoRFIcon(icon: NeoRFLucideIcons.chevronDown),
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

void neorfShowMessage(
  BuildContext context,
  String message, {
  bool error = false,
}) {
  final messenger = ScaffoldMessenger.maybeOf(context);
  if (messenger == null) {
    return;
  }
  messenger
    ..hideCurrentSnackBar()
    ..showSnackBar(
      SnackBar(
        content: SelectableText(message),
        backgroundColor: NeoRFColors.textPrimary,
        behavior: SnackBarBehavior.floating,
        width: 560,
        duration: Duration(seconds: error ? 7 : 3),
      ),
    );
}

Future<bool> neorfConfirm(
  BuildContext context, {
  required String title,
  required String message,
  String confirmLabel = '确认',
  bool destructive = false,
}) async {
  final result = await showDialog<bool>(
    context: context,
    builder: (dialogContext) {
      return AlertDialog(
        title: Text(title),
        content: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 460),
          child: SelectableText(message),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(dialogContext, false),
            child: const Text('取消'),
          ),
          FilledButton(
            style: destructive
                ? FilledButton.styleFrom(backgroundColor: NeoRFColors.running)
                : null,
            onPressed: () => Navigator.pop(dialogContext, true),
            child: Text(confirmLabel),
          ),
        ],
      );
    },
  );
  return result ?? false;
}

String neorfErrorMessage(Object error) {
  final text = error.toString();
  if (text.startsWith('Exception: ')) {
    return text.substring('Exception: '.length);
  }
  return text;
}
