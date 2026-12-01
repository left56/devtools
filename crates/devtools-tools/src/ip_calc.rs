//! Unified IPv4/IPv6 calculator: address, subnet, and range.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use devtools_core::{Availability, Category, NetworkUse, ToolMeta, ids};

use crate::ip_aggregate::{range_to_cidrs_u32, range_to_cidrs_u128};
use crate::ipv4_tool;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpCalcMode {
    Address,
    Subnet,
    Range,
}

impl IpCalcMode {
    pub const ALL: [Self; 3] = [Self::Address, Self::Subnet, Self::Range];

    pub fn label(self) -> &'static str {
        match self {
            Self::Address => "地址",
            Self::Subnet => "子网",
            Self::Range => "范围",
        }
    }

    pub fn placeholder(self) -> &'static str {
        match self {
            Self::Address => "IPv4 / IPv6 地址，或 IPv4 十进制 / 0x 十六进制",
            Self::Subnet => "CIDR，例如 192.168.1.10/24 或 2001:db8::1/64",
            Self::Range => "起始-结束，例如 192.168.1.0-192.168.1.255",
        }
    }
}

pub fn meta() -> ToolMeta {
    ToolMeta {
        id: ids::IP_CALC,
        name: "IP calculator",
        category: Category::Web,
        summary: "统一的 IPv4/IPv6 计算器：地址互转、子网、范围展开为 CIDR。",
        keywords: &[
            "ip",
            "ipv4",
            "ipv6",
            "cidr",
            "subnet",
            "range",
            "calculator",
            "子网",
            "掩码",
            "地址",
            "范围",
        ],
        network: NetworkUse::Offline,
        availability: Availability::Ready,
    }
}

pub fn convert(mode: IpCalcMode, input: &str) -> Result<Vec<(&'static str, String)>, String> {
    let t = input.trim();
    if t.is_empty() {
        return Err("请输入地址、CIDR 或起止范围".into());
    }
    match mode {
        IpCalcMode::Address => addr_all(t),
        IpCalcMode::Subnet => subnet_all(t),
        IpCalcMode::Range => range_all(t),
    }
}

fn looks_v6(input: &str) -> bool {
    let head = input.split(['/', '-', ' ', ',']).next().unwrap_or(input);
    head.contains(':')
}

fn addr_all(input: &str) -> Result<Vec<(&'static str, String)>, String> {
    if looks_v6(input) {
        v6_addr_all(input)
    } else {
        ipv4_tool::addr_all(input)
    }
}

fn subnet_all(input: &str) -> Result<Vec<(&'static str, String)>, String> {
    if looks_v6(input) {
        v6_subnet_all(input)
    } else {
        ipv4_tool::subnet_all(input)
    }
}

fn range_all(input: &str) -> Result<Vec<(&'static str, String)>, String> {
    if looks_v6(input) {
        v6_range_all(input)
    } else {
        v4_range_all(input)
    }
}

fn v6_addr_all(input: &str) -> Result<Vec<(&'static str, String)>, String> {
    let ip: Ipv6Addr = input
        .trim()
        .parse()
        .map_err(|_| format!("无效 IPv6：{input}"))?;
    let n = u128::from(ip);
    Ok(vec![
        ("压缩", ip.to_string()),
        ("展开", expand_v6(ip)),
        ("十六进制", format!("0x{n:032x}")),
        ("整数", n.to_string()),
    ])
}

fn expand_v6(ip: Ipv6Addr) -> String {
    let s = ip.segments();
    format!(
        "{:04x}:{:04x}:{:04x}:{:04x}:{:04x}:{:04x}:{:04x}:{:04x}",
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]
    )
}

fn parse_v6_cidr(input: &str) -> Result<(Ipv6Addr, u8), String> {
    let t = input.trim();
    let (ip_s, prefix_s) = t
        .split_once('/')
        .ok_or_else(|| "格式：地址/前缀，例如 2001:db8::1/64".to_string())?;
    let ip: Ipv6Addr = ip_s
        .trim()
        .parse()
        .map_err(|_| format!("无效 IPv6：{ip_s}"))?;
    let prefix: u8 = prefix_s
        .trim()
        .parse()
        .map_err(|_| "前缀须为 0–128".to_string())?;
    if prefix > 128 {
        return Err("前缀须为 0–128".into());
    }
    Ok((ip, prefix))
}

fn mask_v6(prefix: u8) -> u128 {
    if prefix == 0 {
        0
    } else if prefix >= 128 {
        u128::MAX
    } else {
        u128::MAX << (128 - prefix)
    }
}

fn v6_subnet_all(input: &str) -> Result<Vec<(&'static str, String)>, String> {
    let (ip, prefix) = parse_v6_cidr(input)?;
    let ip_u = u128::from(ip);
    let mask = mask_v6(prefix);
    let network = ip_u & mask;
    let last = network | !mask;
    let count = if prefix == 0 {
        "2^128".to_string()
    } else if prefix == 128 {
        "1".into()
    } else {
        let bits = 128 - prefix;
        if bits >= 64 {
            format!("2^{bits}")
        } else {
            (1u128 << bits).to_string()
        }
    };
    Ok(vec![
        ("协议", "IPv6".into()),
        ("CIDR", format!("{}/{prefix}", Ipv6Addr::from(network))),
        ("网络前缀", Ipv6Addr::from(network).to_string()),
        ("首地址", Ipv6Addr::from(network).to_string()),
        ("末地址", Ipv6Addr::from(last).to_string()),
        ("地址数", count),
        ("输入地址", ip.to_string()),
        ("展开网络", expand_v6(Ipv6Addr::from(network))),
    ])
}

fn split_range(input: &str) -> Result<(&str, &str), String> {
    let t = input.trim();
    // Prefer " - " / hyphen between two IPs. For IPv6, colons are part of the address,
    // so split on space, comma, or " - " first; a single "-" only if both sides parse.
    if let Some((a, b)) = t.split_once([' ', ',']) {
        return Ok((
            a.trim().trim_end_matches('-').trim(),
            b.trim().trim_start_matches('-').trim(),
        ));
    }
    if let Some(idx) = find_range_hyphen(t) {
        return Ok((t[..idx].trim(), t[idx + 1..].trim()));
    }
    Err("格式：起始-结束，例如 192.168.1.0-192.168.1.255 或 2001:db8::1-2001:db8::ff".into())
}

fn find_range_hyphen(s: &str) -> Option<usize> {
    // The hyphen after the first complete IP (at least one '.' or a complete v6).
    for (i, ch) in s.char_indices() {
        if ch == '-' && i > 0 {
            let left = &s[..i];
            let right = &s[i + 1..];
            if left.parse::<IpAddr>().is_ok() && right.parse::<IpAddr>().is_ok() {
                return Some(i);
            }
        }
    }
    None
}

fn v4_range_all(input: &str) -> Result<Vec<(&'static str, String)>, String> {
    let (a, b) = split_range(input)?;
    let start: Ipv4Addr = a.parse().map_err(|_| format!("无效 IPv4：{a}"))?;
    let end: Ipv4Addr = b.parse().map_err(|_| format!("无效 IPv4：{b}"))?;
    let s = u32::from(start);
    let e = u32::from(end);
    if e < s {
        return Err("结束地址小于起始地址".into());
    }
    let count = u64::from(e - s) + 1;
    let cidrs = range_to_cidrs_u32(s, e);
    let mut rows = vec![
        ("协议", "IPv4".into()),
        ("起始", start.to_string()),
        ("结束", end.to_string()),
        ("地址数", count.to_string()),
    ];
    if cidrs.len() == 1 {
        let (net, p) = cidrs[0];
        rows.push(("精确 CIDR", format!("{}/{p}", Ipv4Addr::from(net))));
    } else {
        rows.push((
            "精确 CIDR",
            format!("需 {} 段 CIDR 才能精确覆盖", cidrs.len()),
        ));
        for (i, (net, p)) in cidrs.iter().enumerate() {
            rows.push((
                if i == 0 { "覆盖 CIDR" } else { "覆盖 CIDR" },
                format!("{}/{p}", Ipv4Addr::from(*net)),
            ));
        }
    }
    Ok(rows)
}

fn v6_range_all(input: &str) -> Result<Vec<(&'static str, String)>, String> {
    let (a, b) = split_range(input)?;
    let start: Ipv6Addr = a.parse().map_err(|_| format!("无效 IPv6：{a}"))?;
    let end: Ipv6Addr = b.parse().map_err(|_| format!("无效 IPv6：{b}"))?;
    let s = u128::from(start);
    let e = u128::from(end);
    if e < s {
        return Err("结束地址小于起始地址".into());
    }
    let count = e - s + 1;
    let cidrs = range_to_cidrs_u128(s, e);
    let count_s = if count > (1u128 << 64) {
        format!("2^≈{}", 128 - count.leading_zeros())
    } else {
        count.to_string()
    };
    let mut rows = vec![
        ("协议", "IPv6".into()),
        ("起始", start.to_string()),
        ("结束", end.to_string()),
        ("地址数", count_s),
    ];
    if cidrs.len() == 1 {
        let (net, p) = cidrs[0];
        rows.push(("精确 CIDR", format!("{}/{p}", Ipv6Addr::from(net))));
    } else {
        rows.push((
            "精确 CIDR",
            format!("需 {} 段 CIDR 才能精确覆盖", cidrs.len()),
        ));
        for (net, p) in cidrs.iter().take(32) {
            rows.push(("覆盖 CIDR", format!("{}/{p}", Ipv6Addr::from(*net))));
        }
        if cidrs.len() > 32 {
            rows.push(("…", format!("还有 {} 段未列出", cidrs.len() - 32)));
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v4_subnet_still_works() {
        let rows = convert(IpCalcMode::Subnet, "192.168.1.10/24").unwrap();
        assert_eq!(
            rows.iter().find(|r| r.0 == "网络地址").unwrap().1,
            "192.168.1.0"
        );
    }

    #[test]
    fn v6_subnet_64() {
        let rows = convert(IpCalcMode::Subnet, "2001:db8:1:2:3::5/64").unwrap();
        assert_eq!(
            rows.iter().find(|r| r.0 == "网络前缀").unwrap().1,
            "2001:db8:1:2::"
        );
        assert_eq!(rows.iter().find(|r| r.0 == "地址数").unwrap().1, "2^64");
    }

    #[test]
    fn v6_addr_roundtrip() {
        let rows = convert(IpCalcMode::Address, "2001:db8::1").unwrap();
        assert_eq!(
            rows.iter().find(|r| r.0 == "压缩").unwrap().1,
            "2001:db8::1"
        );
        assert!(
            rows.iter()
                .find(|r| r.0 == "展开")
                .unwrap()
                .1
                .starts_with("2001:0db8:0000:")
        );
    }

    #[test]
    fn v4_range_splits_when_unaligned() {
        let rows = convert(IpCalcMode::Range, "192.168.1.1-192.168.1.4").unwrap();
        let covers: Vec<_> = rows
            .iter()
            .filter(|r| r.0 == "覆盖 CIDR" || r.0 == "精确 CIDR")
            .map(|r| r.1.as_str())
            .collect();
        assert!(covers.iter().any(|c| *c == "192.168.1.1/32"));
        assert!(covers.iter().any(|c| *c == "192.168.1.2/31"));
        assert!(covers.iter().any(|c| *c == "192.168.1.4/32"));
    }

    #[test]
    fn v6_range_hyphen() {
        let rows = convert(IpCalcMode::Range, "2001:db8::1-2001:db8::1").unwrap();
        assert_eq!(
            rows.iter().find(|r| r.0 == "精确 CIDR").unwrap().1,
            "2001:db8::1/128"
        );
    }
}
