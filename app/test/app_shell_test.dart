import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:neorf_launcher/app_controller.dart';
import 'package:neorf_launcher/app_models.dart';
import 'package:neorf_launcher/neorf_updates.dart';
import 'package:neorf_launcher/src/rust/api/accounts.dart' as accounts;
import 'package:neorf_launcher/src/rust/api/types.dart';
import 'package:neorf_launcher/src/rust/frb_generated.dart';
import 'package:neorf_launcher/ui/accounts_panel.dart';
import 'package:neorf_launcher/ui/app_shell.dart';
import 'package:neorf_launcher/ui/instances_panel.dart';
import 'package:neorf_launcher/ui/neorf_icons.dart';
import 'package:neorf_launcher/ui/neorf_widgets.dart';

Finder neoRFIcon(String icon) => find.byWidgetPredicate(
  (widget) => widget is NeoRFIcon && widget.icon == icon,
);

class _TestController extends AppController {
  _TestController({required Directory supportDirectory})
    : super(supportDirectory: supportDirectory, enablePolling: false);

  void emit() => notifyListeners();
}

class _TestUpdateService implements NeoRFUpdateService {
  int checks = 0;

  @override
  Future<NeoRFUpdateCheckResult> checkForUpdate() async {
    checks++;
    return NeoRFUpdateCheckResult(
      update: NeoRFUpdateInfo(
        version: '0.1.0-rc.2',
        tag: 'v0.1.0-rc.2',
        notes: '',
        downloadUrl: Uri.parse('https://example.com/NeoRF.exe'),
        pageUrl: Uri.parse('https://example.com/releases'),
      ),
    );
  }

  @override
  Future<void> downloadAndInstall(
    NeoRFUpdateInfo update, {
    required NeoRFUpdateProgress onProgress,
  }) async {
    onProgress(1);
  }
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    await NeoRFRust.init();
  });

  testWidgets('renders the sketched home and switches settings sections', (
    tester,
  ) async {
    await tester.binding.setSurfaceSize(const Size(1080, 800));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final directory = Directory.systemTemp.createTempSync('neorf-shell-test-');
    final controller = _TestController(supportDirectory: directory);
    var minimizeCount = 0;
    var closeCount = 0;
    await tester.runAsync(() async {
      await controller.initialize();
      final account = await accounts.neorfOfflineAccount(
        username: 'NeoRF_Test',
      );
      await controller.addOrReplaceAccount(account);
      await controller.upsertInstance(
        const NeoRFInstanceInfo(
          id: 'fabric-test',
          name: 'Fabric Test',
          version: '1.21.1',
          loaderKind: 'fabric',
          loaderBuild: '0.16.9',
        ),
      );
    });
    await tester.pumpWidget(
      ListenableBuilder(
        listenable: controller,
        builder: (context, _) => MaterialApp(
          theme: neorfThemeData(),
          home: AppShell(
            controller: controller,
            onMinimize: () => minimizeCount++,
            onClose: () => closeCount++,
            onDrag: () {},
          ),
        ),
      ),
    );
    await tester.pump();

    expect(find.text('1.21.1'), findsOneWidget);
    expect(find.text('Fabric'), findsOneWidget);
    expect(find.text('Fabric 0.16.9'), findsNothing);
    expect(find.text('NeoRF_Test'), findsOneWidget);
    expect(find.text('离线账号'), findsNothing);
    expect(find.text('MINECRAFT JAVA EDITION'), findsNothing);
    expect(neoRFIcon(NeoRFLucideIcons.chevronUp), findsNWidgets(2));
    expect(neoRFIcon(NeoRFLucideIcons.chevronDown), findsNWidgets(2));
    expect(neoRFIcon(NeoRFLucideIcons.layers), findsNothing);
    expect(neoRFIcon(NeoRFLucideIcons.userRound), findsOneWidget);
    expect(find.byTooltip('实例管理'), findsOneWidget);
    expect(find.byTooltip('账号管理'), findsOneWidget);

    final titleVersion = find.byKey(const ValueKey('launch-title-version'));
    final titleLoader = find.byKey(const ValueKey('launch-title-loader'));
    final accountChoice = find.byKey(const ValueKey('account-choice'));
    final accountChoiceText = find.descendant(
      of: accountChoice,
      matching: find.byType(Text),
    );
    expect(tester.widget<Text>(accountChoiceText).data, 'NeoRF_Test');
    final accountRect = tester.getRect(accountChoice);
    final titleVersionRect = tester.getRect(titleVersion);
    final titleLoaderRect = tester.getRect(titleLoader);
    expect(titleVersionRect.left, closeTo(NeoRFInsets.screen, 0.01));
    expect(titleLoaderRect.left, greaterThan(titleVersionRect.right));
    expect(neoRFIcon(NeoRFLucideIcons.userRoundPlus), findsNothing);
    final titleVersionText = tester.widget<Text>(titleVersion);
    final titleLoaderText = tester.widget<Text>(titleLoader);
    expect(titleVersionText.style?.color, NeoRFColors.textPrimary);
    expect(titleLoaderText.style?.color, NeoRFColors.textMuted);
    expect(titleVersionText.style?.fontSize, NeoRFType.display);
    expect(titleLoaderText.style?.fontSize, NeoRFType.compactLoader);
    expect(titleVersionText.style?.fontWeight, FontWeight.w500);
    expect(titleLoaderText.style?.fontWeight, FontWeight.w500);
    expect(
      titleVersionText.style?.fontFeatures,
      contains(const FontFeature.tabularFigures()),
    );
    expect(titleLoaderText.data, 'Fabric');

    final statusRect = tester.getRect(
      find.byKey(const ValueKey('launch-status')),
    );
    final buttonRect = tester.getRect(
      find.byKey(const ValueKey('launch-button')),
    );
    expect(statusRect.left, closeTo(24, 0.01));
    expect(statusRect.height, closeTo(NeoRFType.display, 0.01));
    expect(statusRect.bottom, closeTo(776, 0.01));
    expect(buttonRect.bottom, closeTo(776, 0.01));
    expect(accountRect.bottom, lessThan(buttonRect.top));
    expect(accountRect.left, greaterThan(buttonRect.left));
    expect(accountRect.right, lessThan(buttonRect.right));
    final launchButton = find.descendant(
      of: find.byKey(const ValueKey('launch-button')),
      matching: find.byType(FilledButton),
    );
    expect(launchButton, findsOneWidget);
    final launchRect = tester.getRect(launchButton);
    expect(launchRect.right, closeTo(1056, 0.01));
    expect(launchRect.width, closeTo(NeoRFControls.compactActionWidth, 0.01));
    expect(launchRect.height, closeTo(NeoRFControls.compactActionHeight, 0.01));
    expect(
      find.descendant(of: launchButton, matching: find.byType(Text)),
      findsNothing,
    );
    final launchIcon = tester.getRect(
      find.descendant(
        of: launchButton,
        matching: neoRFIcon(NeoRFLucideIcons.play),
      ),
    );
    expect(launchIcon.center.dx, closeTo(launchRect.center.dx, 0.01));
    expect(launchIcon.center.dy, closeTo(launchRect.center.dy, 0.01));
    expect(launchIcon.width, closeTo(NeoRFControls.compactActionIcon, 0.01));
    final launchButtonWidget = tester.widget<FilledButton>(launchButton);
    expect(
      launchButtonWidget.style?.backgroundColor?.resolve(<WidgetState>{}),
      NeoRFColors.accent,
    );
    expect(launchButtonWidget.style?.elevation?.resolve(<WidgetState>{}), 0);
    expect(
      launchButtonWidget.style?.shadowColor?.resolve(<WidgetState>{}),
      Colors.transparent,
    );
    expect(
      launchButtonWidget.style?.shape?.resolve(<WidgetState>{}),
      isA<RoundedRectangleBorder>(),
    );

    final logoRect = tester.getRect(
      find.byKey(const ValueKey('titlebar-logo')),
    );
    expect(logoRect.left, closeTo(titleVersionRect.left, 0.01));
    final startTabRect = tester.getRect(
      find.byKey(const ValueKey('title-tab-启动')),
    );
    final downloadTabRect = tester.getRect(
      find.byKey(const ValueKey('title-tab-下载')),
    );
    final settingsTabRect = tester.getRect(
      find.byKey(const ValueKey('title-tab-设置')),
    );
    final minimizeRect = tester.getRect(
      find
          .ancestor(
            of: neoRFIcon(NeoRFLucideIcons.minus),
            matching: find.byType(IconButton),
          )
          .first,
    );
    final closeRect = tester.getRect(
      find
          .ancestor(
            of: neoRFIcon(NeoRFLucideIcons.x),
            matching: find.byType(IconButton),
          )
          .first,
    );
    expect(logoRect.left, closeTo(24, 0.01));
    expect(logoRect.right, lessThan(startTabRect.left));
    expect((startTabRect.left + settingsTabRect.right) / 2, closeTo(540, 0.5));
    expect(minimizeRect.left, greaterThan(settingsTabRect.right));
    expect(minimizeRect.right, closeTo(1020, 0.01));
    expect(closeRect.left, closeTo(1024, 0.01));
    expect(closeRect.right, closeTo(1064, 0.01));
    expect(closeRect.right - 8, closeTo(launchRect.right, 0.01));
    final closeButton = tester.widget<IconButton>(
      find
          .ancestor(
            of: neoRFIcon(NeoRFLucideIcons.x),
            matching: find.byType(IconButton),
          )
          .first,
    );
    expect(
      closeButton.style?.backgroundColor?.resolve(<WidgetState>{}),
      Colors.transparent,
    );
    for (final rect in [
      logoRect,
      startTabRect,
      downloadTabRect,
      settingsTabRect,
      minimizeRect,
      closeRect,
    ]) {
      expect(rect.center.dy, closeTo(40, 0.01));
    }
    expect(find.text('游戏启动'), findsNothing);
    expect(find.text('启动'), findsOneWidget);
    expect(neoRFIcon(NeoRFLucideIcons.download), findsNothing);
    expect(neoRFIcon(NeoRFLucideIcons.slidersHorizontal), findsNothing);
    expect(
      find.byKey(const ValueKey('title-tab-indicator-启动')),
      findsOneWidget,
    );
    expect(find.byKey(const ValueKey('title-tab-indicator-下载')), findsNothing);
    expect(find.byKey(const ValueKey('title-tab-indicator-设置')), findsNothing);
    await tester.tap(neoRFIcon(NeoRFLucideIcons.minus));
    await tester.tap(neoRFIcon(NeoRFLucideIcons.x));
    expect(minimizeCount, 1);
    expect(closeCount, 1);

    controller.processStatus = const NeoRFProcessStatusView(
      running: true,
      stopping: false,
      starting: false,
      pid: 1234,
    );
    controller.emit();
    await tester.pump();
    expect(neoRFIcon(NeoRFLucideIcons.square), findsOneWidget);
    expect(find.byTooltip('结束游戏'), findsOneWidget);
    expect(
      find.descendant(of: launchButton, matching: find.byType(Text)),
      findsNothing,
    );
    expect(tester.takeException(), isNull);

    controller.processStatus = const NeoRFProcessStatusView(
      running: true,
      stopping: true,
      starting: false,
      pid: 1234,
    );
    controller.emit();
    await tester.pump();
    expect(find.byTooltip('结束游戏'), findsOneWidget);
    expect(neoRFIcon(NeoRFLucideIcons.square), findsOneWidget);
    expect(tester.widget<FilledButton>(launchButton).onPressed, isNull);
    expect(tester.takeException(), isNull);

    controller.processStatus = const NeoRFProcessStatusView(
      running: false,
      stopping: false,
      starting: true,
    );
    controller.emit();
    await tester.pump();
    expect(find.byTooltip('正在准备并启动游戏'), findsOneWidget);
    expect(
      find.descendant(
        of: launchButton,
        matching: find.byType(CircularProgressIndicator),
      ),
      findsOneWidget,
    );
    expect(tester.widget<FilledButton>(launchButton).onPressed, isNull);
    expect(tester.takeException(), isNull);

    controller.processStatus = const NeoRFProcessStatusView(
      running: false,
      stopping: false,
      starting: false,
    );
    controller.emit();
    await tester.pump();
    await tester.tap(find.text('设置').first);
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey('title-tab-indicator-启动')), findsNothing);
    expect(
      find.byKey(const ValueKey('title-tab-indicator-设置')),
      findsOneWidget,
    );
    expect(find.text('启动设置'), findsOneWidget);
    expect(find.text('保存设置'), findsWidgets);
    expect(
      find.byWidgetPredicate(
        (widget) =>
            widget is NeoRFSidebarTile &&
            (widget.label == '实例管理' || widget.label == '账号管理'),
      ),
      findsNothing,
    );

    await tester.tap(find.text('关于').first);
    await tester.pump();
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 500)),
    );
    await tester.pump();
    expect(find.text('NeoRF Launcher'), findsOneWidget);

    await tester.pumpWidget(const SizedBox.shrink());
    controller.dispose();
    if (directory.existsSync()) {
      directory.deleteSync(recursive: true);
    }
  });

  testWidgets('settings sections stay usable at the minimum window size', (
    tester,
  ) async {
    await tester.binding.setSurfaceSize(const Size(760, 560));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final directory = Directory.systemTemp.createTempSync('neorf-shell-small-');
    final controller = _TestController(supportDirectory: directory);
    await tester.runAsync(controller.initialize);
    await tester.pumpWidget(
      ListenableBuilder(
        listenable: controller,
        builder: (context, _) => MaterialApp(
          theme: neorfThemeData(),
          home: AppShell(
            controller: controller,
            onMinimize: () {},
            onClose: () {},
            onDrag: () {},
          ),
        ),
      ),
    );
    await tester.pump();
    expect(tester.takeException(), isNull);
    expect(find.text('Minecraft'), findsOneWidget);
    expect(find.text('未选择版本'), findsNothing);
    expect(find.text('未选择加载器'), findsNothing);
    expect(find.text('未选择账户'), findsOneWidget);
    final launchButton = tester.widget<FilledButton>(
      find.byWidgetPredicate((widget) => widget is FilledButton),
    );
    expect(launchButton.onPressed, isNull);
    final statusRect = tester.getRect(
      find.byKey(const ValueKey('launch-status')),
    );
    final titleRect = tester.getRect(
      find.byKey(const ValueKey('launch-title')),
    );
    final accountRect = tester.getRect(
      find.byKey(const ValueKey('account-choice')),
    );
    final logoRect = tester.getRect(
      find.byKey(const ValueKey('titlebar-logo')),
    );
    expect(titleRect.left, closeTo(24, 0.01));
    expect(logoRect.left, closeTo(titleRect.left, 0.01));
    final buttonRect = tester.getRect(
      find.byKey(const ValueKey('launch-button')),
    );
    expect(statusRect.height, closeTo(NeoRFType.display, 0.01));
    expect(statusRect.left, closeTo(24, 0.01));
    expect(statusRect.bottom, closeTo(536, 0.01));
    expect(titleRect.center.dy, closeTo(statusRect.center.dy, 0.01));
    expect(buttonRect.bottom, closeTo(536, 0.01));
    expect(buttonRect.right, closeTo(736, 0.01));
    expect(buttonRect.width, closeTo(NeoRFControls.compactActionWidth, 0.01));
    expect(buttonRect.height, closeTo(NeoRFControls.compactActionHeight, 0.01));
    expect(accountRect.bottom, lessThan(buttonRect.top));
    expect(accountRect.left, greaterThan(buttonRect.left));
    expect(accountRect.right, lessThan(buttonRect.right));
    final startTabRect = tester.getRect(
      find.byKey(const ValueKey('title-tab-启动')),
    );
    final settingsTabRect = tester.getRect(
      find.byKey(const ValueKey('title-tab-设置')),
    );
    expect((startTabRect.left + settingsTabRect.right) / 2, closeTo(380, 0.5));
    await tester.tap(find.text('设置').first);
    await tester.pumpAndSettle();
    for (final label in ['启动设置', '运行工具', '关于']) {
      await tester.tap(find.text(label).first);
      await tester.pump();
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 300)),
      );
      await tester.pump();
      expect(
        tester.takeException(),
        isNull,
        reason: 'overflow while showing $label',
      );
    }
    await tester.pumpWidget(const SizedBox.shrink());
    controller.dispose();
    if (directory.existsSync()) {
      directory.deleteSync(recursive: true);
    }
  });

  testWidgets('home account choice opens its dropdown', (tester) async {
    await tester.binding.setSurfaceSize(const Size(960, 720));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final directory = Directory.systemTemp.createTempSync('neorf-shell-pick-');
    final controller = _TestController(supportDirectory: directory);
    await tester.runAsync(() async {
      await controller.initialize();
      final account = await accounts.neorfOfflineAccount(
        username: 'NeoRF_Test',
      );
      await controller.addOrReplaceAccount(account);
      await controller.upsertInstance(
        const NeoRFInstanceInfo(
          id: 'fabric-test',
          name: 'Fabric Test',
          version: '1.21.1',
          loaderKind: 'fabric',
          loaderBuild: '0.16.9',
        ),
      );
    });
    await tester.pumpWidget(
      ListenableBuilder(
        listenable: controller,
        builder: (context, _) => MaterialApp(
          theme: neorfThemeData(),
          home: AppShell(
            controller: controller,
            onMinimize: () {},
            onClose: () {},
            onDrag: () {},
          ),
        ),
      ),
    );
    await tester.pump();

    await tester.tap(find.byKey(const ValueKey('account-choice')));
    await tester.pumpAndSettle();
    expect(find.text('NeoRF_Test'), findsNWidgets(2));
    expect(find.text('离线账号'), findsOneWidget);
    await tester.tapAt(const Offset(12, 300));
    await tester.pumpAndSettle();
    expect(find.text('NeoRF_Test'), findsOneWidget);
    expect(find.text('离线账号'), findsNothing);
    expect(tester.takeException(), isNull);

    await tester.pumpWidget(const SizedBox.shrink());
    controller.dispose();
    if (directory.existsSync()) {
      directory.deleteSync(recursive: true);
    }
  });

  testWidgets('home account dropdown switches the selected account', (
    tester,
  ) async {
    await tester.binding.setSurfaceSize(const Size(960, 720));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final directory = Directory.systemTemp.createTempSync(
      'neorf-shell-switch-',
    );
    final controller = _TestController(supportDirectory: directory);
    late NeoRFAccountView otherAccount;
    await tester.runAsync(() async {
      await controller.initialize();
      final account = await accounts.neorfOfflineAccount(
        username: 'NeoRF_Test',
      );
      await controller.addOrReplaceAccount(account);
      otherAccount = await accounts.neorfOfflineAccount(
        username: 'NeoRF_Other',
      );
      await controller.addOrReplaceAccount(otherAccount);
      await controller.upsertInstance(
        const NeoRFInstanceInfo(
          id: 'fabric-test',
          name: 'Fabric Test',
          version: '1.21.1',
          loaderKind: 'fabric',
          loaderBuild: '0.16.9',
        ),
      );
      await controller.upsertInstance(
        const NeoRFInstanceInfo(
          id: 'forge-test',
          name: 'Forge Test',
          version: '1.20.1',
          loaderKind: 'forge',
          loaderBuild: '47.4.0',
        ),
      );
    });
    await tester.pumpWidget(
      ListenableBuilder(
        listenable: controller,
        builder: (context, _) => MaterialApp(
          theme: neorfThemeData(),
          home: AppShell(
            controller: controller,
            onMinimize: () {},
            onClose: () {},
            onDrag: () {},
          ),
        ),
      ),
    );
    await tester.pump();
    expect(controller.settings.selectedInstanceId, 'forge-test');
    expect(
      controller.settings.selectedAccountId,
      isNot(otherAccount.accountId),
    );

    await tester.tap(find.byKey(const ValueKey('account-choice')));
    await tester.pumpAndSettle();
    await tester.tap(find.text('NeoRF_Other'));
    await tester.pumpAndSettle();
    expect(controller.settings.selectedAccountId, otherAccount.accountId);
    expect(find.text('离线账号'), findsNothing);
    expect(tester.takeException(), isNull);

    await tester.pumpWidget(const SizedBox.shrink());
    controller.dispose();
    if (directory.existsSync()) {
      directory.deleteSync(recursive: true);
    }
  });

  testWidgets('home manager entries open functional management dialogs', (
    tester,
  ) async {
    await tester.binding.setSurfaceSize(const Size(960, 720));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final directory = Directory.systemTemp.createTempSync(
      'neorf-shell-manage-',
    );
    final controller = _TestController(supportDirectory: directory);
    late NeoRFAccountView otherAccount;
    await tester.runAsync(() async {
      await controller.initialize();
      final account = await accounts.neorfOfflineAccount(
        username: 'NeoRF_Test',
      );
      await controller.addOrReplaceAccount(account);
      otherAccount = await accounts.neorfOfflineAccount(
        username: 'NeoRF_Other',
      );
      await controller.addOrReplaceAccount(otherAccount);
      await controller.upsertInstance(
        const NeoRFInstanceInfo(
          id: 'fabric-test',
          name: 'Fabric Test',
          version: '1.21.1',
          loaderKind: 'fabric',
          loaderBuild: '0.16.9',
        ),
      );
      await controller.upsertInstance(
        const NeoRFInstanceInfo(
          id: 'forge-test',
          name: 'Forge Test',
          version: '1.20.1',
          loaderKind: 'forge',
          loaderBuild: '47.4.0',
        ),
      );
    });
    await tester.pumpWidget(
      ListenableBuilder(
        listenable: controller,
        builder: (context, _) => MaterialApp(
          theme: neorfThemeData(),
          home: AppShell(
            controller: controller,
            onMinimize: () {},
            onClose: () {},
            onDrag: () {},
          ),
        ),
      ),
    );
    await tester.pump();
    expect(controller.settings.selectedInstanceId, 'forge-test');

    await tester.tap(find.byTooltip('实例管理'));
    await tester.pumpAndSettle();
    expect(find.byType(InstancesPanel), findsOneWidget);
    expect(find.text('实例管理'), findsOneWidget);
    expect(
      find.byKey(const ValueKey('title-tab-indicator-启动')),
      findsOneWidget,
    );
    expect(find.byKey(const ValueKey('title-tab-indicator-设置')), findsNothing);
    await tester.ensureVisible(find.text('设为当前').first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('设为当前').first);
    await tester.pumpAndSettle();
    expect(controller.settings.selectedInstanceId, 'fabric-test');
    await tester.tap(find.byKey(const ValueKey('management-dialog-close')));
    await tester.pumpAndSettle();
    expect(find.byType(InstancesPanel), findsNothing);

    await tester.tap(find.byTooltip('账号管理'));
    await tester.pumpAndSettle();
    expect(find.byType(AccountsPanel), findsOneWidget);
    expect(
      find.byKey(const ValueKey('title-tab-indicator-启动')),
      findsOneWidget,
    );
    expect(find.byKey(const ValueKey('title-tab-indicator-设置')), findsNothing);
    await tester.ensureVisible(find.text('设为当前').first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('设为当前').first);
    await tester.pumpAndSettle();
    expect(controller.settings.selectedAccountId, otherAccount.accountId);
    await tester.tap(find.byKey(const ValueKey('management-dialog-close')));
    await tester.pumpAndSettle();
    expect(find.byType(AccountsPanel), findsNothing);
    expect(tester.takeException(), isNull);

    await tester.pumpWidget(const SizedBox.shrink());
    controller.dispose();
    if (directory.existsSync()) {
      directory.deleteSync(recursive: true);
    }
  });

  testWidgets('home checks updates on startup and exposes them in about', (
    tester,
  ) async {
    await tester.binding.setSurfaceSize(const Size(960, 720));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final directory = Directory.systemTemp.createTempSync(
      'neorf-shell-update-',
    );
    final controller = _TestController(supportDirectory: directory);
    await tester.runAsync(controller.initialize);
    final service = _TestUpdateService();
    final updateController = NeoRFUpdateController(service: service);
    addTearDown(updateController.dispose);
    await tester.pumpWidget(
      ListenableBuilder(
        listenable: controller,
        builder: (context, _) => MaterialApp(
          theme: neorfThemeData(),
          home: AppShell(
            controller: controller,
            updateController: updateController,
            onMinimize: () {},
            onClose: () {},
            onDrag: () {},
          ),
        ),
      ),
    );
    await tester.pump();
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 30)),
    );
    await tester.pump();
    expect(service.checks, 1);

    await tester.tap(find.byKey(const ValueKey('title-tab-设置')));
    await tester.pumpAndSettle();
    await tester.tap(
      find.descendant(
        of: find.byKey(const ValueKey('settings-sidebar')),
        matching: find.text('关于'),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('更新到 0.1.0-rc.2'), findsOneWidget);
    expect(tester.takeException(), isNull);

    await tester.pumpWidget(const SizedBox.shrink());
    controller.dispose();
    if (directory.existsSync()) {
      directory.deleteSync(recursive: true);
    }
  });

  testWidgets('home manager dialogs fit the minimum window', (tester) async {
    await tester.binding.setSurfaceSize(const Size(760, 560));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final directory = Directory.systemTemp.createTempSync(
      'neorf-shell-manage-small-',
    );
    final controller = _TestController(supportDirectory: directory);
    await tester.runAsync(() async {
      await controller.initialize();
      await controller.upsertInstance(
        const NeoRFInstanceInfo(
          id: 'fabric-test',
          name: 'Fabric Test',
          version: '1.21.1',
          loaderKind: 'fabric',
          loaderBuild: '0.16.9',
        ),
      );
    });
    await tester.pumpWidget(
      ListenableBuilder(
        listenable: controller,
        builder: (context, _) => MaterialApp(
          theme: neorfThemeData(),
          home: AppShell(
            controller: controller,
            onMinimize: () {},
            onClose: () {},
            onDrag: () {},
          ),
        ),
      ),
    );
    await tester.pump();

    await tester.tap(find.byKey(const ValueKey('account-choice')));
    await tester.pumpAndSettle();
    expect(find.byType(AccountsPanel), findsOneWidget);
    expect(find.byKey(const ValueKey('account-add')), findsOneWidget);
    expect(
      find.byKey(const ValueKey('title-tab-indicator-启动')),
      findsOneWidget,
    );
    expect(tester.takeException(), isNull);
    await tester.tap(find.byKey(const ValueKey('management-dialog-close')));
    await tester.pumpAndSettle();
    expect(find.byType(AccountsPanel), findsNothing);

    await tester.tap(find.byTooltip('实例管理'));
    await tester.pumpAndSettle();
    expect(find.byType(InstancesPanel), findsOneWidget);
    expect(find.byKey(const ValueKey('instance-install-new')), findsOneWidget);
    expect(
      find.byKey(const ValueKey('title-tab-indicator-启动')),
      findsOneWidget,
    );
    expect(tester.takeException(), isNull);

    await tester.pumpWidget(const SizedBox.shrink());
    controller.dispose();
    if (directory.existsSync()) {
      directory.deleteSync(recursive: true);
    }
  });

  testWidgets('home title describes a vanilla game', (tester) async {
    await tester.binding.setSurfaceSize(const Size(960, 720));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final directory = Directory.systemTemp.createTempSync(
      'neorf-shell-vanilla-',
    );
    final controller = _TestController(supportDirectory: directory);
    await tester.runAsync(() async {
      await controller.initialize();
      await controller.upsertInstance(
        const NeoRFInstanceInfo(
          id: 'vanilla-test',
          name: '1.20.1',
          version: '1.20.1',
          loaderBuild: 'latest',
        ),
      );
    });
    await tester.pumpWidget(
      ListenableBuilder(
        listenable: controller,
        builder: (context, _) => MaterialApp(
          theme: neorfThemeData(),
          home: AppShell(
            controller: controller,
            onMinimize: () {},
            onClose: () {},
            onDrag: () {},
          ),
        ),
      ),
    );
    await tester.pump();

    expect(
      tester
          .widget<Text>(find.byKey(const ValueKey('launch-title-version')))
          .data,
      '1.20.1',
    );
    expect(
      tester
          .widget<Text>(find.byKey(const ValueKey('launch-title-loader')))
          .data,
      '纯原版',
    );
    expect(find.text('未选择账户'), findsOneWidget);
    expect(tester.takeException(), isNull);

    await tester.pumpWidget(const SizedBox.shrink());
    controller.dispose();
    if (directory.existsSync()) {
      directory.deleteSync(recursive: true);
    }
  });
}
