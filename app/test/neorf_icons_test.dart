import 'dart:io';

import 'package:flutter_svg/flutter_svg.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:neorf_launcher/ui/neorf_icons.dart';

void main() {
  test('every registered icon is an official Lucide SVG asset', () {
    final source = File('lib/ui/neorf_icons.dart').readAsStringSync();
    final paths = RegExp(r'assets/icons/lucide/[a-z0-9-]+\.svg')
        .allMatches(source)
        .map((match) => match.group(0)!)
        .toSet();
    final files = Directory('assets/icons/lucide')
        .listSync()
        .whereType<File>()
        .where((file) => file.path.endsWith('.svg'))
        .toList();
    expect(paths.length, 47);
    expect(files.length, paths.length);
    for (final path in paths) {
      final file = File(path);
      expect(file.existsSync(), isTrue, reason: path);
      expect(file.readAsStringSync(), contains('lucide-static'), reason: path);
    }
    expect(File('assets/icons/lucide/LICENSE').existsSync(), isTrue);
  });

  test('UI sources contain no Material icon glyphs', () {
    final pattern = RegExp(r'\bIcons\.|\bIcon\(');
    final offenders = <String>[];
    final files = Directory('lib/ui')
        .listSync()
        .whereType<File>()
        .where((file) => file.path.endsWith('.dart'));
    for (final file in files) {
      final lines = file.readAsLinesSync();
      for (var index = 0; index < lines.length; index++) {
        if (pattern.hasMatch(lines[index])) {
          offenders.add('${file.path}:${index + 1}');
        }
      }
    }
    expect(offenders, isEmpty);
  });

  testWidgets('NeoRFIcon follows the surrounding icon theme', (tester) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: IconTheme(
          data: IconThemeData(color: Colors.red, size: 30),
          child: NeoRFIcon(icon: NeoRFLucideIcons.download),
        ),
      ),
    );
    final icon = tester.widget<SvgPicture>(find.byType(SvgPicture));
    expect(icon.width, 30);
    expect(icon.height, 30);
    expect(icon.colorFilter, isNotNull);
    expect(tester.takeException(), isNull);
  });

  testWidgets('NeoRFIcon keeps its requested SVG size in tight constraints', (
    tester,
  ) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Center(
          child: SizedBox(
            width: 28,
            height: 28,
            child: NeoRFIcon(icon: NeoRFLucideIcons.info, size: 18),
          ),
        ),
      ),
    );
    expect(tester.getSize(find.byType(SvgPicture)), const Size(18, 18));
    expect(tester.takeException(), isNull);
  });
}
