import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:neorf_launcher/ui/neorf_loading_card.dart';
import 'package:neorf_launcher/ui/neorf_loading_icon.dart';
import 'package:neorf_launcher/ui/neorf_widgets.dart';

void main() {
  testWidgets('loading card wraps the animated icon in a normal white card', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        theme: neorfThemeData(),
        home: const Scaffold(
          backgroundColor: NeoRFColors.background,
          body: Center(child: NeoRFLoadingCard()),
        ),
      ),
    );
    await tester.pump();
    expect(find.byType(NeoRFLoadingIcon), findsOneWidget);
    final cardRect = tester.getRect(find.byType(NeoRFLoadingCard));
    final iconRect = tester.getRect(find.byType(NeoRFLoadingIcon));
    expect(cardRect.size, const Size(152, 152));
    expect(iconRect.size, const Size(104, 104));
    expect(cardRect.contains(iconRect.center), isTrue);
    expect(
      find.descendant(
        of: find.byType(NeoRFLoadingCard),
        matching: find.byType(Text),
      ),
      findsNothing,
    );
    final surface = tester.widget<Material>(
      find
          .descendant(
            of: find.byType(NeoRFLoadingCard),
            matching: find.byType(Material),
          )
          .first,
    );
    expect(surface.color, NeoRFColors.surface);
    expect(surface.elevation, 0);
    expect(surface.surfaceTintColor, Colors.transparent);
    expect(surface.shape, isA<RoundedRectangleBorder>());
    await tester.pump(const Duration(milliseconds: 400));
    expect(tester.takeException(), isNull);
  });
}
