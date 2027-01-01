import 'package:material_ui/material_ui.dart';

import '../app_controller.dart';
import 'neorf_icons.dart';
import 'neorf_widgets.dart';

Future<void> showNeoRFManagementDialog({
  required BuildContext context,
  required AppController controller,
  required String title,
  required WidgetBuilder builder,
}) {
  return showDialog<void>(
    context: context,
    builder: (dialogContext) {
      return ListenableBuilder(
        listenable: controller,
        builder: (context, _) {
          return Dialog(
            backgroundColor: NeoRFColors.background,
            insetPadding: const EdgeInsets.symmetric(
              horizontal: 44,
              vertical: 28,
            ),
            child: SizedBox(
              width: 624,
              height: 456,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Padding(
                    padding: const EdgeInsets.fromLTRB(24, 18, 14, 4),
                    child: Row(
                      children: [
                        Expanded(
                          child: Text(
                            title,
                            style: Theme.of(context).textTheme.titleLarge
                                ?.copyWith(
                                  color: NeoRFColors.textPrimary,
                                  fontSize: 20,
                                  fontWeight: FontWeight.w700,
                                ),
                          ),
                        ),
                        IconButton(
                          key: const ValueKey('management-dialog-close'),
                          tooltip: '关闭',
                          onPressed: () => Navigator.pop(dialogContext),
                          icon: const NeoRFIcon(
                            icon: NeoRFLucideIcons.x,
                            size: 20,
                          ),
                        ),
                      ],
                    ),
                  ),
                  Expanded(child: builder(context)),
                ],
              ),
            ),
          );
        },
      );
    },
  );
}
