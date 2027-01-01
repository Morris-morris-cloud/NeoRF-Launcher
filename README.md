# NeoRF

NeoRF 是一个面向 Windows 的 Minecraft: Java Edition 启动器，界面简洁，数据和游戏文件保存在程序所在目录。

![NeoRF 启动页](docs/images/home.png)

## 功能

- 安装正式版、预览版、远古版和愚人节版。
- 支持原版以及 Fabric、Legacy Fabric、Quilt、Forge、NeoForge。
- 管理微软账号、离线账号和第三方认证账号。
- 下载 Mod、整合包、光影和资源包。
- 管理实例，包括选择、编辑、修复、删除和磁盘占用统计。
- 查看日志、分析崩溃和预览启动命令。
- 启动时检查 GitHub Releases，也可以在“设置 > 关于”中手动检查更新。

## 下载与使用

1. 前往 [GitHub Releases](https://github.com/NeoRF-Studio/NeoRF-Launcher/releases) 下载最新的 `NeoRF.exe`。
2. 把 `NeoRF.exe` 放在有写入权限的文件夹中运行，例如桌面或非系统盘目录。启动器会在程序所在位置保存配置和游戏数据，不建议放进 `Program Files` 这类没有写入权限的目录。
3. 在“下载”页安装需要的游戏版本和加载器。
4. 在“设置 > 启动设置”检查游戏目录、Java 和内存设置。
5. 回到“启动”页，选择账号后开始游戏。

## 数据位置

NeoRF 是便携式启动器，所有数据都位于 `NeoRF.exe` 所在目录：

```text
NeoRF.exe
NeoRF/         设置、账号、日志、更新文件和运行时缓存
.minecraft/    游戏目录
```

移动启动器时，把整个文件夹一起移动，配置和游戏数据会跟着走。

## 更新

启动器会在启动时检查 GitHub Releases。发现新版本后，可以在“设置 > 关于”中下载更新；安装完成后重新启动 NeoRF 即可使用新版本。

## 隐私

NeoRF 不包含遥测或广告，详细说明见 [隐私政策](docs/PRIVACY.md)。

## 反馈

遇到问题或有功能建议，欢迎在 [GitHub Issues](https://github.com/NeoRF-Studio/NeoRF-Launcher/issues) 中反馈。

## 许可证

本项目使用 MIT 许可证，详见 [LICENSE](LICENSE)。

Minecraft 是 Mojang Studios 的商标。NeoRF 与 Mojang 或 Microsoft 没有关联。
