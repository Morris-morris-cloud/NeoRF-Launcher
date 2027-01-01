# NeoRF

NeoRF 是一个面向 Windows 和 Apple Silicon Mac 的 Minecraft: Java Edition 启动器，界面简洁。

![NeoRF 启动页](docs/images/home.png)

## 功能

- 安装正式版、预览版、远古版和愚人节版。
- 支持原版以及 Fabric、Legacy Fabric、Quilt、Forge、NeoForge。
- 管理微软账号、离线账号和第三方认证账号。
- 下载 Mod、整合包、光影和资源包。
- 管理实例，包括选择、编辑、修复、删除和磁盘占用统计。
- 查看日志、分析崩溃和预览启动命令。
- Windows 版启动时检查 GitHub Releases，并支持自动安装更新；macOS 版可从“设置 > 关于”打开 Releases 页面获取更新。

## 下载与使用

1. 前往 [GitHub Releases](https://github.com/NeoRF-Studio/NeoRF-Launcher/releases) 下载适用于系统的版本：Windows 使用 `NeoRF.exe`，Apple Silicon Mac 使用 `NeoRF-macOS-arm64.zip`。
2. Windows 用户把 `NeoRF.exe` 放在有写入权限的文件夹中运行。macOS 用户解压 ZIP，并将 NeoRF 应用移至“应用程序”文件夹。首次打开时若系统提示无法验证，请确认从官方 Releases 下载后，在 Finder 中按住 Control 点按应用并选择“打开”。
3. 在“下载”页安装需要的游戏版本和加载器。
4. 在“设置 > 启动设置”检查游戏目录、Java 和内存设置。
5. 回到“启动”页，选择账号后开始游戏。

## 数据位置

Windows 版本为便携式启动器，所有数据都位于 `NeoRF.exe` 所在目录：

```text
NeoRF.exe
NeoRF/         设置、账号、日志、更新文件和运行时缓存
.minecraft/    游戏目录
```

移动启动器时，把整个文件夹一起移动，配置和游戏数据会跟着走。

macOS 版本将配置和游戏数据保存在当前用户的应用程序支持目录中。

## 更新

Windows 启动器会在启动时检查 GitHub Releases，并可在“设置 > 关于”中安装更新。macOS 用户可在“设置 > 关于”中打开 Releases 页面手动下载新版。

## 隐私

NeoRF 不包含遥测或广告，详细说明见 [隐私政策](docs/PRIVACY.md)。

## 反馈

遇到问题或有功能建议，欢迎在 [GitHub Issues](https://github.com/NeoRF-Studio/NeoRF-Launcher/issues) 中反馈。

## 许可证

本项目使用 MIT 许可证，详见 [LICENSE](LICENSE)。

Minecraft 是 Mojang Studios 的商标。NeoRF 与 Mojang 或 Microsoft 没有关联。
