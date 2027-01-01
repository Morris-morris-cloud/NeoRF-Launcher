import 'package:material_ui/material_ui.dart';

import 'app_controller.dart';
import 'ui/app_shell.dart';
import 'ui/neorf_widgets.dart';

class NeoRFApp extends StatelessWidget {
  const NeoRFApp({super.key, required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        return _NeoRFScaledViewport(
          child: MaterialApp(
            title: 'NeoRF',
            debugShowCheckedModeBanner: false,
            theme: neorfThemeData(),
            home: AppShell(controller: controller),
          ),
        );
      },
    );
  }
}

class _NeoRFScaledViewport extends StatelessWidget {
  const _NeoRFScaledViewport({required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    return ColoredBox(
      color: NeoRFColors.background,
      child: LayoutBuilder(
        builder: (context, constraints) {
          return FittedBox(
            fit: BoxFit.contain,
            alignment: Alignment.center,
            child: SizedBox(width: 760, height: 560, child: child),
          );
        },
      ),
    );
  }
}
