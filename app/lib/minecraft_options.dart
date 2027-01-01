import 'dart:io';

import 'package:path/path.dart' as p;

Future<bool> neorfEnsureMinecraftChineseLanguage({
  required String instanceDirectory,
  required String version,
  required bool enabled,
}) async {
  if (!enabled) {
    return false;
  }
  final instance = Directory(instanceDirectory);
  if (!await instance.exists()) {
    return false;
  }
  var options = File(p.join(instance.path, 'options.txt'));
  if (!await options.exists()) {
    final yosbr = File(p.join(instance.path, 'config', 'yosbr', 'options.txt'));
    if (await yosbr.exists()) {
      options = yosbr;
    }
  }
  final lines = <String>[];
  int? languageIndex;
  if (await options.exists()) {
    lines.addAll(await options.readAsLines());
    for (var index = 0; index < lines.length; index++) {
      final separator = lines[index].indexOf(':');
      if (separator <= 0) {
        continue;
      }
      if (lines[index].substring(0, separator).trim() == 'lang') {
        languageIndex = index;
        final current = lines[index].substring(separator + 1).trim();
        if (current.isNotEmpty && current.toLowerCase() != 'none') {
          return false;
        }
        break;
      }
    }
  } else {
    await options.parent.create(recursive: true);
  }
  final language = neorfLanguageCodeForVersion(version);
  if (languageIndex == null) {
    lines.add('lang:$language');
  } else {
    lines[languageIndex] = 'lang:$language';
  }
  await options.writeAsString('${lines.join('\n')}\n', flush: true);
  return true;
}

String neorfLanguageCodeForVersion(String version) {
  final lower = version.toLowerCase();
  final legacy = RegExp(r'^1\.(\d+)').firstMatch(lower);
  if (legacy != null) {
    return int.parse(legacy.group(1)!) <= 10 ? 'zh_CN' : 'zh_cn';
  }
  if (RegExp(r'^(?:a|b|c|inf-|rd-|classic)').hasMatch(lower)) {
    return 'zh_CN';
  }
  return 'zh_cn';
}
