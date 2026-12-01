//! QR code → SVG preview (offline via qrcode crate).

use devtools_core::{Availability, Category, NetworkUse, ToolMeta, ids};
use qrcode::QrCode;
use qrcode::render::svg;
use qrcode::types::EcLevel;

pub fn meta() -> ToolMeta {
    ToolMeta {
        id: ids::QR_CODE,
        name: "QR code",
        category: Category::Generators,
        summary: "文本生成二维码：界面显示模块预览，并可复制 SVG 源码。离线。",
        keywords: &["qr", "qrcode", "二维码", "svg"],
        network: NetworkUse::Offline,
        availability: Availability::Ready,
    }
}

#[derive(Debug, Clone)]
pub struct QrModules {
    pub width: usize,
    pub dark: Vec<bool>,
}

fn encode(input: &str) -> Result<QrCode, String> {
    let t = input.trim();
    if t.is_empty() {
        return Err("输入要编码的文本或 URL".into());
    }
    if t.chars().count() > 800 {
        return Err("文本过长（建议 ≤ 800 字符）".into());
    }
    QrCode::with_error_correction_level(t.as_bytes(), EcLevel::M)
        .map_err(|e| format!("无法生成 QR：{e}"))
}

pub fn modules(input: &str) -> Result<QrModules, String> {
    let code = encode(input)?;
    let width = code.width();
    let mut dark = Vec::with_capacity(width * width);
    for y in 0..width {
        for x in 0..width {
            dark.push(code[(x, y)] == qrcode::Color::Dark);
        }
    }
    Ok(QrModules { width, dark })
}

pub fn convert_all(input: &str) -> Result<Vec<(&'static str, String)>, String> {
    let t = input.trim();
    let code = encode(t)?;
    let svg = code.render::<svg::Color>().min_dimensions(200, 200).build();
    Ok(vec![
        ("SVG", svg),
        ("内容长度", t.chars().count().to_string()),
        ("纠错", "M".into()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn makes_svg_without_ascii() {
        let rows = convert_all("https://example.com").unwrap();
        assert!(rows.iter().any(|(l, v)| *l == "SVG" && v.contains("<svg")));
        assert!(!rows.iter().any(|(l, _)| *l == "ASCII"));
        let matrix = modules("https://example.com").unwrap();
        assert!(matrix.width >= 21);
        assert_eq!(matrix.dark.len(), matrix.width * matrix.width);
        assert!(matrix.dark.iter().any(|d| *d));
        assert!(matrix.dark.iter().any(|d| !*d));
    }
}
