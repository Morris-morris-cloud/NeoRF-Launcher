import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:neorf_launcher/ui/smooth_scroll_controller.dart';

void main() {
  testWidgets('mouse wheel glides and accumulates smoothly', (tester) async {
    final controller = NeoRFSmoothScrollController();
    addTearDown(controller.dispose);
    await tester.pumpWidget(
      MaterialApp(
        home: Align(
          alignment: Alignment.topLeft,
          child: SizedBox(
            width: 400,
            height: 300,
            child: ListView.builder(
              controller: controller,
              itemExtent: 40,
              itemCount: 100,
              itemBuilder: (_, index) => Text('item $index'),
            ),
          ),
        ),
      ),
    );
    final center = tester.getCenter(find.byType(ListView));
    TestPointer(1, ui.PointerDeviceKind.mouse).hover(center);
    await tester.sendEventToBinding(
      PointerScrollEvent(position: center, scrollDelta: const Offset(0, 120)),
    );
    await tester.pump();
    expect(controller.offset, 0);
    await tester.pump(const Duration(milliseconds: 60));
    final first = controller.offset;
    expect(first, greaterThan(0));
    expect(first, lessThan(120));
    await tester.sendEventToBinding(
      PointerScrollEvent(position: center, scrollDelta: const Offset(0, 120)),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 60));
    expect(controller.offset, greaterThan(first));
    expect(controller.offset, lessThan(240));
    await tester.pumpAndSettle();
    expect(controller.offset, 240);
    controller.scrollToTopAnimated();
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 60));
    expect(controller.offset, greaterThan(0));
    expect(controller.offset, lessThan(240));
    await tester.pumpAndSettle();
    expect(controller.offset, 0);
  });
}
