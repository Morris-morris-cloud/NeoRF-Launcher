import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:neorf_launcher/app_controller.dart';
import 'package:neorf_launcher/app_models.dart';
import 'package:neorf_launcher/src/rust/api/accounts.dart' as accounts;
import 'package:neorf_launcher/src/rust/api/types.dart';
import 'package:neorf_launcher/src/rust/frb_generated.dart';
import 'package:neorf_launcher/ui/app_shell.dart';
import 'package:neorf_launcher/ui/neorf_loading_card.dart';
import 'package:neorf_launcher/ui/neorf_widgets.dart';

File? findMaterialIconsFont() {
  final candidates = <Directory>[];
  final flutterRoot = Platform.environment['FLUTTER_ROOT'];
  if (flutterRoot != null && flutterRoot.isNotEmpty) {
    candidates.add(Directory(flutterRoot));
  }
  var current = File(Platform.resolvedExecutable).parent;
  for (var depth = 0; depth < 12; depth++) {
    candidates.add(current);
    final parent = current.parent;
    if (parent.path == current.path) {
      break;
    }
    current = parent;
  }
  for (final root in candidates) {
    final font = File(
      [
        root.path,
        'bin',
        'cache',
        'artifacts',
        'material_fonts',
        'materialicons-regular.otf',
      ].join(Platform.pathSeparator),
    );
    if (font.existsSync()) {
      return font;
    }
  }
  return null;
}

Future<void> loadPreviewFonts(File iconFont, List<File> fonts) async {
  final loader = FontLoader('NeoRFPreview');
  for (final font in fonts) {
    loader.addFont(Future.value(ByteData.sublistView(font.readAsBytesSync())));
  }
  await loader.load();
  final icons = FontLoader('MaterialIcons')
    ..addFont(Future.value(ByteData.sublistView(iconFont.readAsBytesSync())));
  await icons.load();
}

List<File> previewFontFiles() {
  final bundled = <File>[
    for (final weight in ['Regular', 'Medium', 'Semibold', 'Bold'])
      File('assets/fonts/MiSans-$weight.ttf'),
  ];
  if (bundled.every((font) => font.existsSync())) {
    return bundled;
  }
  final fallback = <File>[
    File(r'C:\Windows\Fonts\msyh.ttc'),
    File(r'C:\Windows\Fonts\msyhbd.ttc'),
  ];
  return fallback.every((font) => font.existsSync()) ? fallback : <File>[];
}

Future<void> renderHomePreview(
  WidgetTester tester, {
  required Size size,
  required String golden,
  bool loading = false,
}) async {
  await tester.binding.setSurfaceSize(size);
  addTearDown(() => tester.binding.setSurfaceSize(null));
  final directory = Directory.systemTemp.createTempSync('neorf-preview-');
  final controller = AppController(
    supportDirectory: directory,
    enablePolling: false,
  );
  await tester.runAsync(() async {
    await controller.initialize();
    final account = await accounts.neorfOfflineAccount(username: 'NeoRF_Test');
    await controller.addOrReplaceAccount(account);
    await controller.upsertInstance(
      const NeoRFInstanceInfo(
        id: 'fabric-test',
        name: '1.21.1 Fabric',
        version: '1.21.1',
        loaderKind: 'fabric',
        loaderBuild: '0.16.9',
      ),
    );
  });
  if (loading) {
    controller.processStatus = const NeoRFProcessStatusView(
      running: false,
      stopping: false,
      starting: true,
    );
  }
  await tester.pumpWidget(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: neorfThemeData(fontFamily: 'NeoRFPreview'),
      home: AppShell(
        controller: controller,
        onMinimize: () {},
        onClose: () {},
        onDrag: () {},
      ),
    ),
  );
  await tester.pump();
  await tester.runAsync(
    () => Future<void>.delayed(const Duration(milliseconds: 300)),
  );
  await tester.pump();
  if (loading) {
    await tester.pump(const Duration(milliseconds: 650));
  }
  await expectLater(find.byType(AppShell), matchesGoldenFile(golden));
  await tester.pumpWidget(const SizedBox.shrink());
  controller.dispose();
  if (directory.existsSync()) {
    directory.deleteSync(recursive: true);
  }
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  final iconFont = findMaterialIconsFont();
  final previewFonts = previewFontFiles();
  final hasPreviewEnvironment =
      Platform.isWindows && iconFont != null && previewFonts.isNotEmpty;
  setUpAll(() async {
    await NeoRFRust.init();
    if (hasPreviewEnvironment) {
      await loadPreviewFonts(iconFont, previewFonts);
    }
  });

  testWidgets('render home preview', (tester) async {
    await renderHomePreview(
      tester,
      size: const Size(960, 720),
      golden: 'preview/home.png',
    );
  }, skip: !hasPreviewEnvironment);

  testWidgets('render compact home preview', (tester) async {
    await renderHomePreview(
      tester,
      size: const Size(760, 560),
      golden: 'preview/home_compact.png',
    );
  }, skip: !hasPreviewEnvironment);

  testWidgets('render home loading preview', (tester) async {
    await renderHomePreview(
      tester,
      size: const Size(960, 720),
      golden: 'preview/home_loading.png',
      loading: true,
    );
  }, skip: !hasPreviewEnvironment);

  testWidgets('render download loading preview', (tester) async {
    await tester.binding.setSurfaceSize(const Size(960, 720));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final directory = Directory.systemTemp.createTempSync('neorf-dl-preview-');
    final controller = AppController(
      supportDirectory: directory,
      enablePolling: false,
    );
    await tester.runAsync(controller.initialize);
    await tester.pumpWidget(
      MaterialApp(
        debugShowCheckedModeBanner: false,
        theme: neorfThemeData(fontFamily: 'NeoRFPreview'),
        home: AppShell(
          controller: controller,
          onMinimize: () {},
          onClose: () {},
          onDrag: () {},
        ),
      ),
    );
    await tester.pump();
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 300)),
    );
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey('title-tab-下载')));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 650));
    expect(find.byType(NeoRFLoadingCard), findsOneWidget);
    await expectLater(
      find.byType(AppShell),
      matchesGoldenFile('preview/download_loading.png'),
    );
    await tester.pumpWidget(const SizedBox.shrink());
    controller.dispose();
    if (directory.existsSync()) {
      directory.deleteSync(recursive: true);
    }
  }, skip: !hasPreviewEnvironment);
}
