import 'package:material_ui/material_ui.dart';

import 'neorf_loading_icon.dart';
import 'neorf_widgets.dart';

class NeoRFLoadingCard extends StatelessWidget {
  const NeoRFLoadingCard({super.key, this.iconSize = 104});

  final double iconSize;

  @override
  Widget build(BuildContext context) {
    return NeoRFCard(
      padding: const EdgeInsets.all(24),
      child: NeoRFLoadingIcon(size: iconSize),
    );
  }
}
