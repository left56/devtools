//! Speed test engines. Opening the tool never contacts the network.
//!
//! Backends:
//! - Fast.com (Netflix): unofficial token/CDN API used by https://fast.com itself.
//! - 全球网测 (CAICT): community-reversed protocol from public writeups (yssite/qqwc-pc
//!   and related Taierspeed clients). There is no official third-party API. This
//!   client does not report results to CAICT servers.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use devtools_core::{Availability, Category, NetworkUse, ToolMeta, ids};

mod caict;
mod fast;

pub use caict::{
    build_match_url, build_session_path, download_path, parse_match_nodes, parse_session_body,
    session_token, synthetic_imei, upload_path,
};
pub use fast::{
    API_ENDPOINT, extract_app_script, extract_token, format_api_url, parse_targets, range_urls,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    FastCom,
    Caict,
}

impl Source {
    pub const ALL: [Source; 2] = [Source::FastCom, Source::Caict];

    pub fn label(self) -> &'static str {
        match self {
            Source::FastCom => "Fast.com",
            Source::Caict => "全球网测（非官方接口）",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Source::FastCom => {
                "使用 Fast.com（Netflix）的测速接口测量延迟、下载与上传。该接口并非官方公开文档，若 Netflix 改版可能失效。打开工具不会联网；点击「开始测速」才访问 Fast.com。结果仅供参考，不是运营商认证测速。"
            }
            Source::Caict => {
                "使用社区还原的全球网测（中国信通院 / CAICT，原泰尔测速）协议匹配节点并测量延迟、下载与上传。这不是官方开放接口，官方应用变更后可能失效。使用合成设备标识，不会向信通院上报测速结果。打开工具不会联网；点击「开始测速」才访问节点。结果仅供参考，不是运营商认证测速。"
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Discover,
    Latency,
    Download,
    Upload,
    Finishing,
    Done,
    Failed,
    Canceled,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Phase::Discover => "发现节点",
            Phase::Latency => "测量延迟",
            Phase::Download => "下载",
            Phase::Upload => "上传",
            Phase::Finishing => "结束会话",
            Phase::Done => "完成",
            Phase::Failed => "失败",
            Phase::Canceled => "已停止",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Progress {
    pub phase: Option<Phase>,
    pub source: Option<Source>,
    pub status: String,
    pub download_mbps: Option<f64>,
    pub upload_mbps: Option<f64>,
    pub latency_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub node_label: Option<String>,
    pub notes: Vec<String>,
    pub error: Option<String>,
}

impl Progress {
    pub fn rows(&self) -> Vec<(String, String)> {
        let mut rows = Vec::new();
        if let Some(src) = self.source {
            rows.push(("来源".into(), src.label().into()));
        }
        if let Some(phase) = self.phase {
            rows.push(("阶段".into(), phase.label().into()));
        }
        if let Some(node) = &self.node_label {
            rows.push(("节点".into(), node.clone()));
        }
        if let Some(v) = self.latency_ms {
            rows.push(("延迟".into(), format!("{v:.0} ms")));
        }
        if let Some(v) = self.jitter_ms {
            rows.push(("抖动".into(), format!("{v:.1} ms")));
        }
        if let Some(v) = self.download_mbps {
            rows.push(("下载".into(), format!("{v:.2} Mbps")));
        }
        if let Some(v) = self.upload_mbps {
            rows.push(("上传".into(), format!("{v:.2} Mbps")));
        }
        for note in &self.notes {
            rows.push(("说明".into(), note.clone()));
        }
        if let Some(err) = &self.error {
            rows.push(("错误".into(), err.clone()));
        }
        rows
    }
}

pub fn meta() -> ToolMeta {
    ToolMeta {
        id: ids::SPEED_TEST,
        name: "Speed Test",
        category: Category::Web,
        summary: "测下载、上传与延迟。可选 Fast.com（非官方接口）或全球网测（社区还原的非官方协议）。点击「开始测速」才联网；不是运营商认证测速。",
        keywords: &[
            "speed",
            "bandwidth",
            "latency",
            "测速",
            "带宽",
            "fast.com",
            "netflix",
            "全球网测",
            "信通院",
            "caict",
            "泰尔",
        ],
        network: NetworkUse::Explicit,
        availability: Availability::Ready,
    }
}

pub fn throughput_mbps(bytes: u64, seconds: f64) -> f64 {
    if seconds <= 1e-6 {
        0.0
    } else {
        (bytes as f64) * 8.0 / seconds / 1_000_000.0
    }
}

/// Mean of absolute successive differences (milliseconds).
pub fn jitter_ms(samples: &[f64]) -> f64 {
    if samples.len() < 2 {
        return 0.0;
    }
    let mut sum = 0.0;
    for w in samples.windows(2) {
        sum += (w[1] - w[0]).abs();
    }
    sum / (samples.len() - 1) as f64
}

pub fn median(mut samples: Vec<f64>) -> Option<f64> {
    if samples.is_empty() {
        return None;
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = samples.len() / 2;
    if samples.len() % 2 == 0 {
        Some((samples[mid - 1] + samples[mid]) / 2.0)
    } else {
        Some(samples[mid])
    }
}

pub fn run(source: Source, cancel: Arc<AtomicBool>, mut on_progress: impl FnMut(Progress)) {
    if cancel.load(Ordering::Relaxed) {
        on_progress(Progress {
            phase: Some(Phase::Canceled),
            source: Some(source),
            status: "已停止".into(),
            ..Progress::default()
        });
        return;
    }
    let result = match source {
        Source::FastCom => fast::run(cancel.clone(), &mut on_progress),
        Source::Caict => caict::run(cancel.clone(), &mut on_progress),
    };
    match result {
        Ok(mut progress) => {
            if cancel.load(Ordering::Relaxed) {
                progress.phase = Some(Phase::Canceled);
                progress.status = "已停止".into();
            } else {
                progress.phase = Some(Phase::Done);
                if progress.status.is_empty() {
                    progress.status = "测速完成".into();
                }
            }
            progress.source = Some(source);
            on_progress(progress);
        }
        Err(err) => {
            on_progress(Progress {
                phase: Some(if cancel.load(Ordering::Relaxed) {
                    Phase::Canceled
                } else {
                    Phase::Failed
                }),
                source: Some(source),
                status: if cancel.load(Ordering::Relaxed) {
                    "已停止".into()
                } else {
                    err.clone()
                },
                error: if cancel.load(Ordering::Relaxed) {
                    None
                } else {
                    Some(err)
                },
                ..Progress::default()
            });
        }
    }
}

pub(crate) const USER_AGENT: &str = "devtools/0.3 (explicit speed test)";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_is_explicit_and_ready() {
        assert_eq!(meta().network, NetworkUse::Explicit);
        assert_eq!(meta().availability, Availability::Ready);
        assert_eq!(meta().id, ids::SPEED_TEST);
        assert!(meta().summary.contains("Fast.com"));
        assert!(meta().summary.contains("全球网测"));
    }

    #[test]
    fn throughput_and_jitter() {
        assert!((throughput_mbps(1_000_000, 1.0) - 8.0).abs() < 1e-9);
        assert_eq!(throughput_mbps(100, 0.0), 0.0);
        assert!((jitter_ms(&[10.0, 12.0, 11.0]) - 1.5).abs() < 1e-9);
        assert_eq!(jitter_ms(&[5.0]), 0.0);
        assert_eq!(median(vec![3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(median(vec![1.0, 3.0, 2.0, 4.0]), Some(2.5));
    }

    #[test]
    fn source_labels_are_honest() {
        assert_eq!(Source::FastCom.label(), "Fast.com");
        assert!(Source::Caict.label().contains("非官方"));
        assert!(Source::Caict.hint().contains("不会向信通院上报"));
        assert!(Source::FastCom.hint().contains("并非官方公开文档"));
    }
}
