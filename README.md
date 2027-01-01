# NeoRF

NeoRF 是一个开源、便携的 Windows Minecraft: Java Edition 启动器，把版本安装、账号管理、资源下载、实例管理和游戏启动集中在一个界面中。

![NeoRF 启动页](docs/images/home.png)

## 项目简介

NeoRF 让你可以在同一个地方完成 Minecraft 的安装和日常管理：

- 安装游戏版本与加载器。
- 管理多个账号并快速切换。
- 搜索和下载 Mod、整合包、光影与资源包。
- 管理多个实例并查看运行日志。
- 通过 GitHub Releases 检查更新。

启动器采用便携式数据布局，不需要安装，配置和游戏数据都保存在 `NeoRF.exe` 所在目录。

## 主要功能

- 支持正式版、预览版、远古版和愚人节版。
- 支持原版以及 Fabric、Legacy Fabric、Quilt、Forge、NeoForge。
- 支持微软账号、离线账号和第三方认证账号。
- 支持 Mod、整合包、光影和资源包。
- 支持实例选择、编辑、修复、删除和磁盘占用统计。
- 支持查看日志、分析崩溃和预览启动命令。
- 启动时自动检查更新，也可以在“设置 > 关于”中手动检查。

## 开始使用

### 系统要求

- Windows x64。
- 安装游戏、加载器和资源时需要网络连接。

### 下载与安装

1. 前往 [GitHub Releases](https://github.com/NeoRF-Studio/NeoRF-Launcher/releases) 下载最新的 `NeoRF.exe`。
2. 将 `NeoRF.exe` 放在有写入权限的文件夹中，例如桌面或非系统盘目录，然后直接运行。

NeoRF 不需要安装程序，也不会写入注册表。启动器会在程序所在位置保存配置和游戏数据，因此不建议放进 `Program Files` 这类没有写入权限的目录。

### 使用步骤

1. 打开“下载”页，选择需要的游戏版本和加载器进行安装。
2. 打开“设置 > 启动设置”，根据需要调整游戏目录、Java 和内存设置。
3. 返回“启动”页，选择账号和实例，点击启动按钮开始游戏。

## 数据位置

所有数据都位于 `NeoRF.exe` 所在目录：

```text
NeoRF.exe
NeoRF/         设置、账号、日志、更新文件和运行时缓存
.minecraft/    游戏目录
```

移动启动器时，把整个文件夹一起移动，配置和游戏数据会跟着走。

## 更新

启动器启动时会检查 GitHub Releases。发现新版本后，可以在“设置 > 关于”中下载更新，安装完成后重新启动 NeoRF 即可使用新版本。

## 数据与隐私

NeoRF 不包含遥测或广告。网络请求仅用于账号登录、获取版本和资源信息、下载内容以及检查更新。详细说明见 [隐私政策](docs/PRIVACY.md)。

## 获取帮助

遇到问题或有功能建议，请通过 [GitHub Issues](https://github.com/NeoRF-Studio/NeoRF-Launcher/issues) 反馈。

## 参与贡献

NeoRF 由 NeoRF Studio 维护。欢迎通过 Issues 反馈问题，也欢迎提交 Pull Request。

## 许可证

本项目使用 MIT 许可证，详见 [LICENSE](LICENSE)。

Minecraft 是 Mojang Studios 的商标。NeoRF 与 Mojang 或 Microsoft 没有关联。
