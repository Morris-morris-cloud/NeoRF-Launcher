import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:neorf_launcher/ui/neorf_loading_icon.dart';

Future<Uint8List> captureIcon(WidgetTester tester) async {
  final boundary = tester.renderObject<RenderRepaintBoundary>(
    find
        .descendant(
          of: find.byType(NeoRFLoadingIcon),
          matching: find.byType(RepaintBoundary),
        )
        .first,
  );
  final image = await boundary.toImage();
  final data = await image.toByteData(format: ui.ImageByteFormat.rawRgba);
  image.dispose();
  return data!.buffer.asUint8List();
}

void main() {
  testWidgets('renders at the requested size and animates over time', (
    tester,
  ) async {
    await tester.pumpWidget(
      const MaterialApp(home: Center(child: NeoRFLoadingIcon(size: 64))),
    );
    await tester.pump();
    expect(tester.getSize(find.byType(NeoRFLoadingIcon)), const Size(64, 64));
    final first = await tester.runAsync(() => captureIcon(tester));
    await tester.pump(const Duration(milliseconds: 650));
    final second = await tester.runAsync(() => captureIcon(tester));
    expect(first, isNotNull);
    expect(second, isNotNull);
    expect(listEquals(first!, second!), isFalse);
    expect(tester.takeException(), isNull);
  });

  testWidgets('pauses when its ticker mode is disabled', (tester) async {
    Widget build(bool enabled) {
      return MaterialApp(
        home: Center(
          child: TickerMode(
            enabled: enabled,
            child: const NeoRFLoadingIcon(size: 32),
          ),
        ),
      );
    }

    await tester.pumpWidget(build(true));
    await tester.pump();
    expect(tester.binding.hasScheduledFrame, isTrue);
    await tester.pumpWidget(build(false));
    await tester.pump();
    expect(tester.binding.hasScheduledFrame, isFalse);
    expect(tester.takeException(), isNull);
  });
}
