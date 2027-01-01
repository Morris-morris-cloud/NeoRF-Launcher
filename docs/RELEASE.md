# 发布与 SignPath 签名

## 已完成的部分

- 应用、Rust Core、引导程序和打包脚本都在同一个仓库中，`core/` 是启动器实际使用的自研后端，不能删除。
- `NeoRF.exe` 是单文件启动器。配置、账号、日志、更新文件、运行时缓存和 `.minecraft` 都放在 `NeoRF.exe` 所在目录。
- 游戏根目录固定为 `<NeoRF.exe 所在目录>/.minecraft`，设置页只显示，不允许手动改到其他位置。
- `关于` 页在网络可用时会在启动后自动检查一次 GitHub Releases，也可以手动点击“检查更新”。
- 更新包必须带有效的 SignPath Foundation Authenticode 签名，并且产品名必须是 `NeoRF`、产品版本必须等于发布版本，否则不会替换启动器。
- `.github/workflows/release.yml` 会在推送 `v*` 标签时构建、测试、提交签名、检查签名并创建 GitHub Release。
- `.github/signpath/artifact-configuration.xml` 是 SignPath 项目使用的 Artifact Configuration，用于限制只签名 `NeoRF.exe`，并要求产品名、文件版本、产品版本和公司名匹配。
- 仓库使用 MIT 许可证，`README.md`、`docs/PRIVACY.md` 和 `docs/CODE_SIGNING_POLICY.md` 已分别准备好。

## 你需要先完成的事情

### 1. 推送完整源码

公开仓库目前只有 `LICENSE`。需要把本地完整源码提交并推送到：

```powershell
git remote add origin https://github.com/NeoRF-Studio/NeoRF-Launcher.git
git add -u
git add core app bootstrap tools .cargo .github docs README.md LICENSE
git status --short
git commit -m "release: prepare public beta"
git fetch origin
git merge --allow-unrelated-histories origin/main -m "chore: connect public repository history"
git push -u origin main
```

如果本机已经配置过远程仓库，不要重复执行 `git remote add`。

提交前检查 `git status`。不要提交 `artifacts/`、`dist/`、`build/`、临时截图或不打算公开的个人图片。

当前 GitHub 上的 `main` 只有 `LICENSE`，本地历史和它没有共同祖先，所以需要先用 `--allow-unrelated-histories` 合并一次。合并后本地 `LICENSE` 与远程 `LICENSE` 内容相同，不会丢失文件。如果远程仓库后来增加了其他内容，先不要执行这条合并命令。

应该进入 GitHub 仓库的文件：

- `core/`、`app/`、`bootstrap/`、`tools/`、`.cargo/`、`.github/`、`docs/`
- `README.md`、`LICENSE`、`.gitignore`、`.gitattributes`
- 程序运行所需的图片、字体、图标和测试基准图

不要上传的内容：

- `dist/`、`build/`、`core/target/`、`app/build/`、`.dart_tool/`、`bootstrap/payload.bin`
- `.minecraft/`、`NeoRF/`、`settings.json`、`accounts.dat`、日志、缓存、更新临时文件
- `artifacts/`、`ShengDan0914.png` 等不准备公开的开发产物或个人图片
- `app/test/failures/`，这是 Flutter 基准对比失败时生成的旧截图
- 任何 API Token、私钥、证书密码、`.env`

`dist/NeoRF.exe` 不要在现在提交到源码仓库。它应该作为 GitHub Release 的下载资产上传。

### 2. 创建一个已发布版本

SignPath Foundation 要求项目已经以需要签名的形式发布过。先在本机运行：

```powershell
pwsh ./tools/NeoRFBuild.ps1
```

然后手动创建第一个公开测试版本，例如 `v0.1.0-rc.1`，把 `dist/NeoRF.exe` 作为资产上传。这个初始版本是未签名的，只用于公开项目和完善发布条件；自动更新的安装步骤会拒绝未签名文件。

### 3. 申请 SignPath Foundation

在 <https://signpath.org/apply> 提交申请。申请前确认：

- GitHub 仓库是公开的。
- 项目使用 OSI 认可的开源许可证。本仓库使用 MIT。
- 项目没有专有组件；请同时确认字体、图标、图片和其他第三方资源的许可证允许随项目一起再分发。
- README 中有面向用户的功能说明，代码签名政策和隐私政策分别位于 `docs/CODE_SIGNING_POLICY.md` 和 `docs/PRIVACY.md`。
- 提交 SignPath 申请前，需要在仓库首页或 Release 页面提供 Code signing policy 的入口链接。
- 项目有公开版本、持续维护记录和可复现的 GitHub Actions 构建。

SignPath Foundation 的入组审核只需要一次。审核通过后，每次发布仍需要人工批准签名请求，但这个批准人是你在项目中设置的 Approver，通常就是你自己，不需要每次等待 SignPath 员工审批。

### 4. 配置 SignPath 项目

在 SignPath 中完成：

1. 将 GitHub.com 作为 Trusted Build System 加入组织，并关联到 NeoRF 项目。
2. 安装 SignPath GitHub App，并授予它访问本仓库的权限。
3. 创建 Artifact Configuration，导入仓库中的 `.github/signpath/artifact-configuration.xml`，并设为默认配置。
4. 创建签名策略，例如 `release-signing`，启用 `Use approval process`，并在 Approvers 中选择你自己。如果先使用 SignPath 提供的测试签名策略，请记住测试证书可能不会通过应用内更新器的生产签名校验。
5. 记录 Organization ID、Project slug、Signing policy slug。

GitHub 仓库设置中配置：

| 名称 | 类型 | 内容 |
| --- | --- | --- |
| `SIGNPATH_API_TOKEN` | Secret | SignPath 中具有提交签名请求权限的 API Token |
| `SIGNPATH_ORGANIZATION_ID` | Variable | SignPath Organization ID |
| `SIGNPATH_PROJECT_SLUG` | Variable | SignPath Project slug |
| `SIGNPATH_SIGNING_POLICY_SLUG` | Variable | SignPath Signing policy slug |

不要把 API Token 写进仓库或聊天记录。缺少任意一项时，发布工作流会在提交签名前停止。

## 发布新版本

同时修改两个版本号：

- `app/pubspec.yaml` 中的 `version`
- `app/lib/neorf_release.dart` 中的 `neorfVersion`

两者不一致，或者标签不是 `v<version>` 时，发布工作流会直接失败。

然后提交并推送标签：

```powershell
git tag v0.1.0-rc.2
git push origin v0.1.0-rc.2
```

工作流会依次：

1. 在 GitHub 托管的 Windows Runner 上构建 Rust Core、Flutter 应用、单文件 `NeoRF.exe`。
2. 运行静态分析和 Flutter 测试。
3. 上传未签名的 `NeoRF.exe` 作为 GitHub Actions artifact。
4. 通过 `signpath/github-action-submit-signing-request@v3` 提交签名请求。
5. 等待你在 SignPath 中人工批准。
6. 下载签名后的 `NeoRF.exe`，检查签名者必须是 `SignPath Foundation`，产品名必须是 `NeoRF`，产品版本和文件版本必须匹配发布标签。
7. 创建 GitHub Release，并上传唯一的更新资产 `NeoRF.exe`。

SignPath 签名工作流最多等待 60 分钟。如果超时，需要重新提交签名请求。

## 测试自动更新

1. 从 GitHub Releases 安装一个旧的已签名版本。
2. 发布一个版本号更高的已签名版本。
3. 启动旧版本，等待启动检查，或进入“设置 > 关于”点击“检查更新”。
4. 检出到新版本后，按钮变为“更新到 <版本号>”。
5. 点击下载；下载完成并校验成功后，按钮变为“重启后生效”。
6. 关闭并重新打开 `NeoRF.exe`，确认“关于”显示新版本。
7. 确认 `NeoRF/`、`.minecraft/` 以及其中的数据没有丢失。

在 SignPath 生产证书批准之前，无法完成第 5 步之后的可信签名校验。不要为了提高测试便利而关闭签名校验。

## 本地验证

```powershell
pwsh ./tools/NeoRFBuild.ps1
Set-Location app
flutter analyze
flutter test
```

本地构建默认不签名。不要把本地未签名文件当作公开更新包发布。
