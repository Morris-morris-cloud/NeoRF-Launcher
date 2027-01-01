import 'package:flutter_svg/flutter_svg.dart';
import 'package:material_ui/material_ui.dart';

abstract final class NeoRFLucideIcons {
  static const String arrowLeft = 'assets/icons/lucide/arrow-left.svg';
  static const String arrowUp = 'assets/icons/lucide/arrow-up.svg';
  static const String badgeCheck = 'assets/icons/lucide/badge-check.svg';
  static const String box = 'assets/icons/lucide/box.svg';
  static const String check = 'assets/icons/lucide/check.svg';
  static const String chevronDown = 'assets/icons/lucide/chevron-down.svg';
  static const String chevronLeft = 'assets/icons/lucide/chevron-left.svg';
  static const String chevronRight = 'assets/icons/lucide/chevron-right.svg';
  static const String chevronUp = 'assets/icons/lucide/chevron-up.svg';
  static const String circle = 'assets/icons/lucide/circle.svg';
  static const String circleAlert = 'assets/icons/lucide/circle-alert.svg';
  static const String circleCheck = 'assets/icons/lucide/circle-check.svg';
  static const String circleCheckBig =
      'assets/icons/lucide/circle-check-big.svg';
  static const String circleDot = 'assets/icons/lucide/circle-dot.svg';
  static const String codeXml = 'assets/icons/lucide/code-xml.svg';
  static const String compass = 'assets/icons/lucide/compass.svg';
  static const String copy = 'assets/icons/lucide/copy.svg';
  static const String download = 'assets/icons/lucide/download.svg';
  static const String externalLink = 'assets/icons/lucide/external-link.svg';
  static const String folderOpen = 'assets/icons/lucide/folder-open.svg';
  static const String image = 'assets/icons/lucide/image.svg';
  static const String info = 'assets/icons/lucide/info.svg';
  static const String keyRound = 'assets/icons/lucide/key-round.svg';
  static const String layers = 'assets/icons/lucide/layers.svg';
  static const String minus = 'assets/icons/lucide/minus.svg';
  static const String package = 'assets/icons/lucide/package.svg';
  static const String play = 'assets/icons/lucide/play.svg';
  static const String plus = 'assets/icons/lucide/plus.svg';
  static const String puzzle = 'assets/icons/lucide/puzzle.svg';
  static const String radioTower = 'assets/icons/lucide/radio-tower.svg';
  static const String refreshCw = 'assets/icons/lucide/refresh-cw.svg';
  static const String rotateCcw = 'assets/icons/lucide/rotate-ccw.svg';
  static const String save = 'assets/icons/lucide/save.svg';
  static const String scrollText = 'assets/icons/lucide/scroll-text.svg';
  static const String search = 'assets/icons/lucide/search.svg';
  static const String searchX = 'assets/icons/lucide/search-x.svg';
  static const String server = 'assets/icons/lucide/server.svg';
  static const String slidersHorizontal =
      'assets/icons/lucide/sliders-horizontal.svg';
  static const String square = 'assets/icons/lucide/square.svg';
  static const String stethoscope = 'assets/icons/lucide/stethoscope.svg';
  static const String sun = 'assets/icons/lucide/sun.svg';
  static const String terminal = 'assets/icons/lucide/terminal.svg';
  static const String triangleAlert = 'assets/icons/lucide/triangle-alert.svg';
  static const String userRound = 'assets/icons/lucide/user-round.svg';
  static const String userRoundCog = 'assets/icons/lucide/user-round-cog.svg';
  static const String userRoundPlus = 'assets/icons/lucide/user-round-plus.svg';
  static const String x = 'assets/icons/lucide/x.svg';
}

class NeoRFIcon extends StatelessWidget {
  const NeoRFIcon({
    super.key,
    required this.icon,
    this.size,
    this.color,
    this.semanticLabel,
  });

  final String icon;
  final double? size;
  final Color? color;
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final iconTheme = IconTheme.of(context);
    final iconSize = size ?? iconTheme.size ?? 24;
    final iconColor = color ?? iconTheme.color ?? const Color(0xFF6C756E);
    return Center(
      widthFactor: 1,
      heightFactor: 1,
      child: SvgPicture.asset(
        icon,
        width: iconSize,
        height: iconSize,
        colorFilter: ColorFilter.mode(iconColor, BlendMode.srcIn),
        semanticsLabel: semanticLabel,
        excludeFromSemantics: semanticLabel == null,
      ),
    );
  }
}
