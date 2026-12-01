# GeoIP / GeoSite 数据文件

「GeoIP / GeoSite」工具在本地对照 V2Ray / Xray 的 `geoip.dat` 与 `geosite.dat`，查询 IP 或域名属于哪些地区或分类。匹配过程完全离线。安装包不附带这些较大的 `.dat` 文件，需要你指定目录，或在工具里从 GitHub 同步。

## 默认目录

默认数据目录是：

```
~/.local/share/devtools
```

工具会在该目录下寻找：

- `geoip.dat`
- `geosite.dat`

目录可以在工具页面改成任意路径；设置保存在 `~/.local/share/devtools/geo-settings.json`（只记目录、来源和镜像，不记查询内容）。

若文件缺失，页面会提示你选择目录或点击「同步数据」，不会崩溃。

## 内置来源（官方 Release 地址）

同步时按你选择的来源下载最新正式文件（`releases/latest/download`）：

**Loyalsoldier**（[v2ray-rules-dat](https://github.com/Loyalsoldier/v2ray-rules-dat)）

- https://github.com/Loyalsoldier/v2ray-rules-dat/releases/latest/download/geoip.dat
- https://github.com/Loyalsoldier/v2ray-rules-dat/releases/latest/download/geosite.dat

**v2fly**

- https://github.com/v2fly/geoip/releases/latest/download/geoip.dat
- https://github.com/v2fly/domain-list-community/releases/latest/download/dlc.dat  
  （官方发布名是 `dlc.dat`，同步后保存为本地的 `geosite.dat`，与 v2fly 安装脚本一致。）

## GitHub 镜像

同步走的是「镜像前缀 + 完整 GitHub URL」。内置选项：

- 直连 GitHub（无前缀）
- `https://gh-proxy.org`
- `https://gh-proxy.com`
- `https://ghfast.top`
- `https://ghproxy.net`
- 自定义前缀

示例：选择 `https://gh-proxy.org` 后，实际请求为

```
https://gh-proxy.org/https://github.com/Loyalsoldier/v2ray-rules-dat/releases/latest/download/geoip.dat
```

打开工具本身不会发起网络请求；只有点击「同步数据」时才会下载。
