import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:neorf_launcher/app_controller.dart';
import 'package:neorf_launcher/src/rust/frb_generated.dart';
import 'package:neorf_launcher/ui/accounts_panel.dart';
import 'package:neorf_launcher/ui/neorf_widgets.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    await NeoRFRust.init();
  });

  testWidgets('creates an offline account from the account dialog', (
    tester,
  ) async {
    await tester.binding.setSurfaceSize(const Size(1000, 760));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final directory = Directory.systemTemp.createTempSync('neorf-account-ui-');
    final controller = AppController(
      supportDirectory: directory,
      enablePolling: false,
    );
    await tester.runAsync(controller.initialize);
    await tester.pumpWidget(
      ListenableBuilder(
        listenable: controller,
        builder: (context, _) => MaterialApp(
          theme: neorfThemeData(),
          home: Scaffold(body: AccountsPanel(controller: controller)),
        ),
      ),
    );
    await tester.pump();
    expect(find.text('还没有账号'), findsOneWidget);
    await tester.tap(find.text('添加账号').first);
    await tester.pumpAndSettle();
    expect(find.text('添加账号'), findsWidgets);
    await tester.enterText(find.byType(TextField).first, 'NeoRF_UI');
    await tester.tap(find.text('创建离线账号'));
    for (var attempt = 0; attempt < 12; attempt++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 250)),
      );
      await tester.pump();
      if (File('${directory.path}${Platform.pathSeparator}accounts.dat')
              .existsSync() &&
          find.text('创建离线账号').evaluate().isEmpty &&
          find.text('正在创建').evaluate().isEmpty) {
        break;
      }
    }
    expect(controller.accounts.single.name, 'NeoRF_UI');
    expect(controller.accounts.single.provider, 'offline');
    expect(controller.accountStorageError, isNull);
    expect(
      File('${directory.path}${Platform.pathSeparator}accounts.dat')
          .existsSync(),
      isTrue,
    );
    await tester.pumpAndSettle();
    expect(find.text('NeoRF_UI'), findsWidgets);
    expect(find.text('离线账号'), findsWidgets);
    for (var attempt = 0; attempt < 20; attempt++) {
      final savedSettings = File(
        '${directory.path}${Platform.pathSeparator}settings.json',
      );
      var saved = false;
      if (savedSettings.existsSync()) {
        try {
          saved = savedSettings.readAsStringSync().contains(
            controller.accounts.single.accountId,
          );
        } on FileSystemException {
          saved = false;
        }
      }
      if (saved) {
        break;
      }
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 100)),
      );
      await tester.pump();
    }
    await tester.pumpWidget(const SizedBox.shrink());
    controller.dispose();
    if (directory.existsSync()) {
      directory.deleteSync(recursive: true);
    }
  });
}
