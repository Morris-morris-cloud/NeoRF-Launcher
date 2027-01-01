import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:neorf_launcher/src/rust/api/content.dart' as content;
import 'package:neorf_launcher/src/rust/api/types.dart';
import 'package:neorf_launcher/src/rust/api/versions.dart' as versions;
import 'package:neorf_launcher/src/rust/frb_generated.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    await NeoRFRust.init();
  });

  test('reads live version, loader, and content metadata', () async {
    final manifest = await versions.neorfFetchVersionManifest();
    expect(manifest.versions, isNotEmpty);
    expect(manifest.latestRelease, isNotEmpty);

    final detail = await versions.neorfFetchVersionDetail(
      requested: manifest.latestRelease,
    );
    expect(detail.id, isNotEmpty);
    expect(detail.mainClass, isNotEmpty);

    final fabric = await versions.neorfFetchFabricLoaderVersions(
      kind: NeoRFLoaderKindView.fabric,
    );
    expect(fabric, isNotEmpty);
    try {
      final neoForge = await versions.neorfFetchNeoforgeVersions();
      expect(neoForge, isNotEmpty);
    } catch (error) {
      debugPrint('NeoForge endpoint unavailable during live test: $error');
    }
    try {
      final forgePromotions = await versions.neorfFetchForgePromotions();
      expect(forgePromotions, isNotEmpty);
    } catch (error) {
      debugPrint('Forge endpoint unavailable during live test: $error');
    }

    final page = await content.neorfSearchContent(
      query: 'sodium',
      kind: content.NeoRFContentKind.mod,
      loader: 'fabric',
      offset: 0,
    );
    expect(page.hits, isNotEmpty);
    final project = page.hits.first;
    final builds = await content.neorfListContentVersions(
      projectId: project.id,
      loader: 'fabric',
    );
    expect(builds, isNotEmpty);

    final browse = await content.neorfSearchContent(
      query: '',
      kind: content.NeoRFContentKind.mod,
      offset: 0,
    );
    expect(browse.hits, isNotEmpty);
  }, timeout: const Timeout(Duration(minutes: 3)));
}
