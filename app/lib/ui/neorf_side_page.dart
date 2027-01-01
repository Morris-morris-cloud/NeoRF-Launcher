import 'package:material_ui/material_ui.dart';

import 'neorf_icons.dart';
import 'neorf_widgets.dart';

class NeoRFSidePage extends StatelessWidget {
  const NeoRFSidePage({super.key, required this.sidebar, required this.child});

  static const double sidebarWidth = 196;
  static const double contentGap = 14;

  final Widget sidebar;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(
        NeoRFInsets.screen,
        0,
        NeoRFInsets.screen,
        16,
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SizedBox(width: sidebarWidth, child: sidebar),
          const SizedBox(width: contentGap),
          Expanded(child: child),
        ],
      ),
    );
  }
}

class NeoRFSidebarGroup {
  const NeoRFSidebarGroup({this.label, required this.items});

  final String? label;
  final List<NeoRFSidebarItem> items;
}

class NeoRFSidebarItem {
  const NeoRFSidebarItem({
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
}

class NeoRFSidebarCard extends StatelessWidget {
  const NeoRFSidebarCard({super.key, required this.groups});

  final List<NeoRFSidebarGroup> groups;

  @override
  Widget build(BuildContext context) {
    return NeoRFCard(
      padding: const EdgeInsets.fromLTRB(12, 10, 12, 14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final group in groups) ...[
            if (group.label != null) NeoRFSidebarLabel(group.label!),
            for (final item in group.items)
              Padding(
                padding: const EdgeInsets.only(bottom: 4),
                child: NeoRFSidebarTile(
                  label: item.label,
                  icon: item.icon,
                  selected: item.selected,
                  onTap: item.onTap,
                  trailing: item.trailing,
                ),
              ),
          ],
        ],
      ),
    );
  }
}

class NeoRFSidebarAction extends StatelessWidget {
  const NeoRFSidebarAction({
    super.key,
    required this.tooltip,
    required this.onPressed,
  });

  final String tooltip;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    return IconButton(
      tooltip: tooltip,
      onPressed: onPressed,
      icon: const NeoRFIcon(icon: NeoRFLucideIcons.refreshCw, size: 18),
      color: NeoRFColors.accent,
      padding: EdgeInsets.zero,
      visualDensity: VisualDensity.compact,
      constraints: const BoxConstraints.tightFor(width: 24, height: 24),
      style: IconButton.styleFrom(
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      ),
    );
  }
}
