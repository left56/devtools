# 网络 / 图形工具：实现档案与恢复说明

- 归档日期：2026-12-01（对齐远程后补写；同日把 Speed Test 重新挂回目录）
- 当前主线：`main` @ Rune UI（曾对齐 `origin/main` `231d6eb`）
- 本地 GPUI tip（历史备份）：`447dd3c`（仍可通过分支 `pr-1`、`origin/feat/m2-tools` 找回）
- 关键结论：下面列出的工具**纯逻辑没有丢**。`reset --hard` 丢掉的是无关历史里的 GPUI 壳；远程公开树在 orphan 根提交时已经带上了同一批 `devtools-tools` 源文件。

## 0. 「代码是不是已经都丢了？」

不是。

对下列文件，当前工作树与备份 tip `447dd3c` 做过逐文件比对（`git diff 447dd3c -- <path>`）：

| 路径 | 与 `447dd3c` |
| --- | --- |
| `crates/devtools-tools/src/http_request.rs` | 相同 |
| `crates/devtools-tools/src/dns_lookup.rs` | 相同 |
| `crates/devtools-tools/src/ip_location.rs` | 相同（含四源回退） |
| `crates/devtools-tools/src/network_info.rs` | 相同 |
| `crates/devtools-tools/src/speed_test.rs` | 逻辑相同；现已改回 `Ready` 并进目录 |
| `crates/devtools-tools/src/whois_tool.rs` | 相同 |
| `crates/devtools-tools/src/page_fetch.rs` | 相同 |
| `crates/devtools-tools/src/base64_image.rs` | 仅摘要文案（远程已写「拖拽」） |
| `crates/devtools-tools/src/color_palettes.rs` | 仅摘要文案（远程已写「色盘点选」） |
| `crates/devtools-tools/src/ruler_tool.rs` | 相同 |
| `crates/devtools-tools/src/svg_edit.rs` | 相同 |
| `crates/devtools-tools/src/tailwind_colors.rs` | 相同 |
| `crates/devtools-tools/src/qr_tool.rs` / `wifi_qr.rs` | 相同 |

真正随 GPUI 线一起不在当前树里的，是当时的 GPUI UI 文件（例如旧 `network_workbench.rs`、旧侧栏 chrome）。Rune 侧等价接线已在：

- 网络台：`crates/devtools/src/tools/network.rs`
- 批处理/图形：`crates/devtools/src/tools/batch.rs` + `dispatch.rs`
- 路由：`crates/devtools/src/tools/mod.rs`（`is_network_tool` → network view）

## 1. 恢复状态（按你点名的几项）

| 能力 | 状态 | 说明 |
| --- | --- | --- |
| HTTP Client | **已在** | 目录 + Rune 网络台；打开不发请求，点「运行」 |
| DNS Lookup | **已在** | 同上；系统解析器 A/AAAA |
| 网络工具集（IP / 网卡 / Whois / 抓取页面） | **已在** | 均在 catalog + `network.rs` |
| 图形工具集 | **已在** | Graphics 分类；走 Batch 台 |
| IP 多源回退 | **已在** | `ip.sb → ipwho.is → ipapi.is → ifconfig.cc` |
| Speed Test | **已补回** | 曾被标 `LogicOnly` 且不进 catalog；现改 `Ready`、进目录、挂网络台 |

不需要从 `447dd3c` cherry-pick 整段 tools 代码来「救回」算法；缺的只有 Speed Test 的产品露出，已在本轮补上。

## 2. 分层约定（现在还有效）

```
devtools-core     ToolMeta / ids / Category / NetworkUse / Availability
devtools-tools    纯函数：输入 → 结果行；禁止窗口工具包类型
devtools (Rune)   工作台：编辑、粘贴、运行、展示；不在 UI 里重写算法
```

联网策略：

- `NetworkUse::Offline`：永不请求外网
- `NetworkUse::Explicit`：打开工具不联网；用户点「运行」才请求
- 响应体 / URL **不得**写入 prefs（历史 GPUI 线已定；Rune 网络台同样只在内存 `NetworkState`）

## 3. 网络工具实现细目

### 3.1 HTTP Client — `http-request`

- 文件：`crates/devtools-tools/src/http_request.rs`
- Meta：name `HTTP Client`，`Category::Web`，`Explicit`，`Ready`
- API：
  - `Method::{Get,Post,Put,Delete,Patch,Head}`
  - `prepare(method, url, headers_text, body) -> PreparedRequest`
  - `execute(&PreparedRequest) -> HttpResponse`
- Headers：`Key: Value` 逐行；无 `:` 报错
- UI：`network.rs` 提供方法 chip、URL、请求头/Body 双栏、结果行列表

### 3.2 DNS Lookup — `dns-lookup`

- 文件：`dns_lookup.rs`
- `prepare_name` 只做校验；`lookup(name, RecordKind::Address)` 才解析
- 当前仅 A/AAAA（系统 resolver）
- UI：单行主机名 + 运行

### 3.3 IP Location — `ip-location`（多源回退）

- 文件：`ip_location.rs`
- 空输入 = 查调用方公网 IP
- 非空 = 校验 `IpAddr` 后查询
- Provider 顺序与 URL：

| 顺序 | Provider | 有 IP | 无 IP（自查） |
| --- | --- | --- | --- |
| 1 | ip.sb | `https://api.ip.sb/geoip/{ip}` | `https://api.ip.sb/geoip` |
| 2 | ipwho.is | `https://ipwho.is/{ip}` | `https://ipwho.is/` |
| 3 | ipapi.is | `https://api.ipapi.is?q={ip}` | `https://api.ipapi.is` |
| 4 | ifconfig.cc | `https://ifconfig.cc/json?ip={ip}` | `https://ifconfig.cc/json` |

- 成功结果追加一行 `来源 = <provider>`
- 全部失败时汇总 `· provider：error`
- 超时：10s；UA：`devtools/0.1 (Explicit run)`
- **未做**：离线 MMDB 地理库（仍属暂缓）

### 3.4 Network Information — `network-info`

- 文件：`network_info.rs`
- `collect(fetch_public: bool)`：本机信息始终采集；`true` 时再请求公网 IP
- 公网 IP：`https://checkip.amazonaws.com/`
- Linux：优先 `ip -br addr`，并读 `/etc/resolv.conf` 等
- UI：无主输入框；点运行即 `collect(true)`

### 3.5 Whois — `whois`

- 文件：`whois_tool.rs`
- 先查 `whois.iana.org`，再跟 referral；常见 TLD 有硬编码服务器（com/net/org/io/cn…）
- TCP 43；Explicit

### 3.6 抓取页面 — `page-fetch`

- 文件：`page_fetch.rs`
- 动机：替代原先 IndexNow 形态需求
- 仅 http/https；无 scheme 时补 `https://`
- 读取上限约 512 KiB；抽出状态、部分响应头、标题与正文预览

### 3.7 Speed Test — `speed-test`（本轮补回露出）

- 文件：`speed_test.rs`
- 实现一直在：Cloudflare `__down?bytes=0` 测延迟 + `bytes=1048576` 粗测下载 Mbps
- 历史上在 `447dd3c` 标成 `LogicOnly` 并从 catalog 拿掉（「后续可接全球测速」）
- **2026-12-01 补回**：
  1. `availability: Ready`
  2. `catalog()` 重新 `speed_test::meta()`
  3. `is_network_tool` 包含 `SPEED_TEST`
  4. `network.rs`：`speed_test::run()`；`needs_primary` 对测速为 false（无输入框）
  5. catalog 测试计数 `84 → 85`
- 仍未做：上传测速、多节点/全球调度

### 3.8 Rune 网络台接线清单

`crates/devtools/src/tools/network.rs` 的 `NetworkState::run`：

| tool id | 调用 |
| --- | --- |
| `http-request` | `http_request::prepare` + `execute` |
| `dns-lookup` | `dns_lookup::lookup(..., Address)` |
| `ip-location` | `ip_location::lookup` |
| `network-info` | `network_info::collect(true)` |
| `speed-test` | `speed_test::run` |
| `whois` | `whois_tool::lookup` |
| `page-fetch` | `page_fetch::fetch` |

`is_network_tool`（`devtools-tools/src/lib.rs`）决定侧栏选中后走哪张工作台。

## 4. 图形工具实现细目

分类：`Category::Graphics`（`category.rs` 标签「图形」）。

| id | 模块 | 行为 | UI 路径 |
| --- | --- | --- | --- |
| `base64-image` | `base64_image.rs` | 路径↔Base64/data URL；6MiB 上限；编/解码 mode | Batch + mode chips |
| `color-palettes` | `color_palettes.rs` | 种子色→互补/类似/三元组/单色阶 | Batch |
| `ruler` | `ruler_tool.rs` | 单位换算（**不是**屏幕叠加尺） | Batch |
| `svg-edit` | `svg_edit.rs` | beautify / minify；要求含 `<svg>` | Batch + mode chips |
| `tailwind-colors` | `tailwind_colors.rs` | Tailwind 色板查询 | Batch |
| `qr-code` / `wifi-qr` | `qr_tool.rs` / `wifi_qr.rs` | QR / Wi-Fi QR（SVG 输出） | Batch |
| `svg-placeholder` | `svg_placeholder.rs` | 占位 SVG | Batch |

同批周边增强（非 Graphics 分类但同一次功能波次）：

- Color Inspector：HSV / CMYK（`color_tool.rs`）
- Hasher：Keccak-256、SHA3-512、HEX（`hash.rs`）

暂缓（文档化，未实现）：

- 屏幕叠加尺
- 完整 SVG path 编辑器 / GPU 画布
- 相机 / 系统选图器（Base64 Image 现靠路径/拖拽/data URL）

## 5. 历史提交索引（本地 GPUI 线，便于对照）

这些提交在无关历史上，**不必**再 merge；只作设计溯源：

```
2eb41b0  M5 Explicit HTTP/DNS + NetworkWorkbench 初版
aa2bc5b  轻量实时跑；HTTP/DNS 仍显式运行
e4691a2  去掉网络黄标 / banner
a5b382e  QR / Wi-Fi QR / SVG placeholder 等
4f7f16d  GPUI 下 SVG 图像预览
7185ca3  去掉 QR ASCII 网格
cde835c  DevUtils/DevKnife 网络+图形集（含 Speed Test 初版、IP 初版）
447dd3c  IP 四源回退；Speed Test 下架；page-fetch；侧栏 chrome
```

公开远程线在 orphan 根 `7f65dd8`（v0.1.0 public tree）之后继续演进到 Rune；tools 源文件被带进公开树，因此对齐 `origin/main` 后算法仍在。

## 6. 若还要「从备份再挖」时怎么做

备份 tip 仍在对象库：

```bash
git show 447dd3c:crates/devtools-tools/src/ip_location.rs
git log --oneline 447dd3c -20
git switch -c recover/gpui-ui 447dd3c   # 仅当需要对照旧 GPUI UI
```

优先对照的是 UI 体验差异，而不是再复制一份 tools 模块。

## 7. 验证建议

```bash
cargo test -p devtools-tools builtin_catalog_is_unique_and_ready
cargo test -p devtools-tools --lib
# 手工：侧栏「网络」里应能看到 HTTP Client / DNS / IP Location /
# Network Information / Speed Test / Whois / 抓取页面；Speed Test 无输入，点运行出延迟与 Mbps
```
