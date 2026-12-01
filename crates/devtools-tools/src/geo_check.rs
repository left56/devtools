//! Offline GeoIP / GeoSite lookup against V2Ray/Xray `.dat` files.
//!
//! Network is used only when the user explicitly syncs data. Matching itself
//! is offline once files are present.

use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use devtools_core::{Availability, Category, NetworkUse, ToolMeta, ids};

const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);

pub const DEFAULT_DATA_DIR: &str = "~/.local/share/devtools";

pub fn meta() -> ToolMeta {
    ToolMeta {
        id: ids::GEO_CHECK,
        name: "GeoIP / GeoSite",
        category: Category::Web,
        summary: "离线查询 IP / 域名所属地区与分类。数据文件需自行指定路径或从 GitHub 同步。",
        keywords: &[
            "geoip", "geosite", "v2ray", "xray", "region", "cn", "地区", "离线",
        ],
        network: NetworkUse::Explicit,
        availability: Availability::Ready,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeoSource {
    Loyalsoldier,
    V2fly,
}

impl GeoSource {
    pub const ALL: [Self; 2] = [Self::Loyalsoldier, Self::V2fly];

    pub fn id(self) -> &'static str {
        match self {
            Self::Loyalsoldier => "loyalsoldier",
            Self::V2fly => "v2fly",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Loyalsoldier => "Loyalsoldier",
            Self::V2fly => "v2fly",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "loyalsoldier" => Some(Self::Loyalsoldier),
            "v2fly" => Some(Self::V2fly),
            _ => None,
        }
    }

    pub fn geoip_url(self) -> &'static str {
        match self {
            Self::Loyalsoldier => {
                "https://github.com/Loyalsoldier/v2ray-rules-dat/releases/latest/download/geoip.dat"
            }
            Self::V2fly => "https://github.com/v2fly/geoip/releases/latest/download/geoip.dat",
        }
    }

    pub fn geosite_url(self) -> &'static str {
        match self {
            // Official geosite artifact for v2fly is published as dlc.dat and
            // installed as geosite.dat.
            Self::Loyalsoldier => {
                "https://github.com/Loyalsoldier/v2ray-rules-dat/releases/latest/download/geosite.dat"
            }
            Self::V2fly => {
                "https://github.com/v2fly/domain-list-community/releases/latest/download/dlc.dat"
            }
        }
    }
}

/// Built-in GitHub release proxy prefixes. Empty string means a direct download.
pub const BUILTIN_MIRRORS: &[(&str, &str)] = &[
    ("", "直连 GitHub"),
    ("https://gh-proxy.org", "gh-proxy.org"),
    ("https://gh-proxy.com", "gh-proxy.com"),
    ("https://ghfast.top", "ghfast.top"),
    ("https://ghproxy.net", "ghproxy.net"),
];

pub fn default_data_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("devtools");
    }
    PathBuf::from(".devtools-data")
}

pub fn expand_path(input: &str) -> PathBuf {
    let t = input.trim();
    if t.is_empty() {
        return default_data_dir();
    }
    if let Some(rest) = t.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    if t == "~" {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home);
        }
    }
    PathBuf::from(t)
}

pub fn geoip_path(dir: &Path) -> PathBuf {
    dir.join("geoip.dat")
}

pub fn geosite_path(dir: &Path) -> PathBuf {
    dir.join("geosite.dat")
}

/// Prefix a GitHub URL with a mirror. Non-GitHub URLs are left unchanged.
pub fn apply_mirror(mirror: &str, url: &str) -> String {
    let mirror = mirror.trim().trim_end_matches('/');
    if mirror.is_empty() {
        return url.to_string();
    }
    if !url.starts_with("https://github.com/")
        && !url.starts_with("https://raw.githubusercontent.com/")
    {
        return url.to_string();
    }
    format!("{mirror}/{url}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainType {
    Plain,
    Regex,
    Domain,
    Full,
}

impl DomainType {
    fn from_u64(v: u64) -> Self {
        match v {
            1 => Self::Regex,
            2 => Self::Domain,
            3 => Self::Full,
            _ => Self::Plain,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Plain => "包含",
            Self::Regex => "正则",
            Self::Domain => "后缀",
            Self::Full => "完整",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cidr {
    pub ip: IpAddr,
    pub prefix: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeoIpEntry {
    pub code: String,
    pub cidrs: Vec<Cidr>,
    pub inverse: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainRule {
    pub kind: DomainType,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeoSiteEntry {
    pub code: String,
    pub domains: Vec<DomainRule>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GeoDatabase {
    pub geoip: Vec<GeoIpEntry>,
    pub geosite: Vec<GeoSiteEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchHit {
    pub list: &'static str, // "GeoIP" or "GeoSite"
    pub code: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupResult {
    pub query: String,
    pub kind: &'static str,
    pub hits: Vec<MatchHit>,
}

impl LookupResult {
    pub fn to_rows(&self) -> Vec<(&'static str, String)> {
        let mut rows = vec![
            ("查询", self.query.clone()),
            ("类型", self.kind.to_string()),
        ];
        if self.hits.is_empty() {
            rows.push(("结果", "未匹配到任何地区或分类".into()));
        } else {
            rows.push(("匹配数", self.hits.len().to_string()));
            for hit in &self.hits {
                rows.push((hit.list, format!("{} · {}", hit.code, hit.detail)));
            }
        }
        rows
    }
}

pub fn lookup(db: &GeoDatabase, input: &str) -> Result<LookupResult, String> {
    let q = input.trim().trim_end_matches('.');
    if q.is_empty() {
        return Err("请输入 IP 或域名".into());
    }
    if let Ok(ip) = q.parse::<IpAddr>() {
        let hits = match_ip(db, ip);
        return Ok(LookupResult {
            query: ip.to_string(),
            kind: if ip.is_ipv4() { "IPv4" } else { "IPv6" },
            hits,
        });
    }
    // Accept a pasted URL by taking the host.
    let host = if let Ok(url) = url::Url::parse(q) {
        url.host_str().unwrap_or(q).to_string()
    } else {
        q.to_ascii_lowercase()
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.parse::<IpAddr>().is_ok() {
        return lookup(db, &host);
    }
    if !is_plausible_domain(&host) {
        return Err(format!("无法识别为 IP 或域名：{q}"));
    }
    let hits = match_domain(db, &host);
    Ok(LookupResult {
        query: host,
        kind: "域名",
        hits,
    })
}

fn is_plausible_domain(s: &str) -> bool {
    !s.is_empty()
        && !s.contains(' ')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
}

pub fn match_ip(db: &GeoDatabase, ip: IpAddr) -> Vec<MatchHit> {
    let mut hits = Vec::new();
    for entry in &db.geoip {
        let contained = entry.cidrs.iter().any(|c| cidr_contains(c, ip));
        let matched = if entry.inverse { !contained } else { contained };
        if matched {
            let detail = if entry.inverse {
                "反向匹配（不在列出的网段内）".to_string()
            } else {
                entry
                    .cidrs
                    .iter()
                    .find(|c| cidr_contains(c, ip))
                    .map(|c| format!("{}/{}", c.ip, c.prefix))
                    .unwrap_or_else(|| "匹配".into())
            };
            hits.push(MatchHit {
                list: "GeoIP",
                code: entry.code.clone(),
                detail,
            });
        }
    }
    hits.sort_by(|a, b| a.code.cmp(&b.code));
    hits
}

pub fn match_domain(db: &GeoDatabase, host: &str) -> Vec<MatchHit> {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let mut hits = Vec::new();
    for entry in &db.geosite {
        if let Some(rule) = entry.domains.iter().find(|r| domain_matches(&host, r)) {
            hits.push(MatchHit {
                list: "GeoSite",
                code: entry.code.clone(),
                detail: format!("{} {}", rule.kind.label(), rule.value),
            });
        }
    }
    hits.sort_by(|a, b| a.code.cmp(&b.code));
    hits
}

fn domain_matches(host: &str, rule: &DomainRule) -> bool {
    let value = rule.value.trim_end_matches('.').to_ascii_lowercase();
    match rule.kind {
        DomainType::Full => host == value,
        DomainType::Domain => host == value || host.ends_with(&format!(".{value}")),
        DomainType::Plain => host.contains(&value),
        DomainType::Regex => regex::Regex::new(&rule.value)
            .map(|re| re.is_match(host))
            .unwrap_or(false),
    }
}

pub fn cidr_contains(cidr: &Cidr, ip: IpAddr) -> bool {
    match (cidr.ip, ip) {
        (IpAddr::V4(net), IpAddr::V4(addr)) => {
            if cidr.prefix > 32 {
                return false;
            }
            let mask = if cidr.prefix == 0 {
                0
            } else if cidr.prefix >= 32 {
                u32::MAX
            } else {
                u32::MAX << (32 - cidr.prefix)
            };
            (u32::from(net) & mask) == (u32::from(addr) & mask)
        }
        (IpAddr::V6(net), IpAddr::V6(addr)) => {
            if cidr.prefix > 128 {
                return false;
            }
            let mask = if cidr.prefix == 0 {
                0
            } else if cidr.prefix >= 128 {
                u128::MAX
            } else {
                u128::MAX << (128 - cidr.prefix)
            };
            (u128::from(net) & mask) == (u128::from(addr) & mask)
        }
        _ => false,
    }
}

pub fn load_database(dir: &Path) -> Result<GeoDatabase, String> {
    let ip_path = geoip_path(dir);
    let site_path = geosite_path(dir);
    if !ip_path.exists() && !site_path.exists() {
        return Err(format!(
            "未找到数据文件。请将 geoip.dat / geosite.dat 放到 {}，或点击同步从 GitHub 下载。",
            dir.display()
        ));
    }
    let mut db = GeoDatabase::default();
    if ip_path.exists() {
        let bytes =
            fs::read(&ip_path).map_err(|e| format!("读取 {} 失败：{e}", ip_path.display()))?;
        db.geoip = parse_geoip_dat(&bytes).map_err(|e| format!("解析 geoip.dat 失败：{e}"))?;
    }
    if site_path.exists() {
        let bytes =
            fs::read(&site_path).map_err(|e| format!("读取 {} 失败：{e}", site_path.display()))?;
        db.geosite =
            parse_geosite_dat(&bytes).map_err(|e| format!("解析 geosite.dat 失败：{e}"))?;
    }
    if db.geoip.is_empty() && db.geosite.is_empty() {
        return Err("数据文件为空或无法识别为 V2Ray/Xray .dat".into());
    }
    Ok(db)
}

pub fn file_status(dir: &Path) -> Vec<(&'static str, String)> {
    let mut rows = vec![("目录", dir.display().to_string())];
    for (label, path) in [
        ("geoip.dat", geoip_path(dir)),
        ("geosite.dat", geosite_path(dir)),
    ] {
        if let Ok(meta) = fs::metadata(&path) {
            rows.push((label, format!("{} 字节", meta.len())));
        } else {
            rows.push((label, "缺失".into()));
        }
    }
    rows
}

/// Download geoip.dat and geosite.dat for `source` into `dir`, using `mirror`
/// as an optional GitHub proxy prefix.
pub fn sync_files(dir: &Path, source: GeoSource, mirror: &str) -> Result<String, String> {
    fs::create_dir_all(dir).map_err(|e| format!("无法创建目录 {}：{e}", dir.display()))?;
    let ip_url = apply_mirror(mirror, source.geoip_url());
    let site_url = apply_mirror(mirror, source.geosite_url());
    download_to(&ip_url, &geoip_path(dir))?;
    download_to(&site_url, &geosite_path(dir))?;
    Ok(format!(
        "已同步 {} 的 geoip.dat 与 geosite.dat 到 {}",
        source.label(),
        dir.display()
    ))
}

fn download_to(url: &str, dest: &Path) -> Result<(), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(DOWNLOAD_TIMEOUT)
        .user_agent("devtools-geo/0.3.0")
        .build();
    let resp = agent
        .get(url)
        .call()
        .map_err(|e| format!("下载失败（{url}）：{e}"))?;
    let tmp = dest.with_extension("dat.partial");
    {
        let mut file =
            fs::File::create(&tmp).map_err(|e| format!("无法写入 {}：{e}", tmp.display()))?;
        std::io::copy(&mut resp.into_reader(), &mut file)
            .map_err(|e| format!("写入 {} 失败：{e}", tmp.display()))?;
    }
    let size = fs::metadata(&tmp)
        .map_err(|e| format!("无法读取下载文件：{e}"))?
        .len();
    if size < 16 {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "下载的文件过小（{size} 字节），请检查镜像或来源：{url}"
        ));
    }
    fs::rename(&tmp, dest).map_err(|e| format!("无法保存到 {}：{e}", dest.display()))?;
    Ok(())
}

// --- Minimal protobuf decoder for V2Ray geoip / geosite ---

fn parse_varint(data: &[u8], i: &mut usize) -> Result<u64, String> {
    let mut result = 0u64;
    let mut shift = 0;
    loop {
        if *i >= data.len() {
            return Err("varint 截断".into());
        }
        let b = data[*i];
        *i += 1;
        result |= u64::from(b & 0x7F) << shift;
        if b & 0x80 == 0 {
            return Ok(result);
        }
        shift += 7;
        if shift > 63 {
            return Err("varint 过长".into());
        }
    }
}

fn parse_key(data: &[u8], i: &mut usize) -> Result<(u32, u8), String> {
    let key = parse_varint(data, i)?;
    Ok(((key >> 3) as u32, (key & 7) as u8))
}

fn skip_field(data: &[u8], i: &mut usize, wire: u8) -> Result<(), String> {
    match wire {
        0 => {
            parse_varint(data, i)?;
        }
        1 => {
            *i = i.checked_add(8).ok_or("字段截断")?;
            if *i > data.len() {
                return Err("字段截断".into());
            }
        }
        2 => {
            let len = parse_varint(data, i)? as usize;
            *i = i.checked_add(len).ok_or("字段截断")?;
            if *i > data.len() {
                return Err("字段截断".into());
            }
        }
        5 => {
            *i = i.checked_add(4).ok_or("字段截断")?;
            if *i > data.len() {
                return Err("字段截断".into());
            }
        }
        _ => return Err(format!("未知 wire type {wire}")),
    }
    Ok(())
}

fn take_len(data: &[u8], i: &mut usize) -> Result<Vec<u8>, String> {
    let len = parse_varint(data, i)? as usize;
    if *i + len > data.len() {
        return Err("长度截断".into());
    }
    let slice = data[*i..*i + len].to_vec();
    *i += len;
    Ok(slice)
}

fn parse_cidr(bytes: &[u8]) -> Result<Cidr, String> {
    let mut i = 0;
    let mut ip_bytes: Option<Vec<u8>> = None;
    let mut prefix = 0u8;
    while i < bytes.len() {
        let (field, wire) = parse_key(bytes, &mut i)?;
        match (field, wire) {
            (1, 2) => ip_bytes = Some(take_len(bytes, &mut i)?),
            (2, 0) => prefix = parse_varint(bytes, &mut i)? as u8,
            (_, w) => skip_field(bytes, &mut i, w)?,
        }
    }
    let raw = ip_bytes.ok_or("CIDR 缺少 IP")?;
    let ip = match raw.len() {
        4 => IpAddr::V4(std::net::Ipv4Addr::new(raw[0], raw[1], raw[2], raw[3])),
        16 => {
            let mut oct = [0u8; 16];
            oct.copy_from_slice(&raw);
            IpAddr::V6(std::net::Ipv6Addr::from(oct))
        }
        n => return Err(format!("CIDR IP 长度无效（{n}）")),
    };
    Ok(Cidr { ip, prefix })
}

fn parse_geoip_entry(bytes: &[u8]) -> Result<GeoIpEntry, String> {
    let mut i = 0;
    let mut code = String::new();
    let mut cidrs = Vec::new();
    let mut inverse = false;
    while i < bytes.len() {
        let (field, wire) = parse_key(bytes, &mut i)?;
        match (field, wire) {
            (1, 2) => {
                code = String::from_utf8_lossy(&take_len(bytes, &mut i)?).into_owned();
            }
            (2, 2) => cidrs.push(parse_cidr(&take_len(bytes, &mut i)?)?),
            (3, 0) => inverse = parse_varint(bytes, &mut i)? != 0,
            (_, w) => skip_field(bytes, &mut i, w)?,
        }
    }
    Ok(GeoIpEntry {
        code,
        cidrs,
        inverse,
    })
}

pub fn parse_geoip_dat(bytes: &[u8]) -> Result<Vec<GeoIpEntry>, String> {
    let mut i = 0;
    let mut entries = Vec::new();
    while i < bytes.len() {
        let (field, wire) = parse_key(bytes, &mut i)?;
        match (field, wire) {
            (1, 2) => entries.push(parse_geoip_entry(&take_len(bytes, &mut i)?)?),
            (_, w) => skip_field(bytes, &mut i, w)?,
        }
    }
    Ok(entries)
}

fn parse_domain_rule(bytes: &[u8]) -> Result<DomainRule, String> {
    let mut i = 0;
    let mut kind = DomainType::Plain;
    let mut value = String::new();
    while i < bytes.len() {
        let (field, wire) = parse_key(bytes, &mut i)?;
        match (field, wire) {
            (1, 0) => kind = DomainType::from_u64(parse_varint(bytes, &mut i)?),
            (2, 2) => value = String::from_utf8_lossy(&take_len(bytes, &mut i)?).into_owned(),
            (_, w) => skip_field(bytes, &mut i, w)?,
        }
    }
    Ok(DomainRule { kind, value })
}

fn parse_geosite_entry(bytes: &[u8]) -> Result<GeoSiteEntry, String> {
    let mut i = 0;
    let mut code = String::new();
    let mut domains = Vec::new();
    while i < bytes.len() {
        let (field, wire) = parse_key(bytes, &mut i)?;
        match (field, wire) {
            (1, 2) => code = String::from_utf8_lossy(&take_len(bytes, &mut i)?).into_owned(),
            (2, 2) => domains.push(parse_domain_rule(&take_len(bytes, &mut i)?)?),
            (_, w) => skip_field(bytes, &mut i, w)?,
        }
    }
    Ok(GeoSiteEntry { code, domains })
}

pub fn parse_geosite_dat(bytes: &[u8]) -> Result<Vec<GeoSiteEntry>, String> {
    let mut i = 0;
    let mut entries = Vec::new();
    while i < bytes.len() {
        let (field, wire) = parse_key(bytes, &mut i)?;
        match (field, wire) {
            (1, 2) => entries.push(parse_geosite_entry(&take_len(bytes, &mut i)?)?),
            (_, w) => skip_field(bytes, &mut i, w)?,
        }
    }
    Ok(entries)
}

/// Encode helpers used to build fixture `.dat` blobs in tests.
pub fn encode_varint(mut v: u64) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let mut b = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
    out
}

fn encode_key(field: u32, wire: u8) -> Vec<u8> {
    encode_varint(u64::from(field) << 3 | u64::from(wire))
}

fn encode_bytes(field: u32, bytes: &[u8]) -> Vec<u8> {
    let mut out = encode_key(field, 2);
    out.extend(encode_varint(bytes.len() as u64));
    out.extend_from_slice(bytes);
    out
}

fn encode_string(field: u32, s: &str) -> Vec<u8> {
    encode_bytes(field, s.as_bytes())
}

fn encode_var(field: u32, v: u64) -> Vec<u8> {
    let mut out = encode_key(field, 0);
    out.extend(encode_varint(v));
    out
}

pub fn encode_cidr(ip: IpAddr, prefix: u8) -> Vec<u8> {
    let raw = match ip {
        IpAddr::V4(v) => v.octets().to_vec(),
        IpAddr::V6(v) => v.octets().to_vec(),
    };
    let mut body = encode_bytes(1, &raw);
    body.extend(encode_var(2, u64::from(prefix)));
    body
}

pub fn encode_geoip_dat(entries: &[GeoIpEntry]) -> Vec<u8> {
    let mut out = Vec::new();
    for e in entries {
        let mut body = encode_string(1, &e.code);
        for c in &e.cidrs {
            body.extend(encode_bytes(2, &encode_cidr(c.ip, c.prefix)));
        }
        if e.inverse {
            body.extend(encode_var(3, 1));
        }
        out.extend(encode_bytes(1, &body));
    }
    out
}

pub fn encode_geosite_dat(entries: &[GeoSiteEntry]) -> Vec<u8> {
    let mut out = Vec::new();
    for e in entries {
        let mut body = encode_string(1, &e.code);
        for d in &e.domains {
            let typ = match d.kind {
                DomainType::Plain => 0,
                DomainType::Regex => 1,
                DomainType::Domain => 2,
                DomainType::Full => 3,
            };
            let mut rule = encode_var(1, typ);
            rule.extend(encode_string(2, &d.value));
            body.extend(encode_bytes(2, &rule));
        }
        out.extend(encode_bytes(1, &body));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn sample_db() -> GeoDatabase {
        let geoip = vec![
            GeoIpEntry {
                code: "CN".into(),
                cidrs: vec![Cidr {
                    ip: IpAddr::V4(Ipv4Addr::new(1, 2, 3, 0)),
                    prefix: 24,
                }],
                inverse: false,
            },
            GeoIpEntry {
                code: "PRIVATE".into(),
                cidrs: vec![Cidr {
                    ip: IpAddr::V4(Ipv4Addr::new(10, 0, 0, 0)),
                    prefix: 8,
                }],
                inverse: false,
            },
        ];
        let geosite = vec![
            GeoSiteEntry {
                code: "cn".into(),
                domains: vec![DomainRule {
                    kind: DomainType::Domain,
                    value: "cn".into(),
                }],
            },
            GeoSiteEntry {
                code: "google".into(),
                domains: vec![
                    DomainRule {
                        kind: DomainType::Domain,
                        value: "google.com".into(),
                    },
                    DomainRule {
                        kind: DomainType::Full,
                        value: "g.cn".into(),
                    },
                ],
            },
            GeoSiteEntry {
                code: "keyword".into(),
                domains: vec![DomainRule {
                    kind: DomainType::Plain,
                    value: "example".into(),
                }],
            },
        ];
        GeoDatabase { geoip, geosite }
    }

    #[test]
    fn roundtrip_geoip_and_match() {
        let db = sample_db();
        let bytes = encode_geoip_dat(&db.geoip);
        let parsed = parse_geoip_dat(&bytes).unwrap();
        assert_eq!(parsed, db.geoip);
        let hits = match_ip(&db, "1.2.3.9".parse().unwrap());
        assert!(hits.iter().any(|h| h.code == "CN"));
        assert!(match_ip(&db, "8.8.8.8".parse().unwrap()).is_empty());
        assert!(
            match_ip(&db, "10.1.2.3".parse().unwrap())
                .iter()
                .any(|h| h.code == "PRIVATE")
        );
    }

    #[test]
    fn roundtrip_geosite_and_match() {
        let db = sample_db();
        let bytes = encode_geosite_dat(&db.geosite);
        let parsed = parse_geosite_dat(&bytes).unwrap();
        assert_eq!(parsed, db.geosite);
        let hits = match_domain(&db, "www.google.com");
        assert!(hits.iter().any(|h| h.code == "google"));
        assert!(
            match_domain(&db, "google.com")
                .iter()
                .any(|h| h.code == "google")
        );
        assert!(match_domain(&db, "g.cn").iter().any(|h| h.code == "google"));
        assert!(
            match_domain(&db, "notgoogle.com")
                .iter()
                .all(|h| h.code != "google")
        );
        assert!(
            match_domain(&db, "foo.example.org")
                .iter()
                .any(|h| h.code == "keyword")
        );
        assert!(
            match_domain(&db, "www.baidu.cn")
                .iter()
                .any(|h| h.code == "cn")
        );
    }

    #[test]
    fn lookup_from_dat_bytes_on_disk() {
        let dir = std::env::temp_dir().join(format!(
            "devtools-geo-fix-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let db = sample_db();
        fs::write(geoip_path(&dir), encode_geoip_dat(&db.geoip)).unwrap();
        fs::write(geosite_path(&dir), encode_geosite_dat(&db.geosite)).unwrap();
        let loaded = load_database(&dir).unwrap();
        let ip = lookup(&loaded, "1.2.3.4").unwrap();
        assert!(ip.hits.iter().any(|h| h.code == "CN"));
        let dom = lookup(&loaded, "https://maps.google.com/x").unwrap();
        assert!(dom.hits.iter().any(|h| h.code == "google"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_files_are_graceful() {
        let dir = PathBuf::from("/tmp/devtools-geo-does-not-exist-xyz");
        let err = load_database(&dir).unwrap_err();
        assert!(err.contains("未找到数据文件"));
    }

    #[test]
    fn mirror_prefix_and_direct() {
        let url = GeoSource::Loyalsoldier.geoip_url();
        assert!(url.starts_with(
            "https://github.com/Loyalsoldier/v2ray-rules-dat/releases/latest/download/geoip.dat"
        ));
        assert_eq!(
            apply_mirror("https://gh-proxy.org", url),
            format!("https://gh-proxy.org/{url}")
        );
        assert_eq!(apply_mirror("", url), url);
        assert_eq!(
            apply_mirror("https://ghfast.top/", "https://example.com/x"),
            "https://example.com/x"
        );
        assert_eq!(
            GeoSource::V2fly.geosite_url(),
            "https://github.com/v2fly/domain-list-community/releases/latest/download/dlc.dat"
        );
    }

    #[test]
    fn expand_tilde_and_default_dir() {
        let dir = default_data_dir();
        assert!(dir.ends_with("devtools"));
        if let Some(home) = std::env::var_os("HOME") {
            assert_eq!(expand_path("~/foo"), PathBuf::from(home).join("foo"));
        }
    }
}
