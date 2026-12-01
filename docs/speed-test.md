# Speed Test 数据来源

「Speed Test」在点击「开始测速」之后才会联网。打开工具本身不会发起请求。测速在后台线程进行，界面可继续操作，也可以中途停止。结果只供参考，不是运营商或监管机构的认证测速。

可选两个来源：

## Fast.com（Netflix）

使用 [Fast.com](https://fast.com/) 页面自己走的接口，**不是** Netflix 公开的官方 API，改版后可能失效。

流程（与公开的 `app-*.js` 一致）：

1. 获取 `https://fast.com/`，读取 `app-*.js` 脚本地址。
2. 从脚本里取出嵌入的 `token`（随前端发布变化，运行时提取，不把 token 写死在仓库里当作唯一来源）。
3. 请求 `https://api.fast.com/netflix/speedtest/v2?https=true&token=…&urlCount=5` 得到附近 CDN 目标。
4. 按官方页面的规则把目标里的 `/speedtest` 改成 `/speedtest/range/`，然后：
   - 延迟：向 `/range/0-0` 发送 0 字节 POST
   - 下载：GET `/range/0-26214400`（多连接，约 8 秒）
   - 上传：向同一 range 地址 POST 数据（多连接，约 8 秒）

部分地区该接口会返回 HTTP 403 和正文 `Not Available`。界面会原样说明，而不会假装测到了速度。

## 全球网测（中国信通院 / CAICT，非官方接口）

「全球网测」是中国信息通信研究院（CAICT）的官方 App（Android 包名 `com.cnspeedtest.globalspeed`，曾用名泰尔测速；iOS App Store id 1668623776）。官方材料只介绍这款面向用户的测速应用，**没有发现**面向第三方的公开集成 API（查阅过 CAICT 官网相关介绍、隐私政策与应用商店说明）。

按用户要求，本工具接入的是已经公开的**社区还原协议**，主要依据：

- [yssite/qqwc-pc](https://github.com/yssite/qqwc-pc) 的《全球网测 4.4.8 协议规格》以及其公开的 Rust 客户端
- 与之相符的社区实现说明（会话、下行、上行路径）

**没有**使用需伪造真实 IMEI、或把私有协议凭空编造出来的做法；设备标识按官方 App 4.4.x 的格式生成合成 ID：`TS` + 16 位大写十六进制，保存在 `~/.local/share/devtools/speed-device.json`，不会从本机采集真实 IMEI。

流程：

1. 尽量识别出口 IP / 省市 / 运营商，请求  
   `https://dlcv2.cnspeedtest.cn:8443/dataServer/mobilematch_many.php` 匹配节点，并优先同运营商、再按 TCP 握手延迟排序。
2. 匹配失败时，仅使用协议文档里出现过的少量备用节点（不把完整节点表放进仓库）。
3. 在节点上建立会话：`GET /speed/dovalid?…&token=…`（token 算法见上述规格）。
4. 下行：`GET /speed/File(1G).dl?r=…&key=…`（默认 8 连接，2 秒预热 + 约 8 秒统计）。
5. 上行：`POST /speed/doAnalsLoad.do`（multipart，默认 4 连接）。
6. 结束会话：`POST /speed/dovalid?key=…`。

本客户端**不会**调用结果上报接口（如 `upload_data_std.php`、`resultEvaluation.php`），与 qqwc-pc「不上报测速结果」的做法一致。

这不是官方开放接口。官方 App 一旦改协议，这里可能会失败；界面会标明「全球网测（非官方接口）」。

社区里另有一些项目通过第三方中转 API（例如 taierspeed-cli 默认的 `speed.qwq.vc`）测速，那不是官方接口，本工具也没有使用。

## 测试

单元测试覆盖 Fast.com 的脚本 / token / API URL / 目标列表解析和 range URL 改写，以及全球网测的合成设备标识、token、会话与匹配 URL、JSON / chunked 会话响应解析。默认测试套件不会访问 Fast.com 或信通院的实网接口。
