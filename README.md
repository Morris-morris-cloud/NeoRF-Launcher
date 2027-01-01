# NeoRF Launcher

NeoRF Launcher is a Windows desktop launcher for Minecraft: Java Edition. It provides version and loader installation, account switching, content downloads, instance management, game launching, and automatic updates.

The launcher UI is built with Flutter and the local backend is the Rust core in `core/`, which is part of this repository. The public Windows build is distributed as a single `NeoRF.exe`.

## Download

Public builds are published on [GitHub Releases](https://github.com/NeoRF-Studio/NeoRF-Launcher/releases).

## Portable data

Everything is stored next to `NeoRF.exe`, so the folder can be moved as a whole:

- `NeoRF/` contains settings, accounts, updates, and runtime cache.
- `.minecraft/` is the fixed game root.
- `NeoRF/Runtime/` contains the extracted runtime for the current launcher build.

## Updates

NeoRF checks GitHub Releases for newer versions. Release assets must be named `NeoRF.exe`. Downloaded updates are verified against the SignPath Foundation Authenticode signature and the expected NeoRF product version before the launcher replaces the outer executable. The new version is used after restarting NeoRF.

## Code signing policy

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org/).

- Author, reviewer, and approver: 星川羽衣 (`ShengDan0914`)
- Signing is limited to NeoRF Launcher binaries built from this repository by GitHub Actions.
- Every release is approved manually before it is signed.
- Privacy policy: [docs/PRIVACY.md](docs/PRIVACY.md)

## License

MIT. See [LICENSE](LICENSE).

Minecraft is a trademark of Mojang Studios. NeoRF is not affiliated with Mojang or Microsoft.
