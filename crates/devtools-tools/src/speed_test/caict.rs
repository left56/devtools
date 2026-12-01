//! Community-reversed 全球网测 (CAICT / 原泰尔测速) client.
//!
//! Protocol taken from public community sources, primarily the yssite/qqwc-pc
//! “协议规格” document for official app `com.cnspeedtest.globalspeed` v4.4.8,
//! cross-checked with that project's public Rust client. There is no official
//! third-party API. This client:
//! - uses a synthetic `TS` + 16 hex device id (never a real IMEI from the machine)
//! - does not call result-upload / evaluation endpoints
//!
//! Flow: match nodes → TCP ping → GET /speed/dovalid (session) → GET File(1G).dl
//! → POST doAnalsLoad.do → POST /speed/dovalid?key= to end the session.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use md5::{Digest, Md5};

use super::{Phase, Progress, jitter_ms, median, throughput_mbps};
use crate::geo_check::default_data_dir;

pub const CONTROL_BASE: &str = "https://dlcv2.cnspeedtest.cn:8443";
pub const PKG: &str = "com.cnspeedtest.globalspeed";
pub const APP: &str = "globalspeed";
pub const MODEL: &str = "Android";
pub const TOKEN_SALT: &str = "12345555";
pub const DEFAULT_BANDWIDTH: u32 = 200;
pub const DOWN_THREADS: u32 = 8;
pub const UP_THREADS: u32 = 4;
pub const WARMUP_MS: u64 = 2_000;
pub const DURATION_MS: u64 = 8_000;
pub const UL_PATH: &str = "/speed/doAnalsLoad.do";
const UA_DL: &str = "Mozilla/5.0 (Windows NT 10.0; WOW64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/100.0.4896.60 Safari/537.36";
const UA_UL: &str = "Dalvik/1.6.0 (Linux; U; Android 4.2.2; GT-I9505 Build/JDQ39)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub hostid: String,
    pub hostip: String,
    pub hostname: String,
    pub pname: String,
    pub city: String,
    pub oper: String,
    pub port: u16,
}

impl Node {
    pub fn label(&self) -> String {
        let mut parts = Vec::new();
        if !self.hostname.is_empty() {
            parts.push(self.hostname.clone());
        }
        let loc = [self.pname.as_str(), self.city.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        // Avoid repeating "北京 北京".
        let loc = if loc.len() == 2 && loc[0] == loc[1] {
            loc[0].to_string()
        } else {
            loc.join(" ")
        };
        if !loc.is_empty() && !self.hostname.contains(&loc) {
            parts.push(loc);
        }
        if !self.oper.is_empty() && !self.hostname.contains(&self.oper) {
            parts.push(self.oper.clone());
        }
        if parts.is_empty() {
            format!("{}:{}", self.hostip, self.port)
        } else {
            format!("{} ({}:{})", parts.join(" · "), self.hostip, self.port)
        }
    }
}

/// Official app format: `"TS"` + 16 uppercase hex (short MD5 of a unique id).
pub fn synthetic_imei(seed: &str) -> String {
    let mut h = Md5::new();
    h.update(seed.as_bytes());
    let digest = h.finalize();
    let hex = digest
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<String>();
    format!("TS{}", &hex[..16])
}

pub fn load_or_create_device_id() -> String {
    load_or_create_device_id_in(&default_data_dir())
}

pub fn load_or_create_device_id_in(dir: &std::path::Path) -> String {
    let path = dir.join("speed-device.json");
    if let Ok(text) = std::fs::read_to_string(&path)
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(&text)
        && let Some(id) = v
            .get("caict_device_id")
            .and_then(|x| x.as_str())
            .filter(|s| is_synthetic_imei(s))
    {
        return id.to_string();
    }
    let id = synthetic_imei(&format!("devtools-{}-{}", std::process::id(), now_secs()));
    let _ = std::fs::create_dir_all(dir);
    let body = serde_json::json!({ "caict_device_id": id });
    let _ = std::fs::write(path, body.to_string());
    id
}

pub fn is_synthetic_imei(id: &str) -> bool {
    id.len() == 18 && id.starts_with("TS") && id[2..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn md5_hex(s: &str) -> String {
    let mut h = Md5::new();
    h.update(s.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// `token = md5( md5("model={model}&imei={imei}") + md5("stime={t}&band={bw}&rand=12345555") )`
pub fn session_token(model: &str, imei: &str, time: u64, bandwidth: u32) -> String {
    let b1 = format!("model={model}&imei={imei}");
    let b2 = format!("stime={time}&band={bandwidth}&rand={TOKEN_SALT}");
    md5_hex(&format!("{}{}", md5_hex(&b1), md5_hex(&b2)))
}

pub fn build_match_url(ip: &str, province: &str, city: &str, wifioper: &str, ipv6: bool) -> String {
    format!(
        "{CONTROL_BASE}/dataServer/mobilematch_many.php?ip={}&network=5&province={}&city={}&wifioper={}&mobileoperid=0&ipv6={}&model={MODEL}&pkg={PKG}",
        enc(ip),
        enc(province),
        enc(city),
        enc(wifioper),
        if ipv6 { 1 } else { 0 }
    )
}

pub fn build_session_path(imei: &str, time: u64, bandwidth: u32, token: &str) -> String {
    format!(
        "/speed/dovalid?key=&flag=true&bandwidth={bandwidth}&model={MODEL}&imei={imei}&time={time}&app={APP}&token={token}&pkg={PKG}"
    )
}

pub fn download_path(key: &str, time: u64) -> String {
    format!("/speed/File(1G).dl?r={time}&key={key}")
}

pub fn upload_path() -> &'static str {
    UL_PATH
}

pub fn parse_match_nodes(json: &str) -> Result<Vec<Node>, String> {
    let arr: Vec<serde_json::Value> =
        serde_json::from_str(json).map_err(|e| format!("节点匹配响应不是 JSON：{e}"))?;
    let mut out = Vec::new();
    for item in arr {
        let hostip = item
            .get("hostip")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if hostip.is_empty() {
            continue;
        }
        let port = item
            .get("port")
            .and_then(|v| {
                v.as_str()
                    .and_then(|s| s.parse().ok())
                    .or_else(|| v.as_u64().map(|n| n as u16))
            })
            .unwrap_or(65499);
        let hostname = item
            .get("hostname")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let oper = item
            .get("oper")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| infer_oper(&hostname));
        out.push(Node {
            hostid: item
                .get("hostid")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            hostip,
            hostname,
            pname: item
                .get("pname")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            city: item
                .get("city")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            oper,
            port,
        });
    }
    Ok(out)
}

fn infer_oper(name: &str) -> String {
    if name.contains("电信") {
        "电信".into()
    } else if name.contains("联通") || name.contains("网通") {
        "联通".into()
    } else if name.contains("移动") {
        "移动".into()
    } else if name.contains("教育") {
        "教育网".into()
    } else if name.contains("广电") {
        "广电网".into()
    } else {
        String::new()
    }
}

/// Parse a (possibly chunked) `/speed/dovalid` body.
/// `1-<uuid>` is success; `0…` / `2…` / `-1-` are failures.
pub fn parse_session_body(raw: &str) -> Result<String, String> {
    let mut body = raw.trim().to_string();
    if looks_chunked(&body) {
        body = dechunk(&body);
    }
    let body = body.trim();
    if body.len() > 2 && body.starts_with('1') && body.as_bytes().get(1) == Some(&b'-') {
        let key = body[2..].trim();
        if key.is_empty() {
            Err("会话响应缺少 key".into())
        } else {
            Ok(key.to_string())
        }
    } else if body.starts_with("-1") {
        Err("节点拒绝会话（参数或 token 校验失败，或该节点不可用）".into())
    } else if body.starts_with('2') {
        Err("测速节点忙，请稍后重试".into())
    } else if body.starts_with('0') {
        Err(format!("测速节点拒绝会话：{body}"))
    } else if body.is_empty() {
        Err("会话响应为空".into())
    } else {
        Err(format!("无法识别的会话响应：{body}"))
    }
}

fn looks_chunked(body: &str) -> bool {
    let first = body.split("\r\n").next().unwrap_or("");
    !first.is_empty()
        && first.len() <= 6
        && first.chars().all(|c| c.is_ascii_hexdigit())
        && body.contains("\r\n")
}

pub fn dechunk(body: &str) -> String {
    let bytes = body.as_bytes();
    let mut out = String::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let Some(rel) = body[i..].find("\r\n") else {
            break;
        };
        let line_end = i + rel;
        let size_txt = body[i..line_end].trim();
        let size = match usize::from_str_radix(size_txt.split(';').next().unwrap_or("0").trim(), 16)
        {
            Ok(v) => v,
            Err(_) => break,
        };
        if size == 0 {
            break;
        }
        let start = line_end + 2;
        let end = (start + size).min(bytes.len());
        out.push_str(&String::from_utf8_lossy(&bytes[start..end]));
        i = end + 2;
    }
    out
}

fn enc(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    for b in input.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn host_header(host: &str) -> String {
    if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_string()
    }
}

/// Last-resort nodes taken from the public protocol writeup (not a full dump).
pub fn fallback_nodes() -> Vec<Node> {
    vec![Node {
        hostid: "1".into(),
        hostip: "61.135.214.54".into(),
        hostname: "北京联通".into(),
        pname: "北京".into(),
        city: "北京".into(),
        oper: "联通".into(),
        port: 65499,
    }]
}

pub fn run(
    cancel: Arc<AtomicBool>,
    on_progress: &mut impl FnMut(Progress),
) -> Result<Progress, String> {
    let mut progress = Progress {
        source: Some(super::Source::Caict),
        phase: Some(Phase::Discover),
        status: "正在匹配全球网测节点…".into(),
        notes: vec![
            "使用社区还原的非官方协议，官方应用变更后可能失效。".into(),
            "不会向信通院上报测速结果。".into(),
        ],
        ..Progress::default()
    };
    on_progress(progress.clone());
    check(&cancel)?;

    let imei = load_or_create_device_id();
    let info = detect_exit();
    let mut nodes = match_nodes(&info)?;
    let mut used_fallback = false;
    if nodes.is_empty() {
        nodes = fallback_nodes()
            .into_iter()
            .filter(|n| info.oper.is_empty() || n.oper == info.oper)
            .collect();
        if nodes.is_empty() {
            nodes = fallback_nodes();
        }
        used_fallback = true;
    }
    if !info.oper.is_empty() {
        let mut same: Vec<_> = nodes
            .iter()
            .filter(|n| n.oper == info.oper || n.hostname.contains(&info.oper))
            .cloned()
            .collect();
        if !same.is_empty() {
            // Keep same-ISP first, then the rest as backup.
            let rest: Vec<_> = nodes
                .into_iter()
                .filter(|n| {
                    !same
                        .iter()
                        .any(|s| s.hostip == n.hostip && s.port == n.port)
                })
                .collect();
            same.extend(rest);
            nodes = same;
        }
    }
    let ranked = rank_by_rtt(&nodes, 6, &cancel);
    if ranked.is_empty() {
        return Err("没有可用的全球网测节点（匹配失败且备用节点不可达）".into());
    }
    if used_fallback {
        progress
            .notes
            .push("节点匹配接口未返回结果，已改用内置备用节点并探测延迟。".into());
    }
    if !info.summary().is_empty() {
        progress.notes.push(format!("出口：{}", info.summary()));
    }

    let mut last_err = String::from("无候选节点");
    let mut chosen: Option<(Node, String)> = None;
    for node in ranked.into_iter().take(3) {
        check(&cancel)?;
        progress.node_label = Some(node.label());
        progress.status = format!("正在与 {} 建立会话…", node.label());
        on_progress(progress.clone());
        match session_open(&node, &imei, Duration::from_secs(8)) {
            Ok(key) => {
                chosen = Some((node, key));
                break;
            }
            Err(e) => last_err = format!("{}：{e}", node.label()),
        }
    }
    let (node, key) = chosen.ok_or(last_err)?;
    progress.node_label = Some(node.label());

    progress.phase = Some(Phase::Latency);
    progress.status = "正在测量延迟…".into();
    on_progress(progress.clone());
    let ping = tcp_rtt(&node.hostip, node.port, 6, 1200);
    if !ping.is_empty() {
        progress.latency_ms = median(ping.clone());
        progress.jitter_ms = Some(jitter_ms(&ping));
    }

    progress.phase = Some(Phase::Download);
    progress.status = "正在测量下载…".into();
    on_progress(progress.clone());
    let down_path = download_path(&key, now_secs());
    let down = run_transfer(
        &node,
        &down_path,
        &key,
        false,
        DOWN_THREADS,
        &cancel,
        on_progress,
        &mut progress,
    )?;
    progress.download_mbps = Some(down);

    progress.phase = Some(Phase::Upload);
    progress.status = "正在测量上传…".into();
    on_progress(progress.clone());
    let up = run_transfer(
        &node,
        UL_PATH,
        &key,
        true,
        UP_THREADS,
        &cancel,
        on_progress,
        &mut progress,
    )?;
    progress.upload_mbps = Some(up);

    progress.phase = Some(Phase::Finishing);
    progress.status = "正在结束会话…".into();
    on_progress(progress.clone());
    session_close(&node, &key);
    progress.status = "测速完成".into();
    progress
        .notes
        .push("多连接传输（默认下行 8 / 上行 4），含 2 秒预热后统计约 8 秒。结果仅供参考。".into());
    Ok(progress)
}

fn check(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("已停止".into())
    } else {
        Ok(())
    }
}

struct ExitInfo {
    ip: String,
    province: String,
    city: String,
    oper: String,
}

impl ExitInfo {
    fn summary(&self) -> String {
        let mut p = Vec::new();
        if !self.ip.is_empty() {
            p.push(self.ip.clone());
        }
        if !self.province.is_empty() {
            p.push(self.province.clone());
        }
        if !self.city.is_empty() && self.city != self.province {
            p.push(self.city.clone());
        }
        if !self.oper.is_empty() {
            p.push(self.oper.clone());
        }
        p.join(" · ")
    }
}

fn detect_exit() -> ExitInfo {
    if let Some(info) = detect_ip_api() {
        return info;
    }
    if let Some(ip) = public_ip() {
        return ExitInfo {
            ip,
            province: String::new(),
            city: String::new(),
            oper: String::new(),
        };
    }
    ExitInfo {
        ip: String::new(),
        province: String::new(),
        city: String::new(),
        oper: String::new(),
    }
}

fn detect_ip_api() -> Option<ExitInfo> {
    let text = http_get("http://ip-api.com/json/?lang=zh-CN", 5)?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let ip = v
        .get("query")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    if ip.is_empty() {
        return None;
    }
    let isp = v.get("isp").and_then(|x| x.as_str()).unwrap_or("");
    Some(ExitInfo {
        ip,
        province: v
            .get("regionName")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        city: v
            .get("city")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        oper: infer_oper(isp),
    })
}

fn public_ip() -> Option<String> {
    for url in ["https://api.ipify.org", "https://ipv4.icanhazip.com"] {
        if let Some(t) = http_get(url, 4) {
            let t = t.trim().to_string();
            if t.split('.').count() == 4 {
                return Some(t);
            }
        }
    }
    None
}

fn http_get(url: &str, timeout_secs: u64) -> Option<String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(super::USER_AGENT)
        .build();
    agent
        .get(url)
        .call()
        .ok()
        .and_then(|r| r.into_string().ok())
}

fn match_nodes(info: &ExitInfo) -> Result<Vec<Node>, String> {
    let url = build_match_url(&info.ip, &info.province, &info.city, &info.oper, false);
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(12))
        .user_agent(super::USER_AGENT)
        .build();
    match agent.get(&url).call() {
        Ok(resp) => {
            let text = resp
                .into_string()
                .map_err(|e| format!("读取匹配结果失败：{e}"))?;
            parse_match_nodes(&text)
        }
        Err(ureq::Error::Status(code, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            Err(format!("节点匹配失败：HTTP {code} {}", body.trim()))
        }
        Err(_) => Ok(Vec::new()),
    }
}

fn rank_by_rtt(nodes: &[Node], take: usize, cancel: &AtomicBool) -> Vec<Node> {
    let mut scored: Vec<(f64, Node)> = nodes
        .iter()
        .take(take.max(1))
        .filter_map(|n| {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let samples = tcp_rtt(&n.hostip, n.port, 2, 1200);
            let rtt = median(samples).filter(|v| *v > 0.1).unwrap_or(9999.0);
            Some((rtt, n.clone()))
        })
        .collect();
    scored.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    scored
        .into_iter()
        .filter(|(rtt, _)| *rtt < 9999.0)
        .map(|(_, n)| n)
        .collect()
}

fn tcp_rtt(host: &str, port: u16, count: usize, timeout_ms: u64) -> Vec<f64> {
    let Ok(mut addrs) = (host, port).to_socket_addrs() else {
        return Vec::new();
    };
    let Some(addr) = addrs.next() else {
        return Vec::new();
    };
    let timeout = Duration::from_millis(timeout_ms);
    let mut samples = Vec::new();
    for _ in 0..count {
        let t0 = Instant::now();
        if TcpStream::connect_timeout(&addr, timeout).is_ok() {
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    samples
}

fn session_open(node: &Node, imei: &str, timeout: Duration) -> Result<String, String> {
    let t = now_secs();
    let token = session_token(MODEL, imei, t, DEFAULT_BANDWIDTH);
    let path = build_session_path(imei, t, DEFAULT_BANDWIDTH, &token);
    let raw = http_get_host(&node.hostip, node.port, &path, timeout)?;
    parse_session_body(&raw)
}

fn session_close(node: &Node, key: &str) {
    let Ok(mut addrs) = (node.hostip.as_str(), node.port).to_socket_addrs() else {
        return;
    };
    let Some(addr) = addrs.next() else {
        return;
    };
    if let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_secs(4)) {
        let req = format!(
            "POST /speed/dovalid?key={key} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
            host_header(&node.hostip),
            node.port
        );
        let _ = s.write_all(req.as_bytes());
        let _ = s.flush();
    }
}

fn http_get_host(host: &str, port: u16, path: &str, timeout: Duration) -> Result<String, String> {
    let addr = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("解析节点地址失败：{e}"))?
        .next()
        .ok_or_else(|| "节点没有可用地址".to_string())?;
    let mut s =
        TcpStream::connect_timeout(&addr, timeout).map_err(|e| format!("连接节点失败：{e}"))?;
    s.set_read_timeout(Some(timeout)).ok();
    s.set_write_timeout(Some(timeout)).ok();
    let req = format!(
        "GET {path} HTTP/1.1\r\nAccept: */*\r\nConnection: close\r\nUser-Agent: {UA_DL}\r\nHost: {}:{port}\r\n\r\n",
        host_header(host)
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 8192];
    loop {
        match s.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if buf.len() > 65_536 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let (head, body) = match text.find("\r\n\r\n") {
        Some(pos) => (&text[..pos], &text[pos + 4..]),
        None => ("", text.as_ref()),
    };
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
        || looks_chunked(body)
    {
        Ok(dechunk(body))
    } else {
        Ok(body.to_string())
    }
}

fn run_transfer(
    node: &Node,
    path: &str,
    key: &str,
    upload: bool,
    threads: u32,
    cancel: &AtomicBool,
    on_progress: &mut impl FnMut(Progress),
    progress: &mut Progress,
) -> Result<f64, String> {
    let bytes = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let mut handles = Vec::new();
    for _ in 0..threads.max(1) {
        let host = node.hostip.clone();
        let port = node.port;
        let path = path.to_string();
        let key = key.to_string();
        let b = bytes.clone();
        let st = stop.clone();
        handles.push(std::thread::spawn(move || {
            if upload {
                ul_worker(&host, port, &key, &b, &st);
            } else {
                dl_worker(&host, port, &path, &b, &st);
            }
        }));
    }

    let started = Instant::now();
    let mut hist: Vec<(f64, u64)> = Vec::new();
    let total_ms = WARMUP_MS + DURATION_MS;
    let mut rated = 0.0;
    loop {
        std::thread::sleep(Duration::from_millis(200));
        if cancel.load(Ordering::Relaxed) {
            stop.store(true, Ordering::Relaxed);
            for h in handles {
                let _ = h.join();
            }
            return Err("已停止".into());
        }
        let elapsed_s = started.elapsed().as_secs_f64();
        let elapsed_ms = (elapsed_s * 1000.0) as u64;
        let total = bytes.load(Ordering::Relaxed);
        hist.push((elapsed_s, total));
        let cutoff = elapsed_s - 1.0;
        let base = hist
            .iter()
            .rev()
            .find(|(t, _)| *t <= cutoff)
            .copied()
            .unwrap_or(hist[0]);
        let span = (elapsed_s - base.0).max(0.2);
        let speed = throughput_mbps(total.saturating_sub(base.1), span);
        if elapsed_ms > WARMUP_MS {
            rated = speed;
            if upload {
                progress.upload_mbps = Some(speed);
                progress.status = format!("正在上传… {speed:.2} Mbps");
            } else {
                progress.download_mbps = Some(speed);
                progress.status = format!("正在下载… {speed:.2} Mbps");
            }
            on_progress(progress.clone());
        }
        if elapsed_ms >= total_ms {
            stop.store(true, Ordering::Relaxed);
            break;
        }
    }
    for h in handles {
        let _ = h.join();
    }
    let elapsed_s = started.elapsed().as_secs_f64();
    // Average after warmup, using total bytes over the measured window.
    let warmup_s = WARMUP_MS as f64 / 1000.0;
    let base = hist
        .iter()
        .find(|(t, _)| *t >= warmup_s)
        .copied()
        .or_else(|| hist.first().copied());
    let avg = if let Some((t, b)) = base {
        throughput_mbps(
            bytes.load(Ordering::Relaxed).saturating_sub(b),
            (elapsed_s - t).max(0.2),
        )
    } else {
        rated
    };
    if bytes.load(Ordering::Relaxed) == 0 {
        Err(if upload {
            "上传未发出数据".into()
        } else {
            "下载未收到数据".into()
        })
    } else {
        Ok(avg)
    }
}

fn dl_worker(host: &str, port: u16, path: &str, bytes: &AtomicU64, stop: &AtomicBool) {
    let Ok(mut addrs) = (host, port).to_socket_addrs() else {
        return;
    };
    let Some(addr) = addrs.next() else {
        return;
    };
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_secs(4)) else {
        return;
    };
    s.set_read_timeout(Some(Duration::from_millis(1500))).ok();
    s.set_nodelay(true).ok();
    let req = format!(
        "GET {path} HTTP/1.1\r\nAccept: */*\r\nConnection: close\r\nUser-Agent: {UA_DL}\r\nHost: {}:{port}\r\n\r\n",
        host_header(host)
    );
    if s.write_all(req.as_bytes()).is_err() {
        return;
    }
    let mut buf = vec![0u8; 64 * 1024];
    while !stop.load(Ordering::Relaxed) {
        match s.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                bytes.fetch_add(n as u64, Ordering::Relaxed);
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => break,
        }
    }
    let _ = s.shutdown(std::net::Shutdown::Both);
}

fn ul_worker(host: &str, port: u16, key: &str, bytes: &AtomicU64, stop: &AtomicBool) {
    let Ok(mut addrs) = (host, port).to_socket_addrs() else {
        return;
    };
    let Some(addr) = addrs.next() else {
        return;
    };
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_secs(4)) else {
        return;
    };
    s.set_write_timeout(Some(Duration::from_millis(2000))).ok();
    s.set_nodelay(true).ok();
    let filename = format!("SPEED_{}", now_secs());
    let head = format!(
        "POST {UL_PATH} HTTP/1.1\r\nConnection: close\r\nCache-Control: no-cache\r\nCharset: UTF-8\r\nKey: {key}\r\nContent-Type: multipart/form-data;boundary=00content0boundary00\r\nUser-Agent: {UA_UL}\r\nHost: {}:{port}\r\nAccept-Encoding: gzip\r\nContent-Length: 900000000\r\n\r\n--00content0boundary00\r\nContent-Disposition: form-data; name=\"upload\";filename=\"{filename}\"\r\n\r\n",
        host_header(host)
    );
    if s.write_all(head.as_bytes()).is_err() {
        return;
    }
    let mut buf = vec![0u8; 16 * 1024];
    let mut seed = now_secs() ^ 0x9E37_79B9_7F4A_7C15;
    for chunk in buf.chunks_mut(8) {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        chunk.copy_from_slice(&seed.to_le_bytes());
    }
    while !stop.load(Ordering::Relaxed) {
        match s.write_all(&buf) {
            Ok(()) => {
                bytes.fetch_add(buf.len() as u64, Ordering::Relaxed);
            }
            Err(_) => break,
        }
    }
    let _ = s.shutdown(std::net::Shutdown::Both);
}

#[allow(dead_code)]
fn _device_path_for_docs() -> PathBuf {
    default_data_dir().join("speed-device.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_imei_matches_official_format() {
        let id = synthetic_imei("unique-seed-1");
        assert!(is_synthetic_imei(&id), "{id}");
        assert_eq!(id, synthetic_imei("unique-seed-1"));
        assert_ne!(id, synthetic_imei("unique-seed-2"));
        assert!(!is_synthetic_imei("imei123456789012"));
        assert!(!is_synthetic_imei("TS12"));
    }

    #[test]
    fn token_matches_known_vector() {
        let tok = session_token("Android", "TS91A8CF8706D645F5", 1_700_000_000, 200);
        assert_eq!(tok, "d51ad35aacb78988607253fb1b7774c0");
        assert_eq!(tok.len(), 32);
        assert!(tok.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn session_and_transfer_paths() {
        let path = build_session_path("TS91A8CF8706D645F5", 1_700_000_000, 200, "deadbeef");
        assert!(path.starts_with("/speed/dovalid?"));
        assert!(path.contains("flag=true"));
        assert!(path.contains("bandwidth=200"));
        assert!(path.contains("imei=TS91A8CF8706D645F5"));
        assert!(path.contains("token=deadbeef"));
        assert!(path.contains("app=globalspeed"));
        assert!(path.contains("pkg=com.cnspeedtest.globalspeed"));
        assert_eq!(
            download_path("2d94f550-447a-4b7e-9b9d-09399999b949", 1_700_000_000),
            "/speed/File(1G).dl?r=1700000000&key=2d94f550-447a-4b7e-9b9d-09399999b949"
        );
        assert_eq!(upload_path(), "/speed/doAnalsLoad.do");
    }

    #[test]
    fn match_url_encodes_query() {
        let url = build_match_url("1.2.3.4", "北京", "海淀", "电信", false);
        assert!(
            url.starts_with("https://dlcv2.cnspeedtest.cn:8443/dataServer/mobilematch_many.php?")
        );
        assert!(url.contains("ip=1.2.3.4"));
        assert!(url.contains("network=5"));
        assert!(url.contains("province=%E5%8C%97%E4%BA%AC"));
        assert!(url.contains("wifioper=%E7%94%B5%E4%BF%A1"));
        assert!(url.contains("pkg=com.cnspeedtest.globalspeed"));
        assert!(url.contains("ipv6=0"));
    }

    #[test]
    fn parses_match_fixture() {
        let json = r#"[{"hostid":"1","pname":"北京","city":"北京","port":"65499","hostname":"北京联通","hostip":"61.135.214.54"}]"#;
        let nodes = parse_match_nodes(json).unwrap();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].hostip, "61.135.214.54");
        assert_eq!(nodes[0].port, 65499);
        assert_eq!(nodes[0].oper, "联通");
        assert!(nodes[0].label().contains("北京联通"));
    }

    #[test]
    fn parses_session_replies_including_chunked() {
        assert_eq!(
            parse_session_body("1-2d94f550-447a-4b7e-9b9d-09399999b949").unwrap(),
            "2d94f550-447a-4b7e-9b9d-09399999b949"
        );
        let chunked = "26\r\n1-2d94f550-447a-4b7e-9b9d-09399999b949\r\n0\r\n\r\n";
        assert_eq!(
            parse_session_body(chunked).unwrap(),
            "2d94f550-447a-4b7e-9b9d-09399999b949"
        );
        assert!(parse_session_body("-1-").unwrap_err().contains("拒绝"));
        assert!(parse_session_body("2-wait").unwrap_err().contains("忙"));
        assert!(parse_session_body("0denied").is_err());
        assert!(parse_session_body("").is_err());
    }

    #[test]
    fn persists_synthetic_device_id() {
        let dir = std::env::temp_dir().join(format!("devtools-speed-id-{}", now_secs()));
        let a = load_or_create_device_id_in(&dir);
        let b = load_or_create_device_id_in(&dir);
        assert_eq!(a, b);
        assert!(is_synthetic_imei(&a));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
