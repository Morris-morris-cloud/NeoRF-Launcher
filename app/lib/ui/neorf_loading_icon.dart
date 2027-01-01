import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

class NeoRFLoadingIcon extends StatefulWidget {
  const NeoRFLoadingIcon({super.key, this.size = 24});

  final double size;

  @override
  State<NeoRFLoadingIcon> createState() => _NeoRFLoadingIconState();
}

class _NeoRFLoadingIconState extends State<NeoRFLoadingIcon>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller;
  late final Animation<double> _rotation;
  bool _active = false;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 1500),
    );
    _rotation = _controller.drive(CurveTween(curve: const _NeoRFSpinCurve()));
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final active =
        (ModalRoute.isCurrentOf(context) ?? true) &&
        TickerMode.valuesOf(context).enabled &&
        !(MediaQuery.maybeDisableAnimationsOf(context) ?? false);
    if (active == _active) {
      return;
    }
    _active = active;
    if (active) {
      _controller.repeat();
    } else {
      _controller.stop();
      _controller.value = 0;
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return RepaintBoundary(
      child: SizedBox.square(
        dimension: widget.size,
        child: RotationTransition(
          turns: _rotation,
          child: const CustomPaint(painter: _NeoRFOutlinePainter()),
        ),
      ),
    );
  }
}

class _NeoRFSpinCurve extends Curve {
  const _NeoRFSpinCurve();

  static const double _windup = -0.03;
  static const double _overshoot = 2.04;
  static const double _settled = 2.0;

  @override
  double transformInternal(double t) {
    final ms = t * 1500;
    if (ms < 60) {
      return 0;
    }
    if (ms < 140) {
      return _windup * Curves.easeInOutCubic.transform((ms - 60) / 80);
    }
    if (ms < 700) {
      return _windup +
          (_overshoot - _windup) *
              Curves.easeInOutCubic.transform((ms - 140) / 560);
    }
    if (ms < 1000) {
      return _overshoot +
          (_settled - _overshoot) *
              Curves.easeInOutCubic.transform((ms - 700) / 300);
    }
    return _settled;
  }
}

class _NeoRFOutlinePainter extends CustomPainter {
  const _NeoRFOutlinePainter();

  static const double _minimumStroke = 1.5;
  static const double _strokeWidth = 50;
  static final Path _mark = _buildMarkPath();
  static final Rect _pathBounds = _mark.getBounds();

  @override
  void paint(Canvas canvas, Size size) {
    final side = size.shortestSide;
    if (side <= 0) {
      return;
    }
    final idealStroke =
        side * _strokeWidth / (_pathBounds.width + _strokeWidth);
    final stroke = math.max(idealStroke, _minimumStroke);
    final scale = (side - stroke) / _pathBounds.width;
    final strokeWidth = stroke / scale;
    final visibleHeight = _pathBounds.height * scale + stroke;
    final offsetX = stroke / 2 - _pathBounds.left * scale;
    final offsetY =
        (side - visibleHeight) / 2 + stroke / 2 - _pathBounds.top * scale;
    canvas.save();
    canvas.translate(offsetX, offsetY);
    canvas.scale(scale);
    canvas.drawPath(
      _mark,
      Paint()
        ..color = Colors.black
        ..style = PaintingStyle.stroke
        ..strokeWidth = strokeWidth
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round
        ..isAntiAlias = true,
    );
    canvas.restore();
  }

  @override
  bool shouldRepaint(covariant _NeoRFOutlinePainter oldDelegate) {
    return false;
  }
}

Path _buildMarkPath() {
  return Path()
    ..moveTo(748.961, 941.736)
    ..lineTo(657.855, 941.736)
    ..cubicTo(634.792, 941.736, 612.913, 931.522, 598.103, 913.843)
    ..cubicTo(583.293, 896.163, 577.073, 872.832, 581.116, 850.126)
    ..lineTo(612.189, 602.633)
    ..cubicTo(618.805, 565.472, 651.117, 538.404, 688.863, 538.404)
    ..lineTo(794.411, 538.404)
    ..cubicTo(820.17, 538.404, 844.126, 551.625, 857.859, 573.418)
    ..lineTo(1161.024, 1044.864)
    ..cubicTo(1168.441, 1056.635, 1182.461, 1062.468, 1196.038, 1059.431)
    ..cubicTo(1209.616, 1056.394, 1219.814, 1045.143, 1221.509, 1031.334)
    ..lineTo(1290.234, 581.388)
    ..cubicTo(1293.246, 556.845, 1314.09, 538.404, 1338.817, 538.404)
    ..lineTo(1532.746, 538.404)
    ..cubicTo(1545.265, 538.404, 1557.179, 543.792, 1565.446, 553.193)
    ..cubicTo(1573.714, 562.594, 1577.536, 575.098, 1575.936, 587.515)
    ..lineTo(1448.087, 1451.654)
    ..cubicTo(1443.82, 1484.786, 1415.611, 1509.596, 1382.205, 1509.596)
    ..lineTo(1232.297, 1509.596)
    ..cubicTo(1207.613, 1509.596, 1184.598, 1497.133, 1171.108, 1476.462)
    ..lineTo(872.722, 1008.752)
    ..cubicTo(845.436, 966.943, 798.886, 941.736, 748.961, 941.736)
    ..close()
    ..moveTo(601.83, 1046.255)
    ..lineTo(752.709, 1046.255)
    ..cubicTo(771.382, 1046.255, 789.119, 1054.427, 801.254, 1068.619)
    ..cubicTo(813.389, 1082.811, 818.705, 1101.603, 815.804, 1120.049)
    ..lineTo(767.062, 1463.661)
    ..cubicTo(762.903, 1490.11, 740.112, 1509.597, 713.338, 1509.596)
    ..lineTo(510.372, 1509.596)
    ..cubicTo(498.867, 1509.596, 487.952, 1504.503, 480.56, 1495.687)
    ..cubicTo(473.168, 1486.87, 470.057, 1475.234, 472.064, 1463.905)
    ..lineTo(519.284, 1115.465)
    ..cubicTo(526.375, 1075.43, 561.172, 1046.255, 601.83, 1046.255)
    ..close();
}
