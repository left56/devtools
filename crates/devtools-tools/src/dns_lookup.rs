//! DNS lookup and comparison. Network is contacted only on explicit run.
//!
//! The tool can query the machine's system resolver (what most apps use),
//! the nameservers listed in the OS config, public UDP resolvers, and DoH.
//! Comparing those paths is meant to catch the case where `nslookup` (or a
//! public server) answers but a webpage still fails, because the OS resolver,
//! a stub like systemd-resolved, `/etc/hosts`, or interception disagree.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::path::Path;
use std::time::{Duration, Instant};

use devtools_core::{Availability, Category, NetworkUse, ToolMeta, ids};

const UDP_TIMEOUT: Duration = Duration::from_secs(3);
const DOH_TIMEOUT: Duration = Duration::from_secs(5);

const PUBLIC_UDP: &[(&str, &str)] = &[
    ("1.1.1.1:53", "Cloudflare 1.1.1.1"),
    ("8.8.8.8:53", "Google 8.8.8.8"),
    ("223.5.5.5:53", "AliDNS 223.5.5.5"),
];

const DOH_ENDPOINTS: &[(&str, &str)] = &[
    ("https://cloudflare-dns.com/dns-query", "DoH · Cloudflare"),
    ("https://dns.google/resolve", "DoH · Google"),
    ("https://dns.alidns.com/resolve", "DoH · AliDNS"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordKind {
    /// A and AAAA together (default).
    Address,
    A,
    Aaaa,
    Cname,
    Mx,
    Txt,
    Ns,
}

impl RecordKind {
    pub const ALL: [Self; 7] = [
        Self::Address,
        Self::A,
        Self::Aaaa,
        Self::Cname,
        Self::Mx,
        Self::Txt,
        Self::Ns,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Address => "A/AAAA",
            Self::A => "A",
            Self::Aaaa => "AAAA",
            Self::Cname => "CNAME",
            Self::Mx => "MX",
            Self::Txt => "TXT",
            Self::Ns => "NS",
        }
    }

    fn qtypes(self) -> &'static [u16] {
        match self {
            Self::Address => &[1, 28],
            Self::A => &[1],
            Self::Aaaa => &[28],
            Self::Cname => &[5],
            Self::Mx => &[15],
            Self::Txt => &[16],
            Self::Ns => &[2],
        }
    }

    fn system_supported(self) -> bool {
        matches!(self, Self::Address | Self::A | Self::Aaaa)
    }
}

fn qtype_name(qtype: u16) -> &'static str {
    match qtype {
        1 => "A",
        2 => "NS",
        5 => "CNAME",
        15 => "MX",
        16 => "TXT",
        28 => "AAAA",
        _ => "?",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsError {
    pub message: String,
}

impl fmt::Display for DnsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for DnsError {}

fn err(msg: impl Into<String>) -> DnsError {
    DnsError {
        message: msg.into(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsResult {
    pub name: String,
    pub kind: RecordKind,
    pub addresses: Vec<IpAddr>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolverInfo {
    pub nameservers: Vec<String>,
    pub search: Vec<String>,
    pub source: String,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodResult {
    pub method: String,
    pub answers: Vec<(String, String)>, // (type, data)
    pub error: Option<String>,
    pub latency_ms: u128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareResult {
    pub name: String,
    pub kind: RecordKind,
    pub system: ResolverInfo,
    pub results: Vec<MethodResult>,
    pub mismatch: bool,
    pub notes: Vec<String>,
}

pub fn meta() -> ToolMeta {
    ToolMeta {
        id: ids::DNS_LOOKUP,
        name: "DNS Lookup",
        category: Category::Web,
        summary: "对比本机系统解析、配置的 DNS 服务器、公共 DNS 与 DoH。打开工具不会联网。",
        keywords: &[
            "dns", "lookup", "resolve", "doh", "nslookup", "a", "aaaa", "域名", "联网",
        ],
        network: NetworkUse::Explicit,
        availability: Availability::Ready,
    }
}

/// Validate the hostname / name without contacting the network.
pub fn prepare_name(input: &str) -> Result<String, DnsError> {
    let raw = input.trim();
    if raw.is_empty() {
        return Err(err("主机名为空"));
    }
    if let Ok(url) = url::Url::parse(raw)
        && (url.scheme() == "http" || url.scheme() == "https")
        && let Some(host) = url.host_str()
    {
        return prepare_name(host);
    }
    let name = raw.trim_end_matches('.').to_owned();
    if name.is_empty() {
        return Err(err("主机名为空"));
    }
    if name.contains(char::is_whitespace) {
        return Err(err("主机名不能包含空白"));
    }
    if name.contains('/') {
        return Err(err("请输入主机名，不要粘贴带路径的 URL"));
    }
    // Allow IPv6 literals; reject other colon uses (e.g. https host:port already stripped).
    if name.contains(':') && name.parse::<Ipv6Addr>().is_err() && !looks_like_hostport_ipv4(&name) {
        return Err(err("请输入主机名，不要粘贴带路径的 URL"));
    }
    if name.len() > 253 {
        return Err(err("主机名过长"));
    }
    Ok(name.trim_end_matches('.').to_owned())
}

fn looks_like_hostport_ipv4(s: &str) -> bool {
    let Some((host, port)) = s.rsplit_once(':') else {
        return false;
    };
    host.parse::<Ipv4Addr>().is_ok() && port.parse::<u16>().is_ok()
}

/// Live lookup via the system resolver. Explicit run only.
pub fn lookup(name: &str, kind: RecordKind) -> Result<DnsResult, DnsError> {
    let name = prepare_name(name)?;
    if !kind.system_supported() {
        return Err(err("系统解析器仅支持 A/AAAA"));
    }
    let ips = system_lookup(&name, kind)?;
    if ips.is_empty() {
        return Err(err("没有返回任何地址"));
    }
    Ok(DnsResult {
        name,
        kind,
        addresses: ips,
    })
}

fn system_lookup(name: &str, kind: RecordKind) -> Result<Vec<IpAddr>, DnsError> {
    let ips = dns_lookup::lookup_host(name).map_err(|e| err(format!("解析失败：{e}")))?;
    let filtered: Vec<IpAddr> = ips
        .into_iter()
        .filter(|ip| match kind {
            RecordKind::A => ip.is_ipv4(),
            RecordKind::Aaaa => ip.is_ipv6(),
            _ => true,
        })
        .collect();
    Ok(filtered)
}

/// Parse a resolv.conf-style text blob (no I/O).
pub fn parse_resolv_conf(text: &str, source: &str) -> ResolverInfo {
    let mut nameservers = Vec::new();
    let mut search = Vec::new();
    let mut notes = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else { continue };
        match key {
            "nameserver" => {
                if let Some(ns) = parts.next() {
                    nameservers.push(ns.to_owned());
                }
            }
            "search" | "domain" => {
                for item in parts {
                    if !item.is_empty() {
                        search.push(item.to_owned());
                    }
                }
            }
            "options" => {
                let opts: Vec<&str> = parts.collect();
                if !opts.is_empty() {
                    notes.push(format!("options {}", opts.join(" ")));
                }
            }
            _ => {}
        }
    }
    for ns in &nameservers {
        if is_stub_resolver(ns) {
            notes.push(format!(
                "{ns} 看起来是本机 DNS 桩（如 systemd-resolved / mDNSResponder）。系统解析器走它，但 nslookup 指定的公共服务器可能给出不同结果。"
            ));
        }
    }
    ResolverInfo {
        nameservers,
        search,
        source: source.to_owned(),
        notes,
    }
}

pub fn is_stub_resolver(ns: &str) -> bool {
    matches!(
        ns.trim(),
        "127.0.0.53" | "127.0.0.1" | "::1" | "127.0.0.54" | "fe80::1"
    ) || ns.starts_with("127.")
}

/// Read the machine's configured DNS (resolv.conf, and systemd upstream when present).
pub fn system_resolver_info() -> ResolverInfo {
    let primary = Path::new("/etc/resolv.conf");
    let mut info = match std::fs::read_to_string(primary) {
        Ok(text) => parse_resolv_conf(&text, "/etc/resolv.conf"),
        Err(_) => ResolverInfo {
            nameservers: Vec::new(),
            search: Vec::new(),
            source: "/etc/resolv.conf（无法读取）".into(),
            notes: vec!["无法读取 /etc/resolv.conf".into()],
        },
    };

    let upstream = Path::new("/run/systemd/resolve/resolv.conf");
    if upstream.exists()
        && let Ok(text) = std::fs::read_to_string(upstream)
    {
        let extra = parse_resolv_conf(&text, "/run/systemd/resolve/resolv.conf");
        if !extra.nameservers.is_empty() && extra.nameservers != info.nameservers {
            info.notes.push(format!(
                "systemd-resolved 上游：{}",
                extra.nameservers.join(", ")
            ));
            for ns in extra.nameservers {
                if !info.nameservers.contains(&ns) {
                    info.nameservers.push(ns);
                }
            }
            if info.source == "/etc/resolv.conf" {
                info.source = "/etc/resolv.conf + systemd-resolved 上游".into();
            }
        }
    }

    if let Some(scutil) = scutil_nameservers() {
        for ns in scutil {
            if !info.nameservers.contains(&ns) {
                info.notes.push(format!("scutil 还列出了 {ns}"));
                info.nameservers.push(ns);
            }
        }
    }

    if info.nameservers.is_empty() {
        info.notes
            .push("没有从系统配置读到 nameserver，将只比较系统解析器、公共 DNS 与 DoH。".into());
    }
    info
}

fn scutil_nameservers() -> Option<Vec<String>> {
    let output = std::process::Command::new("scutil")
        .arg("--dns")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut servers = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("nameserver[")
            && let Some((_, value)) = rest.split_once(':')
        {
            let ns = value.trim().to_owned();
            if !ns.is_empty() && !servers.contains(&ns) {
                servers.push(ns);
            }
        }
    }
    if servers.is_empty() {
        None
    } else {
        Some(servers)
    }
}

pub fn parse_custom_server(input: &str) -> Result<Option<SocketAddr>, DnsError> {
    let t = input.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if let Ok(addr) = t.parse::<SocketAddr>() {
        return Ok(Some(addr));
    }
    if let Ok(ip) = t.parse::<IpAddr>() {
        return Ok(Some(SocketAddr::new(ip, 53)));
    }
    // host:port
    let with_port = if t.contains(':') {
        t.to_owned()
    } else {
        format!("{t}:53")
    };
    with_port
        .to_socket_addrs()
        .ok()
        .and_then(|mut it| it.next())
        .map(Some)
        .ok_or_else(|| err(format!("无效的 DNS 服务器：{t}")))
}

/// Compare the system resolver, configured nameservers, public UDP DNS, and DoH.
pub fn compare(
    name: &str,
    kind: RecordKind,
    custom_server: &str,
) -> Result<CompareResult, DnsError> {
    let name = prepare_name(name)?;
    let custom = parse_custom_server(custom_server)?;
    let system = system_resolver_info();

    let mut jobs: Vec<(String, QueryJob)> = Vec::new();
    if kind.system_supported() {
        jobs.push(("系统解析器（getaddrinfo）".into(), QueryJob::System));
    }
    let mut seen = std::collections::BTreeSet::new();
    for ns in &system.nameservers {
        if seen.insert(ns.clone())
            && let Ok(Some(addr)) = parse_custom_server(ns)
        {
            jobs.push((format!("系统 DNS {ns}"), QueryJob::Udp(addr)));
        }
    }
    for (addr, label) in PUBLIC_UDP {
        if let Ok(Some(sock)) = parse_custom_server(addr) {
            jobs.push(((*label).to_string(), QueryJob::Udp(sock)));
        }
    }
    for (url, label) in DOH_ENDPOINTS {
        jobs.push(((*label).to_string(), QueryJob::Doh((*url).to_string())));
    }
    if let Some(addr) = custom {
        jobs.push((format!("指定服务器 {addr}"), QueryJob::Udp(addr)));
    }

    let qtypes: Vec<u16> = kind.qtypes().to_vec();
    let handles: Vec<_> = jobs
        .into_iter()
        .map(|(label, job)| {
            let host = name.clone();
            let qtypes = qtypes.clone();
            std::thread::spawn(move || (label, run_job(&host, &qtypes, job)))
        })
        .collect();

    let mut results = Vec::new();
    for handle in handles {
        match handle.join() {
            Ok((label, method)) => results.push(MethodResult {
                method: label,
                answers: method.answers,
                error: method.error,
                latency_ms: method.latency_ms,
            }),
            Err(_) => results.push(MethodResult {
                method: "（线程失败）".into(),
                answers: Vec::new(),
                error: Some("查询线程崩溃".into()),
                latency_ms: 0,
            }),
        }
    }

    let notes = diagnose(&system, &results, kind);
    let mismatch = results_disagree(&results);
    Ok(CompareResult {
        name,
        kind,
        system,
        results,
        mismatch,
        notes,
    })
}

#[derive(Clone)]
enum QueryJob {
    System,
    Udp(SocketAddr),
    Doh(String),
}

struct RawMethod {
    answers: Vec<(String, String)>,
    error: Option<String>,
    latency_ms: u128,
}

fn run_job(name: &str, qtypes: &[u16], job: QueryJob) -> RawMethod {
    let started = Instant::now();
    let result = match job {
        QueryJob::System => system_job(name, qtypes),
        QueryJob::Udp(addr) => udp_job(name, qtypes, addr),
        QueryJob::Doh(url) => doh_job(name, qtypes, &url),
    };
    let latency_ms = started.elapsed().as_millis();
    match result {
        Ok(answers) if answers.is_empty() => RawMethod {
            answers,
            error: Some("没有返回记录".into()),
            latency_ms,
        },
        Ok(answers) => RawMethod {
            answers,
            error: None,
            latency_ms,
        },
        Err(e) => RawMethod {
            answers: Vec::new(),
            error: Some(e.message),
            latency_ms,
        },
    }
}

fn system_job(name: &str, qtypes: &[u16]) -> Result<Vec<(String, String)>, DnsError> {
    let want_a = qtypes.contains(&1);
    let want_aaaa = qtypes.contains(&28);
    let kind = if want_a && want_aaaa {
        RecordKind::Address
    } else if want_a {
        RecordKind::A
    } else if want_aaaa {
        RecordKind::Aaaa
    } else {
        return Err(err("系统解析器仅支持 A/AAAA"));
    };
    let ips = system_lookup(name, kind)?;
    Ok(ips
        .into_iter()
        .map(|ip| {
            let kind = if ip.is_ipv4() { "A" } else { "AAAA" };
            (kind.to_string(), ip.to_string())
        })
        .collect())
}

fn udp_job(
    name: &str,
    qtypes: &[u16],
    server: SocketAddr,
) -> Result<Vec<(String, String)>, DnsError> {
    let mut answers = Vec::new();
    for qtype in qtypes {
        answers.extend(udp_query(name, *qtype, server)?);
    }
    Ok(answers)
}

fn doh_job(name: &str, qtypes: &[u16], endpoint: &str) -> Result<Vec<(String, String)>, DnsError> {
    let mut answers = Vec::new();
    for qtype in qtypes {
        answers.extend(doh_query(name, *qtype, endpoint)?);
    }
    Ok(answers)
}

pub fn encode_query(id: u16, name: &str, qtype: u16) -> Result<Vec<u8>, DnsError> {
    let mut buf = Vec::new();
    buf.extend_from_slice(&id.to_be_bytes());
    buf.extend_from_slice(&0x0100u16.to_be_bytes());
    buf.extend_from_slice(&1u16.to_be_bytes());
    buf.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    for label in name.split('.') {
        if label.is_empty() {
            continue;
        }
        if label.len() > 63 {
            return Err(err("主机名标签过长"));
        }
        buf.push(label.len() as u8);
        buf.extend_from_slice(label.as_bytes());
    }
    buf.push(0);
    buf.extend_from_slice(&qtype.to_be_bytes());
    buf.extend_from_slice(&1u16.to_be_bytes());
    Ok(buf)
}

pub fn decode_answers(msg: &[u8]) -> Result<Vec<(String, String)>, DnsError> {
    if msg.len() < 12 {
        return Err(err("DNS 响应过短"));
    }
    let flags = u16::from_be_bytes([msg[2], msg[3]]);
    let rcode = flags & 0x000F;
    if rcode != 0 {
        let label = match rcode {
            1 => "FORMERR",
            2 => "SERVFAIL",
            3 => "NXDOMAIN",
            4 => "NOTIMP",
            5 => "REFUSED",
            _ => "错误",
        };
        return Err(err(format!("DNS {label}（rcode {rcode}）")));
    }
    let qd = u16::from_be_bytes([msg[4], msg[5]]) as usize;
    let an = u16::from_be_bytes([msg[6], msg[7]]) as usize;
    let mut i = 12;
    for _ in 0..qd {
        let (_, next) = read_name(msg, i)?;
        i = next.checked_add(4).ok_or_else(|| err("DNS 响应截断"))?;
        if i > msg.len() {
            return Err(err("DNS 响应截断"));
        }
    }
    let mut answers = Vec::new();
    for _ in 0..an {
        let (_, next) = read_name(msg, i)?;
        if next + 10 > msg.len() {
            return Err(err("DNS 响应截断"));
        }
        let typ = u16::from_be_bytes([msg[next], msg[next + 1]]);
        let rdlen = u16::from_be_bytes([msg[next + 8], msg[next + 9]]) as usize;
        let rdata_at = next + 10;
        let end = rdata_at
            .checked_add(rdlen)
            .ok_or_else(|| err("DNS 响应截断"))?;
        if end > msg.len() {
            return Err(err("DNS 响应截断"));
        }
        let data = format_rdata(msg, typ, rdata_at, end)?;
        answers.push((qtype_name(typ).to_string(), data));
        i = end;
    }
    Ok(answers)
}

fn read_name(msg: &[u8], mut i: usize) -> Result<(String, usize), DnsError> {
    let mut labels = Vec::new();
    let mut jumped = false;
    let mut return_at = i;
    let mut hops = 0;
    loop {
        if i >= msg.len() {
            return Err(err("DNS 名称截断"));
        }
        let len = msg[i];
        if len & 0xC0 == 0xC0 {
            if i + 1 >= msg.len() {
                return Err(err("DNS 名称指针截断"));
            }
            let ptr = (((len as usize) & 0x3F) << 8) | msg[i + 1] as usize;
            if !jumped {
                return_at = i + 2;
                jumped = true;
            }
            i = ptr;
            hops += 1;
            if hops > 16 {
                return Err(err("DNS 名称指针循环"));
            }
            continue;
        }
        if len & 0xC0 != 0 {
            return Err(err("DNS 名称编码无效"));
        }
        i += 1;
        if len == 0 {
            break;
        }
        let end = i + len as usize;
        if end > msg.len() {
            return Err(err("DNS 名称截断"));
        }
        let label = std::str::from_utf8(&msg[i..end]).map_err(|_| err("DNS 名称非 UTF-8"))?;
        labels.push(label.to_string());
        i = end;
        if !jumped {
            return_at = i;
        }
    }
    Ok((labels.join("."), if jumped { return_at } else { i }))
}

fn format_rdata(msg: &[u8], typ: u16, start: usize, end: usize) -> Result<String, DnsError> {
    let rdata = &msg[start..end];
    match typ {
        1 if rdata.len() == 4 => {
            Ok(Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3]).to_string())
        }
        28 if rdata.len() == 16 => {
            let mut oct = [0u8; 16];
            oct.copy_from_slice(rdata);
            Ok(Ipv6Addr::from(oct).to_string())
        }
        2 | 5 => Ok(read_name(msg, start)?.0),
        15 if rdata.len() >= 3 => {
            let pref = u16::from_be_bytes([rdata[0], rdata[1]]);
            let (ex, _) = read_name(msg, start + 2)?;
            Ok(format!("{pref} {ex}"))
        }
        16 => Ok(decode_txt(rdata)),
        _ => Ok(format!("（类型 {typ}，{} 字节）", rdata.len())),
    }
}

fn decode_txt(mut rdata: &[u8]) -> String {
    let mut parts = Vec::new();
    while !rdata.is_empty() {
        let len = rdata[0] as usize;
        if 1 + len > rdata.len() {
            parts.push(String::from_utf8_lossy(&rdata[1..]).into_owned());
            break;
        }
        parts.push(String::from_utf8_lossy(&rdata[1..1 + len]).into_owned());
        rdata = &rdata[1 + len..];
    }
    parts.join("")
}

fn udp_query(
    name: &str,
    qtype: u16,
    server: SocketAddr,
) -> Result<Vec<(String, String)>, DnsError> {
    let id = 0x4454;
    let query = encode_query(id, name, qtype)?;
    let bind = if server.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let sock = UdpSocket::bind(bind).map_err(|e| err(format!("无法绑定 UDP：{e}")))?;
    sock.set_read_timeout(Some(UDP_TIMEOUT))
        .map_err(|e| err(format!("设置超时失败：{e}")))?;
    sock.send_to(&query, server)
        .map_err(|e| err(format!("发送失败（{server}）：{e}")))?;
    let mut buf = [0u8; 2048];
    let (n, _) = sock
        .recv_from(&mut buf)
        .map_err(|e| err(format!("等待 {server} 响应超时或失败：{e}")))?;
    decode_answers(&buf[..n])
}

pub fn parse_doh_json(text: &str) -> Result<Vec<(String, String)>, DnsError> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| err(format!("DoH JSON 无效：{e}")))?;
    let status = value.get("Status").and_then(|v| v.as_u64()).unwrap_or(0);
    if status != 0 {
        let label = match status {
            1 => "FORMERR",
            2 => "SERVFAIL",
            3 => "NXDOMAIN",
            4 => "NOTIMP",
            5 => "REFUSED",
            _ => "错误",
        };
        return Err(err(format!("DoH {label}（Status {status}）")));
    }
    let mut answers = Vec::new();
    if let Some(list) = value.get("Answer").and_then(|v| v.as_array()) {
        for item in list {
            let typ = item.get("type").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
            let data = item
                .get("data")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !data.is_empty() {
                answers.push((qtype_name(typ).to_string(), data));
            }
        }
    }
    Ok(answers)
}

fn doh_query(name: &str, qtype: u16, endpoint: &str) -> Result<Vec<(String, String)>, DnsError> {
    let typ = qtype_name(qtype);
    let url = format!("{endpoint}?name={name}&type={typ}");
    let agent = ureq::AgentBuilder::new()
        .timeout(DOH_TIMEOUT)
        .user_agent("devtools-dns/0.3.0")
        .build();
    let resp = agent
        .get(&url)
        .set("Accept", "application/dns-json")
        .call()
        .map_err(|e| err(format!("DoH 请求失败：{e}")))?;
    let text = resp
        .into_string()
        .map_err(|e| err(format!("读取 DoH 响应失败：{e}")))?;
    parse_doh_json(&text)
}

fn normalize_answer(kind: &str, data: &str) -> (String, String) {
    let data = data.trim().trim_end_matches('.').to_ascii_lowercase();
    (kind.to_ascii_uppercase(), data)
}

fn answer_set(result: &MethodResult) -> Option<std::collections::BTreeSet<(String, String)>> {
    if result.error.is_some() {
        return None;
    }
    Some(
        result
            .answers
            .iter()
            .map(|(k, v)| normalize_answer(k, v))
            .collect(),
    )
}

pub fn results_disagree(results: &[MethodResult]) -> bool {
    let sets: Vec<_> = results.iter().filter_map(answer_set).collect();
    if sets.len() < 2 {
        return false;
    }
    let first = &sets[0];
    sets.iter().any(|s| s != first)
}

fn diagnose(system: &ResolverInfo, results: &[MethodResult], kind: RecordKind) -> Vec<String> {
    let mut notes = system.notes.clone();
    if !kind.system_supported() {
        notes.push("系统解析器（getaddrinfo）只能查 A/AAAA，其他类型仅比较 UDP / DoH。".into());
    }
    let ok: Vec<_> = results.iter().filter(|r| r.error.is_none()).collect();
    let fail: Vec<_> = results.iter().filter(|r| r.error.is_some()).collect();
    if results_disagree(results) {
        notes.push(
            "各解析路径给出的记录不一致。网页打不开时，优先以「系统解析器」为准（大多数应用走它），并核对本机 hosts、公司 DNS 或是否存在劫持。".into(),
        );
        if let (Some(sys), Some(doh)) = (
            results
                .iter()
                .find(|r| r.method.starts_with("系统解析器") && r.error.is_none()),
            results
                .iter()
                .find(|r| r.method.starts_with("DoH") && r.error.is_none()),
        ) {
            let a = answer_set(sys);
            let b = answer_set(doh);
            if a != b {
                notes.push(
                    "系统解析器与 DoH 不一致：可能是本地 DNS / hosts 与公共解析不同，或 UDP/53 被篡改（DoH 通常能绕过对 53 端口的拦截）。".into(),
                );
            }
        }
    } else if ok.len() >= 2 {
        notes.push(
            "已比较的解析路径结果一致。若网页仍打不开，更可能是 HTTP/HTTPS 被拦截、证书问题、IPv6 不通或路由，而不是 DNS。".into(),
        );
    }
    if !fail.is_empty() && !ok.is_empty() {
        notes.push(format!(
            "有 {} 条路径失败（超时、被拒或无记录），其余成功。这本身也是一种不一致。",
            fail.len()
        ));
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_is_explicit() {
        let m = meta();
        assert_eq!(m.id, ids::DNS_LOOKUP);
        assert_eq!(m.network, NetworkUse::Explicit);
    }

    #[test]
    fn prepare_rejects_empty_and_urlish() {
        assert!(prepare_name("").is_err());
        assert!(prepare_name("https://example.com/path").is_ok());
        assert_eq!(
            prepare_name("https://example.com/path").unwrap(),
            "example.com"
        );
        assert_eq!(prepare_name("example.com.").unwrap(), "example.com");
        assert!(prepare_name("example.com").is_ok());
        assert!(prepare_name("localhost").is_ok());
    }

    #[test]
    fn parse_resolv_extracts_servers_and_stub_note() {
        let text =
            "nameserver 127.0.0.53\nnameserver 1.1.1.1\nsearch lan\noptions edns0 trust-ad\n";
        let info = parse_resolv_conf(text, "/etc/resolv.conf");
        assert_eq!(info.nameservers, vec!["127.0.0.53", "1.1.1.1"]);
        assert_eq!(info.search, vec!["lan"]);
        assert!(info.notes.iter().any(|n| n.contains("DNS 桩")));
        assert!(is_stub_resolver("127.0.0.53"));
        assert!(!is_stub_resolver("8.8.8.8"));
    }

    #[test]
    fn encode_query_has_header_and_labels() {
        let q = encode_query(0x1234, "www.example.com", 1).unwrap();
        assert_eq!(&q[0..2], &[0x12, 0x34]);
        assert_eq!(&q[2..4], &[0x01, 0x00]);
        // labels: 3 www 7 example 3 com 0
        assert_eq!(q[12], 3);
        assert_eq!(&q[13..16], b"www");
        assert_eq!(q[16], 7);
    }

    #[test]
    fn decode_answers_a_record_with_pointer() {
        // Hand-built response for example.com A 93.184.216.34 with a pointer to the question name.
        let mut msg = encode_query(0x1234, "example.com", 1).unwrap();
        msg[2] = 0x81;
        msg[3] = 0x80;
        msg[6] = 0;
        msg[7] = 1; // ANCOUNT
        // name pointer to offset 12, type A, class IN, ttl 60, rdlen 4, rdata
        msg.extend_from_slice(&[0xC0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 34]);
        let answers = decode_answers(&msg).unwrap();
        assert_eq!(
            answers,
            vec![("A".to_string(), "93.184.216.34".to_string())]
        );
    }

    #[test]
    fn decode_nxdomain() {
        let mut msg = encode_query(0x1, "missing.example", 1).unwrap();
        msg[2] = 0x81;
        msg[3] = 0x83; // NXDOMAIN
        assert!(
            decode_answers(&msg)
                .unwrap_err()
                .message
                .contains("NXDOMAIN")
        );
    }

    #[test]
    fn parse_doh_json_answers() {
        let json = r#"{"Status":0,"Answer":[{"name":"example.com.","type":1,"TTL":30,"data":"93.184.216.34"},{"name":"example.com.","type":28,"data":"2606:2800:220:1:248:1893:25c8:1946"}]}"#;
        let rows = parse_doh_json(json).unwrap();
        assert_eq!(rows[0], ("A".into(), "93.184.216.34".into()));
        assert_eq!(rows[1].0, "AAAA");
    }

    #[test]
    fn parse_doh_json_nxdomain() {
        let err = parse_doh_json(r#"{"Status":3}"#).unwrap_err();
        assert!(err.message.contains("NXDOMAIN"));
    }

    #[test]
    fn disagree_detects_mismatch_and_ignores_failures() {
        let a = MethodResult {
            method: "系统解析器（getaddrinfo）".into(),
            answers: vec![("A".into(), "1.2.3.4".into())],
            error: None,
            latency_ms: 1,
        };
        let b = MethodResult {
            method: "DoH · Cloudflare".into(),
            answers: vec![("A".into(), "1.2.3.5".into())],
            error: None,
            latency_ms: 1,
        };
        let fail = MethodResult {
            method: "UDP".into(),
            answers: Vec::new(),
            error: Some("timeout".into()),
            latency_ms: 1,
        };
        assert!(results_disagree(&[a.clone(), b.clone()]));
        assert!(!results_disagree(&[a.clone(), a.clone()]));
        assert!(!results_disagree(&[a.clone(), fail]));
        // trailing dot / case should not count as a mismatch
        let c = MethodResult {
            method: "DoH".into(),
            answers: vec![("a".into(), "1.2.3.4.".into())],
            error: None,
            latency_ms: 1,
        };
        assert!(!results_disagree(&[a, c]));
    }

    #[test]
    fn parse_custom_server_ip_and_empty() {
        assert!(parse_custom_server("").unwrap().is_none());
        let addr = parse_custom_server("8.8.8.8").unwrap().unwrap();
        assert_eq!(addr, "8.8.8.8:53".parse().unwrap());
        let addr = parse_custom_server("1.1.1.1:5353").unwrap().unwrap();
        assert_eq!(addr.port(), 5353);
        assert!(parse_custom_server("not a server!!").is_err());
    }

    #[test]
    fn localhost_lookup_smoke() {
        let result = lookup("localhost", RecordKind::Address).unwrap();
        assert!(!result.addresses.is_empty());
        assert!(
            result
                .addresses
                .iter()
                .any(|ip| ip.is_loopback() || matches!(ip, IpAddr::V4(v) if v.octets()[0] == 127))
        );
    }
}
