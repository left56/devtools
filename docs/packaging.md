# 各平台安装包（GitHub Actions）

仓库用 GitHub Actions 在 **Linux** 与 **Windows** 上编译 Rune 产品界面，并上传可下载的安装包。**GitHub CI 不再打包 macOS**（`macos-15` / intel 回退 job 已去掉）；macOS `.app` zip / unsigned `.dmg` 请在本机用 `script/package-macos.sh` 构建。Windows zip 已纳入常规打包（仍未真机验收，暂无 MSI）。当前发布是 [v0.3.0](https://github.com/left56/devtools/releases/tag/v0.3.0)。

工作流 YAML 在 **`.github/workflows/`**（`ci.yml`、`package.yml`）。`ci/workflows/` 下保留同名副本，便于本地对照；以 `.github/workflows/` 为准。

## 怎么触发

| 触发 | 效果 |
| --- | --- |
| **Push** 到 `main` 或 `feat/m2-tools` | 跑 `CI`（测+clippy）与 `Package`（打安装包），产物在 Actions → Artifacts |
| **Pull Request** | 同上；在 PR 的 Checks 里打开对应 run → Artifacts |
| **打 tag** `v*`（例如 `v0.3.0`） | `Package` 额外创建 **GitHub Release**，附件为 CI 产出的 Linux（以及若构建成功的 Windows）包 + `SHA256SUMS.txt`；不含 macOS |
| **Actions → Package → Run workflow** | 手动重打当前分支 |

示例打 tag：

```bash
git tag v0.3.0
git push origin v0.3.0
```

版本号来自根 `Cargo.toml` 的 `workspace.package.version`（打包脚本读取）；tag 名建议与之对齐。

工作区版本现为 **0.3.0**。当前 GitHub Release 是 [v0.3.0](https://github.com/left56/devtools/releases/tag/v0.3.0)（此前 [v0.2.0](https://github.com/left56/devtools/releases/tag/v0.2.0)、[v0.1.0](https://github.com/left56/devtools/releases/tag/v0.1.0)）。

## 产物矩阵

| 平台 | Runner | 产物 | 说明 |
| --- | --- | --- | --- |
| Linux x86_64 | `ubuntu-22.04` | `devtools-<ver>-linux-x86_64.tar.gz`、`devtools_<ver>_amd64.deb` | Rune UI；deb 含 `devtools.desktop` + hicolor 图标；构建需 libxkbcommon / libwayland / fontconfig / vulkan 等，运行时也需对应库 |
| macOS Apple Silicon | —（**不在 GitHub CI 打包**） | 本机：`devtools-<ver>-macos-aarch64.zip`（内含带 `AppIcon.icns` 的 `Devtools.app`）、同名 **unsigned** `.dmg` | 用下方本地命令在 macOS 上构建；未签名 / 未公证，Gatekeeper 会提示；清除隔离见 README。[v0.3.0](https://github.com/left56/devtools/releases/tag/v0.3.0) 仍附带此前 CI 打出的 macOS 包 |
| macOS Intel | —（**不在 GitHub CI 打包**） | — | 暂缓；与 Apple Silicon 一样如需打包请在本机构建 |
| Windows x86_64 | `windows-latest` | `devtools-<ver>-windows-x86_64.zip`（`devtools.exe`） | 构建失败会使 Package 工作流变红，但不阻断 tag Release（Release 只要求 Linux 成功；Windows 产物若在则一并附上）。暂无 MSI |

未做：**AppImage**（可用 tar.gz / deb）、**已签名 DMG / notarization**、**WiX MSI**。需要时再加 secrets 与打包步骤。

## 应用图标

图标源文件在 `assets/icon/`：

| 文件 | 用途 |
| --- | --- |
| `devtools-master.jpg` | 设计原稿 |
| `devtools-1024.png` | 规范 1024×1024（透明圆角外） |
| `devtools.svg` | 可编辑矢量近似（打包以 PNG/ICNS 为准） |
| `devtools-{16,32,64,128,256,512,1024}.png` | 常用尺寸；Linux `.deb` / tar 用 256 |
| `AppIcon.iconset/` | macOS `iconutil` 输入 |
| `AppIcon.icns` | 打进 `Devtools.app/Contents/Resources/` |

`script/package-macos.sh` 写入 `CFBundleIconFile=AppIcon`。若缺少 `.icns` 且本机有 `iconutil`，会从 `.iconset` 现场生成。重做图标：改 `devtools-1024.png` 后跑 `bash script/build-app-icon.sh`。

## 本地等价命令

```bash
# Linux
cargo build --release -p devtools
VERSION=0.3.0 bash script/package-linux.sh

# macOS（本机通常需先装 Metal：xcodebuild -downloadComponent MetalToolchain）
cargo build --release -p devtools --target aarch64-apple-darwin
VERSION=0.3.0 TARGET=aarch64-apple-darwin ARCH_LABEL=aarch64 bash script/package-macos.sh

# Windows (PowerShell)
cargo build --release -p devtools
powershell -ExecutionPolicy Bypass -File script/package-windows.ps1
```

### 若需重新推送 workflow 文件

GitHub 要求推送 `.github/workflows/**` 的 token 带 **`workflow` scope**。可用：

```bash
bash script/enable-github-actions.sh
git add .github/workflows
git commit -m "ci: enable GitHub Actions workflows"
git push   # 需 workflow scope
```
