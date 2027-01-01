import 'dart:io';
import 'dart:ui' show PointerDeviceKind;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:neorf_launcher/app_controller.dart';
import 'package:neorf_launcher/src/rust/frb_generated.dart';
import 'package:neorf_launcher/ui/download_page.dart';
import 'package:neorf_launcher/ui/neorf_icons.dart';
import 'package:neorf_launcher/ui/neorf_widgets.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    await NeoRFRust.init();
  });

  testWidgets('download page loads version metadata and live content search', (
    tester,
  ) async {
    await tester.binding.setSurfaceSize(const Size(760, 700));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final directory = Directory.systemTemp.createTempSync(
      'neorf-download-test-',
    );
    final controller = AppController(
      supportDirectory: directory,
      enablePolling: false,
    );
    await tester.runAsync(controller.initialize);
    await tester.pumpWidget(
      MaterialApp(
        theme: neorfThemeData(),
        home: Scaffold(body: DownloadPage(controller: controller)),
      ),
    );
    await tester.pump();
    for (var attempt = 0; attempt < 24; attempt++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 500)),
      );
      await tester.pump();
      if (find.text('正式版').evaluate().isNotEmpty) {
        break;
      }
    }
    expect(find.text('安装游戏实例'), findsNothing);
    expect(find.text('最新版本'), findsOneWidget);
    expect(find.textContaining('最新正式版'), findsOneWidget);
    expect(find.textContaining('最新快照'), findsNothing);
    expect(find.text('正式版'), findsOneWidget);
    expect(find.text('预览版'), findsOneWidget);
    expect(find.text('远古版'), findsOneWidget);
    expect(find.text('愚人节版'), findsOneWidget);
    expect(find.text('官方资源'), findsOneWidget);
    expect(find.text('社区资源'), findsOneWidget);
    expect(find.text('游戏下载'), findsOneWidget);
    expect(find.byTooltip('刷新版本清单'), findsNothing);
    await tester.pumpAndSettle();
    final gameTile = find.byWidgetPredicate(
      (widget) => widget is NeoRFSidebarTile && widget.label == '游戏下载',
    );
    expect(gameTile, findsOneWidget);
    final tileWidget = tester.widget<NeoRFSidebarTile>(gameTile);
    expect(tileWidget.selected, isTrue);
    expect(tester.getSize(gameTile).height, 44);
    final sidebarCard = find.ancestor(
      of: gameTile,
      matching: find.byType(NeoRFCard),
    );
    final sidebarRect = tester.getRect(sidebarCard);
    final tileIconRect = tester.getRect(
      find.descendant(of: gameTile, matching: find.byType(NeoRFIcon)).first,
    );
    final tileLabelRect = tester.getRect(
      find.descendant(of: gameTile, matching: find.text('游戏下载')),
    );
    expect(tileIconRect.left - sidebarRect.left, closeTo(24, 0.01));
    expect(sidebarRect.right - tileLabelRect.right, closeTo(24, 0.01));
    final tileDecoration =
        tester
                .widget<AnimatedContainer>(
                  find
                      .descendant(
                        of: gameTile,
                        matching: find.byType(AnimatedContainer),
                      )
                      .first,
                )
                .decoration
            as BoxDecoration;
    expect(tileDecoration.color, Colors.transparent);
    expect(tileDecoration.border, isNull);
    expect(
      tester
          .widget<Text>(
            find.descendant(of: gameTile, matching: find.byType(Text)),
          )
          .style
          ?.color,
      NeoRFColors.accent,
    );
    final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
    await mouse.addPointer(location: Offset.zero);
    addTearDown(mouse.removePointer);
    await tester.pump();
    await mouse.moveTo(tester.getCenter(gameTile));
    await tester.pumpAndSettle();
    expect(find.byTooltip('刷新版本清单'), findsOneWidget);
    final hoveredDecoration =
        tester
                .widget<AnimatedContainer>(
                  find
                      .descendant(
                        of: gameTile,
                        matching: find.byType(AnimatedContainer),
                      )
                      .first,
                )
                .decoration
            as BoxDecoration;
    expect(hoveredDecoration.color, NeoRFColors.accent.withValues(alpha: 0.14));
    expect(hoveredDecoration.border, isNull);
    expect(
      tester
          .widget<Text>(
            find.descendant(of: gameTile, matching: find.byType(Text)),
          )
          .style
          ?.color,
      NeoRFColors.accentDark,
    );
    await mouse.moveTo(const Offset(1, 1));
    await tester.pumpAndSettle();
    expect(find.byTooltip('刷新版本清单'), findsNothing);
    expect(
      tester
          .widget<AnimatedContainer>(
            find
                .descendant(
                  of: gameTile,
                  matching: find.byType(AnimatedContainer),
                )
                .first,
          )
          .decoration,
      isA<BoxDecoration>().having(
        (decoration) => decoration.color,
        'color',
        Colors.transparent,
      ),
    );
    Finder versionOption() => find.byWidgetPredicate(
      (widget) =>
          widget.key is ValueKey<String> &&
          (widget.key! as ValueKey<String>).value.startsWith(
            'installer-version-',
          ),
    );
    expect(versionOption(), findsOneWidget);
    expect(
      find.byWidgetPredicate(
        (widget) =>
            widget is SliverPadding &&
            widget.padding == const EdgeInsets.fromLTRB(16, 0, 16, 16),
      ),
      findsOneWidget,
    );
    await tester.tap(find.text('愚人节版'));
    await tester.pumpAndSettle();
    expect(find.textContaining('为什么需要物品栏'), findsOneWidget);
    await tester.tap(find.text('愚人节版'));
    await tester.pumpAndSettle();
    expect(versionOption(), findsOneWidget);
    await tester.tap(find.text('预览版'));
    await tester.pumpAndSettle();
    expect(versionOption().evaluate().length, greaterThan(1));
    expect(versionOption().evaluate().length, lessThan(100));
    expect(find.byKey(const ValueKey('back-to-top')), findsNothing);
    final scrollable = tester.state<ScrollableState>(
      find.descendant(
        of: find.byType(CustomScrollView),
        matching: find.byType(Scrollable),
      ),
    );
    scrollable.position.jumpTo(1500);
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('back-to-top')), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('back-to-top')));
    await tester.pumpAndSettle();
    expect(scrollable.position.pixels, 0);
    expect(find.byKey(const ValueKey('back-to-top')), findsNothing);
    await tester.tap(find.text('预览版'));
    await tester.pumpAndSettle();
    expect(versionOption(), findsOneWidget);
    expect(find.byTooltip('另存为'), findsNothing);
    await mouse.moveTo(tester.getCenter(versionOption().first));
    await tester.pumpAndSettle();
    expect(find.byTooltip('另存为'), findsOneWidget);
    expect(find.byTooltip('详情'), findsOneWidget);
    expect(find.byTooltip('下载服务端'), findsOneWidget);
    await mouse.moveTo(const Offset(1, 1));
    await tester.pumpAndSettle();
    expect(find.byTooltip('另存为'), findsNothing);
    await tester.tap(find.text('正式版'));
    await tester.pumpAndSettle();
    expect(versionOption().evaluate().length, greaterThan(1));
    await tester.tap(versionOption().first);
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('installer-download')), findsOneWidget);
    expect(find.byKey(const ValueKey('installer-cancel')), findsNothing);
    expect(find.text('取消'), findsNothing);
    expect(find.byKey(const ValueKey('installer-name')), findsOneWidget);
    expect(find.text('Forge'), findsOneWidget);
    expect(find.text('NeoForge'), findsOneWidget);
    expect(find.text('Fabric'), findsOneWidget);
    expect(find.text('可以添加'), findsNWidgets(5));
    await tester.tap(find.byKey(const ValueKey('installer-back')));
    await tester.pumpAndSettle();
    expect(versionOption(), findsOneWidget);
    await tester.tap(find.text('Mod'));
    await tester.pump();
    expect(find.byTooltip('刷新版本清单'), findsNothing);
    await mouse.moveTo(tester.getCenter(gameTile));
    await tester.pump(const Duration(milliseconds: 250));
    expect(find.byTooltip('刷新版本清单'), findsNothing);
    await mouse.moveTo(const Offset(1, 1));
    await tester.pump(const Duration(milliseconds: 250));
    for (var attempt = 0; attempt < 24; attempt++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 500)),
      );
      await tester.pump();
      if (find.text('正在获取内容').evaluate().isEmpty) {
        break;
      }
    }
    expect(find.text('搜索内容'), findsOneWidget);
    expect(find.text('重置条件'), findsOneWidget);
    expect(find.text('类型'), findsOneWidget);
    await tester.tap(find.text('游戏下载'));
    await tester.pump();
    expect(find.text('最新版本'), findsOneWidget);
    expect(find.textContaining('正在获取 Mojang 版本清单'), findsNothing);
    await tester.tap(find.text('Mod'));
    await tester.pump();
    expect(find.text('搜索内容'), findsOneWidget);
    expect(find.text('正在获取内容'), findsNothing);
    expect(tester.takeException(), isNull);
    await tester.pumpWidget(const SizedBox.shrink());
    controller.dispose();
    if (directory.existsSync()) {
      directory.deleteSync(recursive: true);
    }
  }, timeout: const Timeout(Duration(minutes: 3)));
}
