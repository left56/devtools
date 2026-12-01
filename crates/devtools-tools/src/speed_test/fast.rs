//! Fast.com (Netflix) unofficial speed-test client.
//!
//! Flow taken from the public https://fast.com app bundle (`app-*.js`):
//! 1. GET https://fast.com/ and read the `app-*.js` script URL.
//! 2. Extract `token:"…"` from that script (the token is not a documented API key;
//!    it is embedded in the page and can change when Netflix redeploys).
//! 3. GET https://api.fast.com/netflix/speedtest/v2?https=true&token=…&urlCount=5
//! 4. Rewrite each target `…/speedtest?…` to `…/speedtest/range/…`, then:
//!    - latency: POST 0 bytes to `/range/0-0`
//!    - download: GET `/range/0-{size}`
//!    - upload: POST a body to the range URL
//!
//! This API is unofficial and may 403 with "Not Available" in some regions.

use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::{Phase, Progress, USER_AGENT, jitter_ms, median, throughput_mbps};

pub const HOME_URL: &str = "https://fast.com/";
pub const API_ENDPOINT: &str = "api.fast.com/netflix/speedtest/v2";
pub const URL_COUNT: u32 = 5;
const RANGE_BYTES: u64 = 26_214_400;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(12);
const TRANSFER_SECS: f64 = 8.0;
const DOWNLOAD_THREADS: u32 = 4;
const UPLOAD_THREADS: u32 = 2;
const LATENCY_PROBES: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub url: String,
    pub label: String,
}

pub fn extract_app_script(html: &str) -> Result<String, String> {
    let re = regex::Regex::new(r#"(?i)src\s*=\s*["']([^"']*app-[0-9a-f]+\.js)["']"#)
        .expect("script regex");
    let src = re
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
        .ok_or_else(|| "未能在 Fast.com 页面中找到 app-*.js".to_string())?;
    if src.starts_with("https://") || src.starts_with("http://") {
        Ok(src)
    } else if let Some(rest) = src.strip_prefix("//") {
        Ok(format!("https://{rest}"))
    } else if src.starts_with('/') {
        Ok(format!("https://fast.com{src}"))
    } else {
        Ok(format!("https://fast.com/{src}"))
    }
}

pub fn extract_token(js: &str) -> Result<String, String> {
    let re = regex::Regex::new(r#"token\s*:\s*"([A-Za-z0-9]+)""#).expect("token regex");
    re.captures(js)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .ok_or_else(|| "未能在 Fast.com 脚本中找到 token".into())
}

pub fn format_api_url(endpoint: &str, token: &str, url_count: u32) -> String {
    format!("https://{endpoint}?https=true&token={token}&urlCount={url_count}")
}

pub fn parse_targets(json: &str) -> Result<(Vec<Target>, Option<String>), String> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("Fast.com 目标列表不是 JSON：{e}"))?;
    let mut client_label = None;
    if let Some(client) = v.get("client") {
        let loc = client.get("location").unwrap_or(client);
        let city = loc.get("city").and_then(|x| x.as_str()).unwrap_or("");
        let country = loc.get("country").and_then(|x| x.as_str()).unwrap_or("");
        if !city.is_empty() || !country.is_empty() {
            client_label = Some(
                [city, country]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
    }
    let arr = v
        .get("targets")
        .and_then(|t| t.as_array())
        .ok_or_else(|| "Fast.com 响应缺少 targets".to_string())?;
    let mut out = Vec::new();
    for item in arr {
        let Some(url) = item.get("url").and_then(|u| u.as_str()) else {
            continue;
        };
        if !url.starts_with("https://") {
            continue;
        }
        let loc = item.get("location");
        let city = loc
            .and_then(|l| l.get("city"))
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let country = loc
            .and_then(|l| l.get("country"))
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let label = if city.is_empty() && country.is_empty() {
            url.split('/').nth(2).unwrap_or(url).to_string()
        } else {
            [city, country]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        };
        out.push(Target {
            url: url.to_string(),
            label,
        });
    }
    if out.is_empty() {
        return Err("Fast.com 未返回可用的 HTTPS 测速地址".into());
    }
    Ok((out, client_label))
}

/// Official app rewrites `/speedtest` → `/speedtest/range/` then fills in a range.
pub fn range_urls(target_url: &str, request_size: u64) -> Result<(String, String, String), String> {
    if !target_url.starts_with("https://") {
        return Err("测速地址必须是 HTTPS".into());
    }
    let rewritten = if target_url.contains("speedtest/range/") {
        target_url.to_string()
    } else if target_url.contains("speedtest") {
        target_url.replacen("speedtest", "speedtest/range/", 1)
    } else {
        return Err("测速地址缺少 speedtest 路径".into());
    };
    let latency = rewritten.replacen("/range/", "/range/0-0", 1);
    let download = rewritten.replacen("/range/", &format!("/range/0-{request_size}"), 1);
    Ok((rewritten, latency, download))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(CONNECT_TIMEOUT)
        .timeout_read(Duration::from_secs(20))
        .timeout_write(Duration::from_secs(20))
        .user_agent(USER_AGENT)
        .build()
}

fn get_text(url: &str) -> Result<String, String> {
    let resp = agent()
        .get(url)
        .set("Accept", "*/*")
        .set("Origin", "https://fast.com")
        .set("Referer", "https://fast.com/")
        .call()
        .map_err(|e| map_http_err("GET", url, e))?;
    resp.into_string()
        .map_err(|e| format!("读取 Fast.com 响应失败：{e}"))
}

fn map_http_err(method: &str, url: &str, err: ureq::Error) -> String {
    match err {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            let body = body.trim();
            if code == 403 && body.eq_ignore_ascii_case("Not Available") {
                format!(
                    "Fast.com 接口返回不可用（HTTP 403 Not Available）。常见于地区限制，或 Netflix 已调整接口。地址：{url}"
                )
            } else if body.is_empty() {
                format!("Fast.com {method} 失败：HTTP {code}（{url}）")
            } else {
                format!("Fast.com {method} 失败：HTTP {code} {body}（{url}）")
            }
        }
        other => format!("Fast.com {method} 失败：{other}"),
    }
}

pub fn run(
    cancel: Arc<AtomicBool>,
    on_progress: &mut impl FnMut(Progress),
) -> Result<Progress, String> {
    let mut progress = Progress {
        source: Some(super::Source::FastCom),
        phase: Some(Phase::Discover),
        status: "正在从 Fast.com 获取测速地址…".into(),
        notes: vec!["Fast.com 的 token/CDN 接口并非官方公开文档，可能会变更。".into()],
        ..Progress::default()
    };
    on_progress(progress.clone());
    check(&cancel)?;

    let html = get_text(HOME_URL)?;
    let script = extract_app_script(&html)?;
    check(&cancel)?;
    let js = get_text(&script)?;
    let token = extract_token(&js)?;
    let api = format_api_url(API_ENDPOINT, &token, URL_COUNT);
    check(&cancel)?;
    let list_body = get_text(&api)?;
    let (targets, client) = parse_targets(&list_body)?;
    let target = &targets[0];
    let labels: Vec<String> = targets.iter().map(|t| t.label.clone()).collect();
    progress.node_label = Some(format!(
        "CDN {}{}",
        target.label,
        if labels.len() > 1 {
            format!("（另有 {} 个目标）", labels.len() - 1)
        } else {
            String::new()
        }
    ));
    if let Some(client) = client {
        progress
            .notes
            .push(format!("Fast.com 报告的客户端位置：{client}"));
    }
    progress.status = format!("已获得 {} 个 CDN 目标，开始测延迟", targets.len());
    on_progress(progress.clone());

    let (_, latency_url, download_url) = range_urls(&target.url, RANGE_BYTES)?;

    progress.phase = Some(Phase::Latency);
    progress.status = "正在测量延迟…".into();
    on_progress(progress.clone());
    let samples = measure_latency(&latency_url, &cancel)?;
    progress.latency_ms = median(samples.clone());
    progress.jitter_ms = Some(jitter_ms(&samples));
    progress.status = format!(
        "延迟 {:.0} ms，开始下载",
        progress.latency_ms.unwrap_or(0.0)
    );
    on_progress(progress.clone());

    progress.phase = Some(Phase::Download);
    progress.status = "正在测量下载…".into();
    on_progress(progress.clone());
    let down = measure_download(
        &download_url,
        DOWNLOAD_THREADS,
        &cancel,
        on_progress,
        &mut progress,
    )?;
    progress.download_mbps = Some(down);
    progress.status = format!("下载 {down:.2} Mbps，开始上传");
    on_progress(progress.clone());

    progress.phase = Some(Phase::Upload);
    progress.status = "正在测量上传…".into();
    on_progress(progress.clone());
    let up = measure_upload(
        &download_url,
        UPLOAD_THREADS,
        &cancel,
        on_progress,
        &mut progress,
    )?;
    progress.upload_mbps = Some(up);
    progress.status = "测速完成".into();
    progress
        .notes
        .push("多连接、约 8 秒传输，结果受路由、CPU 与限速影响，不能当作 ISP 认证测速。".into());
    Ok(progress)
}

fn check(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("已停止".into())
    } else {
        Ok(())
    }
}

fn measure_latency(url: &str, cancel: &AtomicBool) -> Result<Vec<f64>, String> {
    let mut samples = Vec::new();
    let mut last_err = None;
    for _ in 0..LATENCY_PROBES {
        check(cancel)?;
        let t0 = Instant::now();
        match agent()
            .post(url)
            .set("Origin", "https://fast.com")
            .set("Referer", "https://fast.com/")
            .set("Content-Type", "application/octet-stream")
            .send_bytes(&[])
        {
            Ok(_) => samples.push(t0.elapsed().as_secs_f64() * 1000.0),
            Err(e) => last_err = Some(e.to_string()),
        }
    }
    if samples.is_empty() {
        return Err(format!(
            "Fast.com 延迟探测失败：{}",
            last_err.unwrap_or_else(|| "无响应".into())
        ));
    }
    Ok(samples)
}

fn measure_download(
    url: &str,
    threads: u32,
    cancel: &AtomicBool,
    on_progress: &mut impl FnMut(Progress),
    progress: &mut Progress,
) -> Result<f64, String> {
    let bytes = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let started = Instant::now();
    let mut handles = Vec::new();
    for _ in 0..threads.max(1) {
        let url = url.to_string();
        let bytes = bytes.clone();
        let stop = stop.clone();
        let cancel = cancel_arc(cancel);
        handles.push(std::thread::spawn(move || {
            download_worker(&url, &bytes, &stop, &cancel);
        }));
    }
    let mbps = watch_transfer(&bytes, &stop, cancel, started, on_progress, progress, true)?;
    for h in handles {
        let _ = h.join();
    }
    if bytes.load(Ordering::Relaxed) == 0 {
        Err("Fast.com 下载未收到数据".into())
    } else {
        Ok(mbps)
    }
}

fn measure_upload(
    url: &str,
    threads: u32,
    cancel: &AtomicBool,
    on_progress: &mut impl FnMut(Progress),
    progress: &mut Progress,
) -> Result<f64, String> {
    let bytes = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let started = Instant::now();
    let mut handles = Vec::new();
    for _ in 0..threads.max(1) {
        let url = url.to_string();
        let bytes = bytes.clone();
        let stop = stop.clone();
        let cancel = cancel_arc(cancel);
        handles.push(std::thread::spawn(move || {
            upload_worker(&url, bytes, stop, &cancel);
        }));
    }
    let mbps = watch_transfer(&bytes, &stop, cancel, started, on_progress, progress, false)?;
    for h in handles {
        let _ = h.join();
    }
    if bytes.load(Ordering::Relaxed) == 0 {
        Err("Fast.com 上传未发出数据".into())
    } else {
        Ok(mbps)
    }
}

fn cancel_arc(cancel: &AtomicBool) -> Arc<AtomicBool> {
    // The caller already holds an Arc; this helper is used when we only have a ref.
    // Workers get a dedicated flag plus the shared cancel checked in watch_transfer.
    let _ = cancel;
    Arc::new(AtomicBool::new(false))
}

fn watch_transfer(
    bytes: &AtomicU64,
    stop: &AtomicBool,
    cancel: &AtomicBool,
    started: Instant,
    on_progress: &mut impl FnMut(Progress),
    progress: &mut Progress,
    download: bool,
) -> Result<f64, String> {
    let mut last = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(200));
        if cancel.load(Ordering::Relaxed) {
            stop.store(true, Ordering::Relaxed);
            return Err("已停止".into());
        }
        let elapsed = started.elapsed().as_secs_f64();
        let total = bytes.load(Ordering::Relaxed);
        let mbps = throughput_mbps(total, elapsed.max(0.2));
        if download {
            progress.download_mbps = Some(mbps);
            progress.status = format!("正在下载… {mbps:.2} Mbps");
        } else {
            progress.upload_mbps = Some(mbps);
            progress.status = format!("正在上传… {mbps:.2} Mbps");
        }
        if last.elapsed() >= Duration::from_millis(200) {
            on_progress(progress.clone());
            last = Instant::now();
        }
        if elapsed >= TRANSFER_SECS {
            stop.store(true, Ordering::Relaxed);
            return Ok(throughput_mbps(total, elapsed));
        }
    }
}

fn download_worker(url: &str, bytes: &AtomicU64, stop: &AtomicBool, _cancel: &AtomicBool) {
    let resp = match agent()
        .get(url)
        .set("Origin", "https://fast.com")
        .set("Referer", "https://fast.com/")
        .set("Accept-Encoding", "identity")
        .call()
    {
        Ok(r) => r,
        Err(_) => return,
    };
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 64 * 1024];
    while !stop.load(Ordering::Relaxed) {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                bytes.fetch_add(n as u64, Ordering::Relaxed);
            }
            Err(_) => break,
        }
    }
}

fn upload_worker(url: &str, bytes: Arc<AtomicU64>, stop: Arc<AtomicBool>, _cancel: &AtomicBool) {
    // Stream a repeating buffer up to RANGE_BYTES, aborting when `stop` is set.
    let payload = UploadBody {
        sent: 0,
        total: RANGE_BYTES,
        stop,
        counted: bytes,
        block: vec![0x5a; 16 * 1024],
    };
    let _ = agent()
        .post(url)
        .set("Origin", "https://fast.com")
        .set("Referer", "https://fast.com/")
        .set("Content-Type", "application/octet-stream")
        .send(payload);
}

struct UploadBody {
    sent: u64,
    total: u64,
    stop: Arc<AtomicBool>,
    counted: Arc<AtomicU64>,
    block: Vec<u8>,
}

impl Read for UploadBody {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.stop.load(Ordering::Relaxed) || self.sent >= self.total {
            return Ok(0);
        }
        let remain = (self.total - self.sent) as usize;
        let n = remain.min(buf.len()).min(self.block.len());
        buf[..n].copy_from_slice(&self.block[..n]);
        self.sent += n as u64;
        self.counted.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

// Silence unused Write import if rustc wants it for Tcp later — keep Read only.
#[allow(dead_code)]
fn _need_write(_: &dyn Write) {}

#[cfg(test)]
mod tests {
    use super::*;

    const HTML: &str = r#"<!doctype html><html><script src="/app-0bffe1.js"></script></html>"#;
    const JS: &str = r#"testerFactory(requester,{getTestOcasParams:{https:!0,endpoint:"api.fast.com/netflix/speedtest/v2",token:"YXNkZmFzZGxmbnNkYWZoYXNkZmhrYWxm",urlCount:5}})"#;
    const API: &str = r#"{
      "client": {"ip":"203.0.113.10","location":{"city":"Osaka","country":"JP"}},
      "targets": [
        {"url":"https://ipv4-c001-ord003-ix.1.oca.nflxvideo.net/speedtest?c=us&n=1","location":{"city":"Chicago","country":"US"}},
        {"url":"http://insecure.example/speedtest","location":{"city":"X","country":"Y"}},
        {"url":"https://ipv6-c002-nrt001-ix.1.oca.nflxvideo.net/speedtest?c=jp","location":{"city":"Tokyo","country":"JP"}}
      ]
    }"#;

    #[test]
    fn extracts_script_and_token() {
        assert_eq!(
            extract_app_script(HTML).unwrap(),
            "https://fast.com/app-0bffe1.js"
        );
        assert_eq!(
            extract_app_script(r#"<script src="https://fast.com/app-abc123.js">"#).unwrap(),
            "https://fast.com/app-abc123.js"
        );
        assert!(extract_app_script("<html></html>").is_err());
        assert_eq!(
            extract_token(JS).unwrap(),
            "YXNkZmFzZGxmbnNkYWZoYXNkZmhrYWxm"
        );
        assert!(extract_token("no token here").is_err());
    }

    #[test]
    fn builds_official_api_url() {
        assert_eq!(
            format_api_url(API_ENDPOINT, "abcTOKEN", 5),
            "https://api.fast.com/netflix/speedtest/v2?https=true&token=abcTOKEN&urlCount=5"
        );
    }

    #[test]
    fn parses_targets_and_skips_non_https() {
        let (targets, client) = parse_targets(API).unwrap();
        assert_eq!(client.as_deref(), Some("Osaka, JP"));
        assert_eq!(targets.len(), 2);
        assert!(targets[0].url.starts_with("https://"));
        assert_eq!(targets[0].label, "Chicago, US");
        assert_eq!(targets[1].label, "Tokyo, JP");
        assert!(parse_targets("{}").is_err());
    }

    #[test]
    fn rewrites_range_urls_like_the_official_app() {
        let src = "https://ipv4-c001-ord003-ix.1.oca.nflxvideo.net/speedtest?c=us&n=1";
        let (base, latency, download) = range_urls(src, 26214400).unwrap();
        assert!(base.contains("/speedtest/range/?c=us"));
        assert!(latency.contains("/speedtest/range/0-0?c=us"));
        assert!(download.contains("/speedtest/range/0-26214400?c=us"));
        assert!(range_urls("https://example.com/other", 10).is_err());
    }
}
