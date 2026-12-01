# Rune UI（`feat/rune-ui`）

本分支把产品界面从 GPUI 换成 [Rune](https://github.com/anomalyco/rune)。`devtools-core` 与 `devtools-tools` 的算法未改；重写的是 `crates/devtools`。

目录中已注册的工具都有可操作的工作台，不再是占位页。正式安装包仍以 `main` 上已发布的 [v0.2.0](https://github.com/left56/devtools/releases/tag/v0.2.0)（GPUI）为准，直到本分支合入并按 [docs/packaging.md](packaging.md) 打出新 tag。

## 怎么跑

Linux 构建需要 `libxkbcommon-dev` 和 `libwayland-dev`（以及 Vulkan / 软件光栅依赖）。然后：

```bash
cargo test -p devtools-core -p devtools-tools -p devtools --all-targets
cargo run -p devtools
```

主题跟随系统外观。截图或在无桌面会话里强制主题：

```bash
DEVTOOLS_FORCE_THEME=dark cargo run -p devtools
DEVTOOLS_FORCE_THEME=light cargo run -p devtools
```

无窗口时可让 Rune 离屏出图（无需 `DISPLAY`）：

```bash
cargo run -p devtools -- --snap /tmp/devtools.png --scene dark-color --settle
cargo run -p devtools -- --list-scenes
```

本机截图放在 `/workspace/devtools-rune-preview/`（不进 git）。

## 界面

按原生桌面工具密度布局，不是网页工具箱模板：

- 窗口壳：单一侧栏（过滤、收藏 / 最近、分类小标题、折叠 `Cmd/Ctrl+B`）。顶栏只有工具名、状态和收藏，没有搜索框或 Ctrl+K 提示；命令面板仍用 `Cmd/Ctrl+K` 打开。侧栏底部可切换明暗（仍尊重 `DEVTOOLS_FORCE_THEME` 与系统外观）
- Color Inspector：紧凑色盘、实时色块 + 可编辑值与 HEX/RGB/HSL 切换，各格式右对齐标签 + 行内复制
- JSON：格式化 / 树视图并排输入-结果；输出与树带语法着色，长行换行
- 其余目录工具走共享工作台（批量转换、生成、检查器、网络、日志），选项条贴着编辑器。JSON 与 Color（以及已有的 Base64 / 数据格式页）仍用定制布局
- 文件拖放：日志查看器添加来源并扫描；Base64 File / Image 放入路径；其他工具尝试读入文本
- 日志查看器：多文件、过滤 / 正则、级别芯片、滚动结果列表（扫描层已截断到上限；壳内用滚动列表而不是独立虚拟列表控件）

剪贴板：只有点「粘贴」或 `Cmd/Ctrl+Shift+V` 才会读一次，没有后台监听。复制结果保留原文换行。联网工具打开时不会发请求，需显式「运行」。

## Rune 钉选

界面依赖 [anomalyco/rune](https://github.com/anomalyco/rune) 的 `dev` 分支提交：

`e3e98b7d72e963ada34c47f5640b8115ba0d5866`

工作区根 `Cargo.toml` 里的 `[patch.crates-io]` 与该修订的 Rune 根清单一致。升级时要同时改 `rune`、`rune-kit` 和全部 patch 的 `rev`。

## 已知限制

- SVG / QR 结果目前以标注行 + 原文展示，尚未做栅格预览（GPUI 壳里的 `svg_preview` 未对等迁入）
- 取色吸管、ColorPicker 色相条与色盘拆行等 Rune 控件限制仍在
- Rune 仍是预发布，接口会变
- Windows / macOS 未在这台 Linux 主机上验收；官方多平台安装包仍需按现有 `package.yml` 在 CI 上构建
- 无 Vulkan 时 Rune 可回退到 CPU 绘制；离屏 `--snap` 已在本机用 lavapipe 跑通
