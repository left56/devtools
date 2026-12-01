# Rune UI 预览（`feat/rune-ui`）

这是一个可见的界面试验，**不是**完整迁移，也未达到与 GPUI 壳的工具对等。

`devtools-core` 与 `devtools-tools` 的逻辑未改。重写的是 `crates/devtools`（原 GPUI 壳）。

## 怎么跑

Linux 上需要在构建时安装 `libxkbcommon-dev` 和 `libwayland-dev`（以及已有的 Vulkan / 软件光栅依赖）。然后：

```bash
cargo test -p devtools-core -p devtools-tools --all-targets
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

本机预览截图放在 `/workspace/devtools-rune-preview/`（不进 git）。

## 已迁移 / 未迁移

已用 Rune / rune-kit 做出可操作界面（布局按 21st.dev / IT-Tools 一类工具箱收过一轮）：

- 窗口壳：窄分类轨 + 可搜索工具列表 + 工作台；收藏 / 最近 / 折叠仍在。未迁移工具不再用「预览」徽章。侧栏底部可切换明暗（仍尊重 `DEVTOOLS_FORCE_THEME` 与系统外观）。命令面板（`Cmd/Ctrl+K`）以搜索为首，顶栏是紧凑搜索入口而不是大按钮
- Color Inspector：紧凑色盘、实时色块 + 可编辑值与 HEX/RGB/HSL 切换，各格式右对齐标签 + 行内复制
- JSON：格式化 / 树视图并排输入-结果；输出与树带语法着色，长行换行
- Base64 与数据格式：同样的标题 + 选项条 + 并排输入 / 结果模板（窄宽时自动上下堆叠）

其余已注册工具仍出现在侧栏里，但打开后是占位页，并标明「尚未迁移」。不要把这一支当成全部约 80 个工具已经迁完。

剪贴板：只有点「粘贴」或 `Cmd/Ctrl+Shift+V` 才会读一次，没有后台监听。复制结果保留原文换行。

## Rune 钉选

界面依赖 [anomalyco/rune](https://github.com/anomalyco/rune) 的 `dev` 分支提交：

`e3e98b7d72e963ada34c47f5640b8115ba0d5866`

工作区根 `Cargo.toml` 里的 `[patch.crates-io]` 与该修订的 Rune 根清单一致。升级时要同时改 `rune`、`rune-kit` 和全部 patch 的 `rev`。

## 尚未做 / 已知限制

- 日志查看器虚拟滚动、多文件拖入、SVG 预览没有迁
- 打包脚本、Release 产物、CI 桌面验收仍按 GPUI 的 `main` / v0.2.0 来理解
- Rune 仍是预发布，接口会变
- Windows / macOS 未在这台 Linux 主机上验收
- 无 Vulkan 时 Rune 可回退到 CPU 绘制；离屏 `--snap` 已在本机用 lavapipe 跑通
