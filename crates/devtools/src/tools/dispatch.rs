//! UI-free dispatch into `devtools-tools`.

use devtools_core::ids;
use devtools_tools::base64::{Alphabet as B64Alphabet, Base64Mode};
use devtools_tools::base64_file::Base64FileMode;
use devtools_tools::base64_image::Base64ImageMode;
use devtools_tools::data_format::FormatKind;
use devtools_tools::encrypt_tool::EncryptMode;
use devtools_tools::hash::HashEncoding;
use devtools_tools::html_escape::HtmlMode;
use devtools_tools::ip_calc::IpCalcMode;
use devtools_tools::number_base::Base;
use devtools_tools::sql_format::SqlMode;
use devtools_tools::svg_edit::SvgMode;
use devtools_tools::unicode_escape::UnicodeMode;
use devtools_tools::url_encode::UrlMode;
use devtools_tools::xml_tool::XmlMode;
use devtools_tools::{
    ascii_drawer, base64, base64_file, base64_hex, base64_image, basic_auth, bcrypt_tool,
    binary_tool, bip39_tool, case, cert_decode, chmod_calc, color_palettes, color_tool,
    cron_presets, csv_tool, data_format, docker_compose, email_norm, encrypt_tool, eta_tool,
    git_memo, hash, hmac_tool, html_escape, http_status, iban_tool, ip_aggregate, ip_calc,
    ipv6_ula, json_diff_tool, keycode_info, list_conv, mac_gen, markdown_html, math_eval,
    meta_tags, mime_tool, nato_alpha, number_base, numeronym, obfuscator, otp_tool,
    password_strength, percentage, phone_tool, qr_tool, random_port, regex_memo, roman, rsa_tool,
    ruler_tool, safelink, slugify, sql_format, svg_edit, svg_placeholder, tailwind_colors,
    temperature, text_stats, timestamp, ua_parse, unicode_escape, url_encode, wifi_qr, xml_tool,
};

#[derive(Clone)]
pub struct BatchOpts {
    pub num_from: Base,
    pub data_in: Option<FormatKind>,
    pub data_out: FormatKind,
    pub sql_mode: SqlMode,
    pub url_mode: UrlMode,
    pub html_mode: HtmlMode,
    pub b64_mode: Base64Mode,
    pub b64_alphabet: B64Alphabet,
    pub xml_mode: XmlMode,
    pub unicode_mode: UnicodeMode,
    pub encrypt_mode: EncryptMode,
    pub hash_encoding: HashEncoding,
    pub b64_file_mode: Base64FileMode,
    pub b64_image_mode: Base64ImageMode,
    pub svg_mode: SvgMode,
    pub password: String,
    pub bip39_words: usize,
    pub qty: usize,
    pub rsa_bits: usize,
    pub ip_mode: IpCalcMode,
}

impl Default for BatchOpts {
    fn default() -> Self {
        Self {
            num_from: Base::DEC,
            data_in: None,
            data_out: FormatKind::default_output(),
            sql_mode: SqlMode::default_mode(),
            url_mode: UrlMode::default_mode(),
            html_mode: HtmlMode::default_mode(),
            b64_mode: Base64Mode::default_mode(),
            b64_alphabet: B64Alphabet::Standard,
            xml_mode: XmlMode::default_mode(),
            unicode_mode: UnicodeMode::default_mode(),
            encrypt_mode: EncryptMode::default_mode(),
            hash_encoding: HashEncoding::default_encoding(),
            b64_file_mode: Base64FileMode::default_mode(),
            b64_image_mode: Base64ImageMode::default_mode(),
            svg_mode: SvgMode::default_mode(),
            password: String::new(),
            bip39_words: 12,
            qty: 1,
            rsa_bits: 2048,
            ip_mode: IpCalcMode::Subnet,
        }
    }
}

pub fn run_batch(
    tool_id: &str,
    input: &str,
    opts: &BatchOpts,
) -> Result<Vec<(&'static str, String)>, String> {
    match tool_id {
        ids::TIMESTAMP => timestamp::convert_all(input)
            .map(|rows| rows.into_iter().map(|r| (r.label, r.value)).collect())
            .map_err(|e| e.to_string()),
        ids::BASE64 => base64::convert_mode(input, opts.b64_mode, opts.b64_alphabet),
        ids::URL_ENCODE => url_encode::convert_mode(input, opts.url_mode),
        ids::HTML_ESCAPE => html_escape::convert_mode(input, opts.html_mode),
        ids::HASH => hash::convert_with_encoding(input, opts.hash_encoding),
        ids::CASE => case::convert_all(input),
        ids::SLUGIFY => slugify::convert_all(input),
        ids::NUMBER_BASE => {
            let (detected, normalized) = number_base::normalize_input(input);
            let lower = input.trim().to_ascii_lowercase();
            let from = if number_base::parse_custom_prefix(input).is_some()
                || lower.starts_with("0x")
                || lower.starts_with("0b")
                || lower.starts_with("0o")
                || lower.starts_with("-0x")
                || lower.starts_with("-0b")
                || lower.starts_with("-0o")
            {
                detected
            } else {
                opts.num_from
            };
            number_base::convert_all(&normalized, from).map_err(|e| e.to_string())
        }
        ids::TEXT_STATS => Ok(text_stats::rows(input)),
        ids::ROMAN => roman::convert_all(input),
        ids::PERCENTAGE => percentage::convert_all(input),
        ids::CHMOD => chmod_calc::convert_all(input),
        ids::BINARY => binary_tool::convert_all(input),
        ids::COLOR => color_tool::convert_all(input),
        ids::BASIC_AUTH => basic_auth::convert_all(input),
        ids::HMAC => hmac_tool::convert_all(input),
        ids::OTP => otp_tool::convert_all(input),
        ids::EMAIL_NORM => email_norm::convert_all(input),
        ids::LIST_CONV => list_conv::convert_all(input),
        ids::DATA_FORMAT => data_format::convert_row(input, opts.data_in, opts.data_out),
        ids::SQL_FORMAT => sql_format::convert_mode(input, opts.sql_mode),
        ids::MARKDOWN_HTML => markdown_html::convert_all(input),
        ids::IP_CALC => ip_calc::convert(opts.ip_mode, input),
        ids::IP_AGGREGATE => ip_aggregate::convert_all(input),
        ids::MIME => mime_tool::convert_all(input),
        ids::HTTP_STATUS => http_status::convert_all(input),
        ids::UA_PARSE => ua_parse::convert_all(input),
        ids::IBAN => iban_tool::convert_all(input),
        ids::TEMPERATURE => temperature::convert_all(input),
        ids::ETA => eta_tool::convert_all(input),
        ids::NUMERONYM => numeronym::convert_all(input),
        ids::OBFUSCATE => obfuscator::convert_all(input),
        ids::NATO => nato_alpha::convert_all(input),
        ids::SAFELINK => safelink::convert_all(input),
        ids::DOCKER_RUN => docker_compose::convert_all(input),
        ids::JSON_CSV => csv_tool::convert_all(input),
        ids::JSON_DIFF => json_diff_tool::convert_all(input),
        ids::PASSWORD_STRENGTH => password_strength::convert_all(input),
        ids::KEYCODE => keycode_info::convert_all(input),
        ids::PHONE => phone_tool::convert_all(input),
        ids::ASCII_DRAW => ascii_drawer::convert_all(input),
        ids::UNICODE_ESC => unicode_escape::convert_mode(input, opts.unicode_mode),
        ids::QR_CODE => qr_tool::convert_all(input),
        ids::WIFI_QR => wifi_qr::convert_all(input),
        ids::META_TAGS => meta_tags::convert_all(input),
        ids::SVG_PLACEHOLDER => svg_placeholder::convert_all(input),
        ids::CRON_PRESETS => cron_presets::convert_all(input),
        ids::MATH_EVAL => math_eval::convert_all(input),
        ids::GIT_MEMO => git_memo::convert_all(input),
        ids::REGEX_MEMO => regex_memo::convert_all(input),
        ids::BASE64_HEX => base64_hex::convert_all(input),
        ids::BCRYPT => bcrypt_tool::convert_all(input),
        ids::ENCRYPT => {
            if opts.password.trim().is_empty() {
                encrypt_tool::convert_all(input)
            } else {
                encrypt_tool::convert_mode(input, &opts.password, opts.encrypt_mode)
            }
        }
        ids::BIP39 => bip39_tool::convert_all(input),
        ids::XML_TOOL => xml_tool::convert_mode(input, opts.xml_mode),
        ids::CERT_DECODE => cert_decode::convert_all(input),
        ids::BASE64_FILE => base64_file::convert_mode(input, opts.b64_file_mode),
        ids::BASE64_IMAGE => base64_image::convert_mode(input, opts.b64_image_mode),
        ids::COLOR_PALETTES => color_palettes::convert_all(input),
        ids::RULER => ruler_tool::convert_all(input),
        ids::SVG_EDIT => svg_edit::convert_mode(input, opts.svg_mode),
        ids::TAILWIND_COLORS => tailwind_colors::convert_all(input),
        _ => Err("未知批量工具".into()),
    }
}

pub fn run_batch_generate(
    tool_id: &str,
    opts: &BatchOpts,
) -> Result<Vec<(&'static str, String)>, String> {
    match tool_id {
        ids::IPV6_ULA => Ok(ipv6_ula::generate_many(opts.qty)),
        ids::MAC_GEN => Ok(mac_gen::generate_many(true, true, opts.qty)),
        ids::RANDOM_PORT => Ok(random_port::generate_many(opts.qty)),
        ids::RSA_KEYGEN => rsa_tool::generate_many(opts.rsa_bits, opts.qty),
        ids::BIP39 => bip39_tool::generate_many(opts.bip39_words, opts.qty),
        _ => Err("此工具不支持生成".into()),
    }
}

pub fn input_placeholder(tool_id: &str) -> &'static str {
    match tool_id {
        ids::QR_CODE => "文本或 URL，将生成二维码预览",
        ids::WIFI_QR => "第 1 行 SSID，第 2 行 WPA/WEP/nopass，第 3 行密码",
        ids::SVG_PLACEHOLDER => "尺寸，例如 200x80",
        ids::BASIC_AUTH => "user:password",
        ids::OTP => "密钥",
        ids::BCRYPT => "口令",
        ids::ENCRYPT => "正文（或第一行密码，其后正文）",
        ids::CERT_DECODE => "粘贴 PEM…",
        ids::BASE64_FILE => "文件路径或 Base64…",
        ids::BASE64_IMAGE => "文件路径、data URL 或 Base64…",
        ids::XML_TOOL => "XML 或 JSON…",
        ids::BIP39 => "粘贴助记词以校验，或留空后点击生成",
        ids::HMAC => "第一行密钥，其后为消息",
        ids::TIMESTAMP => "时间戳或日期…",
        ids::IP_CALC => "IPv4 / IPv6 地址、CIDR 或起止范围",
        ids::IP_AGGREGATE => "每行一个 IP 或 CIDR，也可用逗号分隔…",
        ids::ASCII_DRAW => "短文本，例如 HELLO（示意级 3 行字模）",
        ids::NUMERONYM => "单词，例如 internationalization",
        ids::NATO => "要拼读的文本，例如 NATO",
        ids::OBFUSCATE => "要遮罩的字符串，例如邮箱或密钥",
        ids::RULER => "长度，例如 16px、1rem 或 2.54cm",
        ids::SVG_EDIT => "粘贴 SVG 源码（美化或压缩，不是画布编辑器）",
        ids::JSON_CSV => "对象数组 JSON 或 CSV，例如 [{\"id\":1,\"name\":\"a\"}]",
        ids::ETA => "大小 速度，例如 1.5GB 20MB/s",
        ids::BINARY => "文本，或 0/1 二进制 / 十六进制",
        ids::SQL_FORMAT => "粘贴 SQL（轻量启发式美化，非整库解析器）",
        ids::DOCKER_RUN => "粘贴 docker run 命令…",
        ids::CRON_PRESETS => "描述或表达式，例如 every 5 minutes",
        _ => "输入…",
    }
}

pub fn looks_like_svg(label: &str, value: &str) -> bool {
    let t = value.trim_start();
    label.eq_ignore_ascii_case("svg") || t.starts_with("<svg") || t.starts_with("<?xml")
}
