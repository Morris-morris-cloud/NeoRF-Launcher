import 'dart:async';

import 'package:material_ui/material_ui.dart';

class NeoRFSmoothScrollController extends ScrollController {
  NeoRFSmoothScrollController({
    super.initialScrollOffset,
    super.keepScrollOffset,
    super.debugLabel,
  });

  @override
  ScrollPosition createScrollPosition(
    ScrollPhysics physics,
    ScrollContext context,
    ScrollPosition? oldPosition,
  ) {
    return _NeoRFSmoothScrollPosition(
      physics: physics,
      context: context,
      oldPosition: oldPosition,
    );
  }

  void scrollToTopAnimated() {
    if (!hasClients) {
      return;
    }
    final position = this.position;
    if (position is _NeoRFSmoothScrollPosition) {
      position.stopWheelAnimation();
    }
    if (position.pixels <= position.minScrollExtent) {
      return;
    }
    unawaited(
      position.animateTo(
        position.minScrollExtent,
        duration: const Duration(milliseconds: 300),
        curve: Curves.easeOutQuint,
      ),
    );
  }
}

class _NeoRFSmoothScrollPosition extends ScrollPositionWithSingleContext {
  _NeoRFSmoothScrollPosition({
    required super.physics,
    required super.context,
    super.oldPosition,
  });

  double _wheelTarget = 0;
  int _wheelGeneration = 0;
  bool _wheelAnimating = false;

  void stopWheelAnimation() {
    _wheelGeneration++;
    _wheelAnimating = false;
    _wheelTarget = pixels;
  }

  @override
  void pointerScroll(double delta) {
    if (delta == 0) {
      stopWheelAnimation();
      return;
    }
    final base = _wheelAnimating ? _wheelTarget : pixels;
    final target = (base + delta)
        .clamp(minScrollExtent, maxScrollExtent)
        .toDouble();
    if (target == pixels && !_wheelAnimating) {
      return;
    }
    _wheelTarget = target;
    _wheelAnimating = true;
    final generation = ++_wheelGeneration;
    unawaited(
      animateTo(
        target,
        duration: const Duration(milliseconds: 300),
        curve: Curves.easeOutQuint,
      ).whenComplete(() {
        if (generation == _wheelGeneration) {
          _wheelAnimating = false;
          _wheelTarget = pixels;
        }
      }),
    );
  }

  @override
  void jumpTo(double value) {
    stopWheelAnimation();
    super.jumpTo(value);
  }
}
