//! Aggregate a list of IPv4/IPv6 addresses (and CIDRs) into a minimal covering set.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use devtools_core::{Availability, Category, NetworkUse, ToolMeta, ids};

pub fn meta() -> ToolMeta {
    ToolMeta {
        id: ids::IP_AGGREGATE,
        name: "IP aggregate",
        category: Category::Web,
        summary: "将 IPv4/IPv6 地址列表聚合成尽量少的 CIDR，并给出最小包围前缀。",
        keywords: &[
            "ip",
            "cidr",
            "aggregate",
            "summarize",
            "prefix",
            "聚合",
            "合并",
            "掩码",
        ],
        network: NetworkUse::Offline,
        availability: Availability::Ready,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefix {
    pub addr: IpAddr,
    pub len: u8,
}

impl Prefix {
    pub fn v4(addr: u32, len: u8) -> Self {
        Self {
            addr: IpAddr::V4(Ipv4Addr::from(addr)),
            len,
        }
    }

    pub fn v6(addr: u128, len: u8) -> Self {
        Self {
            addr: IpAddr::V6(Ipv6Addr::from(addr)),
            len,
        }
    }

    pub fn to_string(&self) -> String {
        format!("{}/{}", self.addr, self.len)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregateResult {
    pub v4_prefixes: Vec<Prefix>,
    pub v6_prefixes: Vec<Prefix>,
    pub v4_enclosing: Option<Prefix>,
    pub v6_enclosing: Option<Prefix>,
    pub v4_input_count: usize,
    pub v6_input_count: usize,
    pub v4_enclosing_extra: bool,
    pub v6_enclosing_extra: bool,
    pub errors: Vec<String>,
}

impl AggregateResult {
    pub fn to_rows(&self) -> Vec<(&'static str, String)> {
        let mut rows = Vec::new();
        if !self.errors.is_empty() {
            for err in &self.errors {
                rows.push(("忽略", err.clone()));
            }
        }
        if self.v4_input_count == 0 && self.v6_input_count == 0 {
            if rows.is_empty() {
                rows.push(("说明", "请粘贴 IP 或 CIDR，每行一条，也可用逗号分隔".into()));
            }
            return rows;
        }
        if self.v4_input_count > 0 {
            rows.push(("IPv4 输入", format!("{} 个前缀/地址", self.v4_input_count)));
            rows.push((
                "IPv4 聚合",
                format!("{} 段（精确覆盖，不含额外地址）", self.v4_prefixes.len()),
            ));
            for p in &self.v4_prefixes {
                rows.push(("IPv4 CIDR", p.to_string()));
            }
            if let Some(enc) = &self.v4_enclosing {
                let note = if self.v4_enclosing_extra {
                    format!("{}（含空洞，覆盖了未给出的地址）", enc.to_string())
                } else {
                    format!("{}（与聚合结果相同）", enc.to_string())
                };
                rows.push(("IPv4 最小包围", note));
            }
        }
        if self.v6_input_count > 0 {
            rows.push(("IPv6 输入", format!("{} 个前缀/地址", self.v6_input_count)));
            rows.push((
                "IPv6 聚合",
                format!("{} 段（精确覆盖，不含额外地址）", self.v6_prefixes.len()),
            ));
            for p in &self.v6_prefixes {
                rows.push(("IPv6 CIDR", p.to_string()));
            }
            if let Some(enc) = &self.v6_enclosing {
                let note = if self.v6_enclosing_extra {
                    format!("{}（含空洞，覆盖了未给出的地址）", enc.to_string())
                } else {
                    format!("{}（与聚合结果相同）", enc.to_string())
                };
                rows.push(("IPv6 最小包围", note));
            }
        }
        rows
    }
}

pub fn convert_all(input: &str) -> Result<Vec<(&'static str, String)>, String> {
    let result = aggregate(input);
    if result.v4_input_count == 0 && result.v6_input_count == 0 && !result.errors.is_empty() {
        return Err(result.errors.join("；"));
    }
    if result.v4_input_count == 0 && result.v6_input_count == 0 {
        return Err("请粘贴 IP 或 CIDR，每行一条".into());
    }
    Ok(result.to_rows())
}

pub fn aggregate(input: &str) -> AggregateResult {
    let mut v4: Vec<(u32, u8)> = Vec::new();
    let mut v6: Vec<(u128, u8)> = Vec::new();
    let mut errors = Vec::new();
    for token in tokenize(input) {
        match parse_token(&token) {
            Ok(Parsed::V4(list)) => v4.extend(list),
            Ok(Parsed::V6(list)) => v6.extend(list),
            Err(e) => errors.push(e),
        }
    }
    let v4_input_count = v4.len();
    let v6_input_count = v6.len();
    let v4_prefixes = aggregate_u32(&mut v4);
    let v6_prefixes = aggregate_u128(&mut v6);
    let v4_enclosing = enclosing_u32(&v4_prefixes);
    let v6_enclosing = enclosing_u128(&v6_prefixes);
    let v4_enclosing_extra = v4_enclosing
        .map(|enc| v4_prefixes != vec![enc])
        .unwrap_or(false);
    let v6_enclosing_extra = v6_enclosing
        .map(|enc| v6_prefixes != vec![enc])
        .unwrap_or(false);
    AggregateResult {
        v4_prefixes: v4_prefixes
            .into_iter()
            .map(|(a, l)| Prefix::v4(a, l))
            .collect(),
        v6_prefixes: v6_prefixes
            .into_iter()
            .map(|(a, l)| Prefix::v6(a, l))
            .collect(),
        v4_enclosing: v4_enclosing.map(|(a, l)| Prefix::v4(a, l)),
        v6_enclosing: v6_enclosing.map(|(a, l)| Prefix::v6(a, l)),
        v4_input_count,
        v6_input_count,
        v4_enclosing_extra,
        v6_enclosing_extra,
        errors,
    }
}

enum Parsed {
    V4(Vec<(u32, u8)>),
    V6(Vec<(u128, u8)>),
}

pub fn tokenize(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in input.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        for part in line.split(|c: char| c == ',' || c.is_ascii_whitespace()) {
            let part = part.trim();
            if !part.is_empty() && !part.starts_with('#') {
                out.push(part.to_owned());
            }
        }
    }
    out
}

fn parse_token(token: &str) -> Result<Parsed, String> {
    if let Some((a, b)) = split_hyphen_range(token) {
        return parse_range(a, b);
    }
    if let Some((addr, prefix)) = token.split_once('/') {
        return parse_cidr(addr, prefix);
    }
    parse_host(token)
}

fn split_hyphen_range(s: &str) -> Option<(&str, &str)> {
    for (i, ch) in s.char_indices() {
        if ch == '-' && i > 0 {
            let left = &s[..i];
            let right = &s[i + 1..];
            if left.parse::<IpAddr>().is_ok() && right.parse::<IpAddr>().is_ok() {
                return Some((left, right));
            }
        }
    }
    None
}

fn parse_host(token: &str) -> Result<Parsed, String> {
    match token.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => Ok(Parsed::V4(vec![(u32::from(ip), 32)])),
        Ok(IpAddr::V6(ip)) => Ok(Parsed::V6(vec![(u128::from(ip), 128)])),
        Err(_) => Err(format!("无法解析：{token}")),
    }
}

fn parse_cidr(addr: &str, prefix: &str) -> Result<Parsed, String> {
    let prefix: u8 = prefix.parse().map_err(|_| format!("无效前缀：{prefix}"))?;
    match addr.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            if prefix > 32 {
                return Err(format!("IPv4 前缀须为 0–32：{addr}/{prefix}"));
            }
            let mask = mask_u32(prefix);
            Ok(Parsed::V4(vec![(u32::from(ip) & mask, prefix)]))
        }
        Ok(IpAddr::V6(ip)) => {
            if prefix > 128 {
                return Err(format!("IPv6 前缀须为 0–128：{addr}/{prefix}"));
            }
            let mask = mask_u128(prefix);
            Ok(Parsed::V6(vec![(u128::from(ip) & mask, prefix)]))
        }
        Err(_) => Err(format!("无法解析：{addr}/{prefix}")),
    }
}

fn parse_range(a: &str, b: &str) -> Result<Parsed, String> {
    match (a.parse::<IpAddr>(), b.parse::<IpAddr>()) {
        (Ok(IpAddr::V4(s)), Ok(IpAddr::V4(e))) => {
            let s = u32::from(s);
            let e = u32::from(e);
            if e < s {
                return Err(format!("结束地址小于起始地址：{a}-{b}"));
            }
            Ok(Parsed::V4(range_to_cidrs_u32(s, e)))
        }
        (Ok(IpAddr::V6(s)), Ok(IpAddr::V6(e))) => {
            let s = u128::from(s);
            let e = u128::from(e);
            if e < s {
                return Err(format!("结束地址小于起始地址：{a}-{b}"));
            }
            Ok(Parsed::V6(range_to_cidrs_u128(s, e)))
        }
        _ => Err(format!("范围两端须为同一协议：{a}-{b}")),
    }
}

fn mask_u32(prefix: u8) -> u32 {
    if prefix == 0 {
        0
    } else if prefix >= 32 {
        u32::MAX
    } else {
        u32::MAX << (32 - prefix)
    }
}

fn mask_u128(prefix: u8) -> u128 {
    if prefix == 0 {
        0
    } else if prefix >= 128 {
        u128::MAX
    } else {
        u128::MAX << (128 - prefix)
    }
}

/// Exact covering of an inclusive IPv4 range by aligned CIDRs.
pub fn range_to_cidrs_u32(mut start: u32, end: u32) -> Vec<(u32, u8)> {
    let mut out = Vec::new();
    if end < start {
        return out;
    }
    loop {
        let remaining = (end as u64) - (start as u64) + 1;
        let align = if start == 0 {
            32
        } else {
            start.trailing_zeros()
        };
        let mut size_bits = align.min(31);
        while (1u64 << size_bits) > remaining {
            size_bits -= 1;
        }
        let prefix = 32 - size_bits as u8;
        out.push((start, prefix));
        let step = 1u64 << size_bits;
        let next = start as u64 + step;
        if next > end as u64 {
            break;
        }
        start = next as u32;
    }
    out
}

/// Exact covering of an inclusive IPv6 range by aligned CIDRs.
pub fn range_to_cidrs_u128(mut start: u128, end: u128) -> Vec<(u128, u8)> {
    let mut out = Vec::new();
    if end < start {
        return out;
    }
    loop {
        let remaining = end.saturating_sub(start).saturating_add(1);
        let align = if start == 0 {
            128
        } else {
            start.trailing_zeros()
        };
        let mut size_bits = align.min(127);
        // remaining may be 2^128 when start=0,end=max; treat as full range
        if start == 0 && end == u128::MAX {
            out.push((0, 0));
            break;
        }
        while size_bits > 0 && (1u128 << size_bits) > remaining {
            size_bits -= 1;
        }
        if size_bits == 0 && remaining == 0 {
            break;
        }
        let prefix = 128 - size_bits as u8;
        out.push((start, prefix));
        let step = if size_bits == 0 {
            1
        } else {
            1u128 << size_bits
        };
        if step == 0 || start > end.saturating_sub(step - 1) {
            break;
        }
        let next = start + step;
        if next == 0 || next > end {
            break;
        }
        start = next;
    }
    out
}

fn sort_unique_u32(items: &mut Vec<(u32, u8)>) {
    items.sort_by_key(|(a, l)| (*a, *l));
    items.dedup();
    // Drop a prefix wholly contained in a previous (broader) one.
    let mut kept: Vec<(u32, u8)> = Vec::new();
    for (addr, len) in items.drain(..) {
        if kept
            .iter()
            .any(|(ka, kl)| *kl <= len && (addr & mask_u32(*kl)) == *ka)
        {
            continue;
        }
        kept.retain(|(ka, kl)| !(*kl >= len && (*ka & mask_u32(len)) == addr));
        kept.push((addr, len));
    }
    items.extend(kept);
}

fn sort_unique_u128(items: &mut Vec<(u128, u8)>) {
    items.sort_by_key(|(a, l)| (*a, *l));
    items.dedup();
    let mut kept: Vec<(u128, u8)> = Vec::new();
    for (addr, len) in items.drain(..) {
        if kept
            .iter()
            .any(|(ka, kl)| *kl <= len && (addr & mask_u128(*kl)) == *ka)
        {
            continue;
        }
        kept.retain(|(ka, kl)| !(*kl >= len && (*ka & mask_u128(len)) == addr));
        kept.push((addr, len));
    }
    items.extend(kept);
}

fn can_merge_u32(a: (u32, u8), b: (u32, u8)) -> Option<(u32, u8)> {
    if a.1 != b.1 || a.1 == 0 {
        return None;
    }
    let parent = a.1 - 1;
    let mask = mask_u32(parent);
    let size = 1u32.checked_shl((32 - a.1) as u32)?;
    if a.0 & mask == a.0 && b.0 == a.0.wrapping_add(size) && (b.0 & mask) == a.0 {
        Some((a.0, parent))
    } else {
        None
    }
}

fn can_merge_u128(a: (u128, u8), b: (u128, u8)) -> Option<(u128, u8)> {
    if a.1 != b.1 || a.1 == 0 {
        return None;
    }
    let parent = a.1 - 1;
    let mask = mask_u128(parent);
    let size = if a.1 >= 128 { 1 } else { 1u128 << (128 - a.1) };
    if a.0 & mask == a.0 && b.0 == a.0.wrapping_add(size) && (b.0 & mask) == a.0 {
        Some((a.0, parent))
    } else {
        None
    }
}

fn aggregate_u32(items: &mut Vec<(u32, u8)>) -> Vec<(u32, u8)> {
    sort_unique_u32(items);
    let mut cur = items.clone();
    loop {
        let mut next = Vec::new();
        let mut i = 0;
        let mut merged = false;
        while i < cur.len() {
            if i + 1 < cur.len()
                && let Some(p) = can_merge_u32(cur[i], cur[i + 1])
            {
                next.push(p);
                i += 2;
                merged = true;
            } else {
                next.push(cur[i]);
                i += 1;
            }
        }
        cur = next;
        if !merged {
            break;
        }
        // After a pass, newly formed siblings may themselves merge; also
        // re-drop contained prefixes if any appeared.
        sort_unique_u32(&mut cur);
    }
    cur
}

fn aggregate_u128(items: &mut Vec<(u128, u8)>) -> Vec<(u128, u8)> {
    sort_unique_u128(items);
    let mut cur = items.clone();
    loop {
        let mut next = Vec::new();
        let mut i = 0;
        let mut merged = false;
        while i < cur.len() {
            if i + 1 < cur.len()
                && let Some(p) = can_merge_u128(cur[i], cur[i + 1])
            {
                next.push(p);
                i += 2;
                merged = true;
            } else {
                next.push(cur[i]);
                i += 1;
            }
        }
        cur = next;
        if !merged {
            break;
        }
        sort_unique_u128(&mut cur);
    }
    cur
}

fn enclosing_u32(prefixes: &[(u32, u8)]) -> Option<(u32, u8)> {
    if prefixes.is_empty() {
        return None;
    }
    if prefixes.len() == 1 {
        return Some(prefixes[0]);
    }
    let mut min = u32::MAX;
    let mut max = 0u32;
    for (addr, len) in prefixes {
        let start = *addr;
        let last = if *len == 0 {
            u32::MAX
        } else {
            *addr | !mask_u32(*len)
        };
        min = min.min(start);
        max = max.max(last);
    }
    for prefix in (0..=32).rev() {
        let mask = mask_u32(prefix);
        if min & mask == max & mask {
            return Some((min & mask, prefix));
        }
    }
    Some((0, 0))
}

fn enclosing_u128(prefixes: &[(u128, u8)]) -> Option<(u128, u8)> {
    if prefixes.is_empty() {
        return None;
    }
    if prefixes.len() == 1 {
        return Some(prefixes[0]);
    }
    let mut min = u128::MAX;
    let mut max = 0u128;
    for (addr, len) in prefixes {
        let start = *addr;
        let last = if *len == 0 {
            u128::MAX
        } else {
            *addr | !mask_u128(*len)
        };
        min = min.min(start);
        max = max.max(last);
    }
    for prefix in (0..=128).rev() {
        let mask = mask_u128(prefix);
        if min & mask == max & mask {
            return Some((min & mask, prefix));
        }
    }
    Some((0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_to_cidrs_classic() {
        let cidrs = range_to_cidrs_u32(
            u32::from(Ipv4Addr::new(192, 168, 1, 1)),
            u32::from(Ipv4Addr::new(192, 168, 1, 4)),
        );
        let s: Vec<_> = cidrs
            .iter()
            .map(|(a, l)| format!("{}/{l}", Ipv4Addr::from(*a)))
            .collect();
        assert_eq!(
            s,
            vec!["192.168.1.1/32", "192.168.1.2/31", "192.168.1.4/32"]
        );
    }

    #[test]
    fn aligned_range_is_single_prefix() {
        let cidrs = range_to_cidrs_u32(
            u32::from(Ipv4Addr::new(192, 168, 1, 0)),
            u32::from(Ipv4Addr::new(192, 168, 1, 255)),
        );
        assert_eq!(cidrs, vec![(u32::from(Ipv4Addr::new(192, 168, 1, 0)), 24)]);
    }

    #[test]
    fn aggregate_four_hosts_to_slash_30() {
        let r = aggregate("1.1.1.0\n1.1.1.1\n1.1.1.2\n1.1.1.3\n");
        assert_eq!(
            r.v4_prefixes,
            vec![Prefix::v4(u32::from(Ipv4Addr::new(1, 1, 1, 0)), 30)]
        );
        assert_eq!(r.v4_enclosing, r.v4_prefixes.first().cloned());
        assert!(!r.v4_enclosing_extra);
    }

    #[test]
    fn aggregate_sparse_keeps_holes_out() {
        let r = aggregate("10.0.0.1\n10.0.0.3\n");
        let s: Vec<_> = r.v4_prefixes.iter().map(|p| p.to_string()).collect();
        assert_eq!(s, vec!["10.0.0.1/32", "10.0.0.3/32"]);
        assert_eq!(r.v4_enclosing.unwrap().to_string(), "10.0.0.0/30");
        assert!(r.v4_enclosing_extra);
    }

    #[test]
    fn aggregate_merges_existing_cidrs() {
        let r = aggregate("192.168.0.0/24\n192.168.1.0/24\n");
        assert_eq!(
            r.v4_prefixes,
            vec![Prefix::v4(u32::from(Ipv4Addr::new(192, 168, 0, 0)), 23)]
        );
    }

    #[test]
    fn aggregate_contained_prefix_is_dropped() {
        let r = aggregate("10.0.0.0/16\n10.0.1.0/24\n10.0.1.8\n");
        assert_eq!(
            r.v4_prefixes,
            vec![Prefix::v4(u32::from(Ipv4Addr::new(10, 0, 0, 0)), 16)]
        );
    }

    #[test]
    fn aggregate_v6_and_mixed() {
        let r = aggregate("2001:db8::1\n2001:db8::2\n2001:db8::3\n1.2.3.4\n");
        assert_eq!(r.v4_prefixes.len(), 1);
        assert_eq!(r.v4_prefixes[0].to_string(), "1.2.3.4/32");
        let s: Vec<_> = r.v6_prefixes.iter().map(|p| p.to_string()).collect();
        assert!(s.contains(&"2001:db8::1/128".to_string()));
        assert!(
            s.contains(&"2001:db8::2/127".to_string())
                || s.iter().any(|x| x.contains("2001:db8::2"))
        );
    }

    #[test]
    fn v6_pair_merges() {
        let r = aggregate("2001:db8::0\n2001:db8::1\n");
        assert_eq!(r.v6_prefixes.len(), 1);
        assert_eq!(r.v6_prefixes[0].to_string(), "2001:db8::/127");
    }

    #[test]
    fn tokenize_comments_and_commas() {
        let t = tokenize("# skip\n1.1.1.1, 1.1.1.2  1.1.1.3\n");
        assert_eq!(t, vec!["1.1.1.1", "1.1.1.2", "1.1.1.3"]);
    }

    #[test]
    fn convert_all_empty_errors() {
        assert!(convert_all("").is_err());
        assert!(convert_all("# only comments").is_err());
    }
}
