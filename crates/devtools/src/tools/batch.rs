//! Generic labeled-row workbench for catalog converters and batch generators.

use devtools_core::ids;
use devtools_tools::base64::Alphabet as B64Alphabet;
use devtools_tools::base64::Base64Mode;
use devtools_tools::base64_file::Base64FileMode;
use devtools_tools::base64_image::Base64ImageMode;
use devtools_tools::encrypt_tool::EncryptMode;
use devtools_tools::hash::HashEncoding;
use devtools_tools::html_escape::HtmlMode;
use devtools_tools::ip_calc::IpCalcMode;
use devtools_tools::number_base::Base;
use devtools_tools::qr_tool;
use devtools_tools::quantity;
use devtools_tools::sql_format::SqlMode;
use devtools_tools::svg_edit::SvgMode;
use devtools_tools::timestamp;
use devtools_tools::unicode_escape::UnicodeMode;
use devtools_tools::url_encode::UrlMode;
use devtools_tools::xml_tool::XmlMode;
use devtools_tools::{is_batch_generate_tool, is_batch_single_line_tool};
use rune::{El, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text};
use rune_kit::{Kit, TextInput};

use crate::app::App;
use crate::theme::Theme;
use crate::tools::dispatch::{
    BatchOpts, input_placeholder, looks_like_svg, run_batch, run_batch_generate,
};
use crate::widgets;

pub struct BatchState {
    pub tool_id: &'static str,
    pub input: TextEdit,
    pub password: TextEdit,
    pub opts: BatchOpts,
    pub rows: Vec<(&'static str, String)>,
    pub error: Option<String>,
    pub status: String,
}

impl BatchState {
    pub fn new() -> Self {
        Self {
            tool_id: ids::HASH,
            input: TextEdit::new(""),
            password: TextEdit::new(""),
            opts: BatchOpts::default(),
            rows: Vec::new(),
            error: None,
            status: "等待输入".into(),
        }
    }

    pub fn bind(&mut self, tool_id: &'static str) {
        if self.tool_id != tool_id {
            self.tool_id = tool_id;
        }
        self.refresh();
    }

    pub fn refresh(&mut self) {
        self.opts.password = self.password.text.clone();
        let empty = self.input.text.trim().is_empty();
        if empty && is_batch_generate_tool(self.tool_id) && self.tool_id != ids::BIP39 {
            if self.rows.is_empty() && self.error.is_none() {
                self.status = "点击生成".into();
            }
            return;
        }
        if empty {
            self.rows.clear();
            self.error = None;
            self.status = "等待输入".into();
            return;
        }
        match run_batch(self.tool_id, &self.input.text, &self.opts) {
            Ok(rows) => {
                self.rows = rows;
                self.error = None;
                self.status = "已更新".into();
            }
            Err(err) => {
                self.error = Some(err);
                self.rows.clear();
                self.status = "出错".into();
            }
        }
    }

    pub fn generate(&mut self) {
        match run_batch_generate(self.tool_id, &self.opts) {
            Ok(rows) => {
                self.rows = rows;
                self.error = None;
                self.status = "已生成".into();
            }
            Err(err) => {
                self.error = Some(err);
                self.rows.clear();
                self.status = "出错".into();
            }
        }
    }

    pub fn clear(&mut self) {
        self.input.replace_text("");
        self.password.replace_text("");
        self.rows.clear();
        self.error = None;
        self.status = if is_batch_generate_tool(self.tool_id) && self.tool_id != ids::BIP39 {
            "点击生成".into()
        } else {
            "等待输入".into()
        };
    }
}

pub fn view(s: &App, theme: &Theme, k: &Kit) -> El {
    let generate_only = is_batch_generate_tool(s.batch.tool_id) && s.batch.tool_id != ids::BIP39;
    let single = is_batch_single_line_tool(s.batch.tool_id);

    let mut option_clusters = options_bar(s, theme, k);
    if is_batch_generate_tool(s.batch.tool_id) {
        option_clusters.push(widgets::primary_button(k, "生成", |s: &mut App| {
            s.batch.generate();
        }));
    }

    let paste = widgets::ghost_button_tx(
        k,
        "粘贴",
        widgets::clipboard_into(widgets::PasteTarget::Batch),
    );
    let clear = widgets::ghost_button(k, "清空", |s: &mut App| s.batch.clear());
    let now = if s.batch.tool_id == ids::TIMESTAMP {
        Some(widgets::ghost_button(k, "现在", |s: &mut App| {
            s.batch.input.replace_text(timestamp::now_seed());
            s.batch.refresh();
        }))
    } else {
        None
    };

    let mut trailing = vec![paste, clear];
    if let Some(now) = now {
        trailing.push(now);
    }

    let body = if generate_only {
        results_pane(s, theme, k)
    } else if single {
        col()
            .w_full()
            .h_full()
            .gap(8.0)
            .min_h(0.0)
            .child(single_input(s, theme, k))
            .child(results_pane(s, theme, k).grow(1.0))
    } else {
        widgets::split_workbench(
            widgets::io_pane(
                theme,
                k,
                "输入",
                None,
                widgets::editor_area(
                    k,
                    &s.batch.input,
                    input_placeholder(s.batch.tool_id),
                    14,
                    |s: &mut App| &mut s.batch.input,
                    |s: &mut App, _| s.batch.refresh(),
                ),
            ),
            results_pane(s, theme, k),
        )
    };

    let mut page = col().w_full().h_full().gap(8.0).min_h(0.0);
    if let Some(msg) = learning_warning(s.batch.tool_id) {
        page = page.child(widgets::warning_banner(theme, msg));
    }
    if let Some(links) = related_tools(s.batch.tool_id) {
        page = page.child(widgets::related_links(theme, k, links));
    }
    if let Some(hint) = tool_hint(s.batch.tool_id) {
        page = page.child(
            widgets::label(hint, TextStyle::new(12.0, 400.0), theme.muted)
                .w_full()
                .wrap(),
        );
    }
    page = page.child(body.grow(1.0).min_h(0.0));

    widgets::tool_page(
        theme,
        k,
        widgets::toolbar_bar(option_clusters, trailing),
        page,
    )
}

fn learning_warning(id: &str) -> Option<&'static str> {
    matches!(id, ids::ENCRYPT | ids::RSA_KEYGEN | ids::BIP39).then_some(widgets::LEARNING_WARNING)
}

fn related_tools(id: &str) -> Option<&'static [(&'static str, &'static str)]> {
    match id {
        ids::XML_TOOL => Some(&[
            (ids::DATA_FORMAT, "数据格式"),
            (ids::JSON_CSV, "JSON ↔ CSV"),
        ]),
        ids::JSON_CSV => Some(&[(ids::DATA_FORMAT, "数据格式"), (ids::XML_TOOL, "XML")]),
        ids::CRON_PRESETS => Some(&[(ids::CRON, "Cron")]),
        ids::COLOR_PALETTES => Some(&[
            (ids::COLOR, "Color Inspector"),
            (ids::TAILWIND_COLORS, "Tailwind Colors"),
        ]),
        _ => None,
    }
}

fn tool_hint(id: &str) -> Option<&'static str> {
    match id {
        ids::ASCII_DRAW => {
            Some("示意级 3 行字模，只覆盖字母、数字和少量符号，不是完整 ASCII 画图或 FIGlet。")
        }
        ids::NUMERONYM => Some("把单词收成数字缩写，例如 internationalization → i18n。"),
        ids::NATO => Some("按字母展开为北约音标，便于口头拼读，例如 A → Alfa。"),
        ids::OBFUSCATE => Some("遮罩字符串中间部分，便于截图分享。下方会预览遮罩结果。"),
        ids::RULER => Some("只做长度单位换算（默认 1rem = 16px），不是屏幕叠尺。"),
        ids::SVG_EDIT => Some("美化或压缩 SVG 源码。不是路径或画布编辑器。"),
        ids::SQL_FORMAT => Some("轻量启发式美化 / 压缩，不是完整的 SQL 解析器。"),
        ids::DOCKER_RUN => {
            Some("启发式把 docker run 转成 compose。无法识别的参数会列在结果里，需手动核对。")
        }
        ids::JSON_CSV => {
            Some("JSON 需为对象数组，例如 [{\"name\":\"a\"}]。普通数字或字符串数组无法转成表格。")
        }
        ids::QR_CODE => Some("下方会显示二维码预览；SVG 源码可复制。"),
        ids::WIFI_QR => Some("三行输入：SSID、加密（WPA/WEP/nopass）、密码。下方显示二维码预览。"),
        _ => None,
    }
}

fn single_input(s: &App, _theme: &Theme, k: &Kit) -> El {
    let placeholder = if s.batch.tool_id == ids::IP_CALC {
        s.batch.opts.ip_mode.placeholder()
    } else {
        input_placeholder(s.batch.tool_id)
    };
    widgets::text_field(
        k,
        &s.batch.input,
        placeholder,
        |s: &mut App| &mut s.batch.input,
        |s: &mut App, _| s.batch.refresh(),
    )
}

fn results_pane(s: &App, theme: &Theme, k: &Kit) -> El {
    let copy_all = if s.batch.rows.is_empty() {
        None
    } else {
        let joined = s
            .batch
            .rows
            .iter()
            .map(|(label, value)| format!("{label}: {value}"))
            .collect::<Vec<_>>()
            .join("\n");
        Some(widgets::copy_icon_button(
            k,
            move |s: &mut App, tx: &mut Tx| {
                tx.copy(joined.clone());
                s.notice = "已复制（保留换行）".into();
            },
        ))
    };
    let body = if let Some(err) = &s.batch.error {
        text(err.clone())
            .font(TextStyle::new(12.0, 400.0))
            .color(theme.error)
            .wrap()
            .padding(10.0)
    } else if s.batch.rows.is_empty() {
        text(empty_result_text(s.batch.tool_id))
            .font(TextStyle::new(12.0, 400.0))
            .color(theme.faint)
            .wrap()
            .padding(10.0)
    } else {
        let mut list = col().w_full().gap(2.0).padding(6.0);
        if let Some(preview) = result_preview(s, theme, k) {
            list = list.child(preview);
        }
        for (i, (label, value)) in s.batch.rows.iter().enumerate() {
            list = list.child(result_row(theme, k, i, label, value));
        }
        el().w_full()
            .h_full()
            .min_h(0.0)
            .min_w(0.0)
            .scroll(ScrollSpec::default())
            .child(list)
    };
    widgets::io_pane(theme, k, "结果", copy_all, body)
}

fn result_row(theme: &Theme, k: &Kit, index: usize, label: &str, value: &str) -> El {
    let copied = value.to_owned();
    let copy = widgets::copy_icon_button(k, move |s: &mut App, tx: &mut Tx| {
        tx.copy(copied.clone());
        s.notice = "已复制（保留换行）".into();
    });
    let svg_hint = if looks_like_svg(label, value) {
        Some(
            text("SVG")
                .font(TextStyle::new(10.0, 500.0))
                .color(theme.accent)
                .padding(2.0),
        )
    } else {
        None
    };
    let mut body = col()
        .key(format!("row-{index}-{label}"))
        .w_full()
        .gap(2.0)
        .px(6.0)
        .py(5.0)
        .radius(k.radius.sm)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(label.to_owned())
                        .font(TextStyle::new(11.0, 500.0))
                        .color(theme.muted)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(copy),
        )
        .child(
            text(break_long_token(value))
                .font(TextStyle::new(12.0, 400.0).mono())
                .color(theme.text)
                .wrap()
                .w_full()
                .min_w(0.0),
        );
    if let Some(hint) = svg_hint {
        body = body.child(hint);
    }
    body
}

fn break_long_token(value: &str) -> String {
    // Hex / base64 have no spaces; Rune wrap is word-based, so insert breaks for display only.
    const WIDTH: usize = 48;
    if value.chars().any(char::is_whitespace) || value.chars().count() <= WIDTH {
        return value.to_owned();
    }
    let chars: Vec<char> = value.chars().collect();
    chars
        .chunks(WIDTH)
        .map(|chunk| chunk.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("\u{200b}")
}

fn empty_result_text(id: &str) -> &'static str {
    match id {
        ids::ASCII_DRAW => {
            "输入短文本后，这里会显示 3 行示意字模（仅字母数字，不是完整 ASCII 画图）"
        }
        ids::NUMERONYM => "输入单词后显示数字缩写，例如 internationalization → i18n",
        ids::NATO => "输入文本后按字母展开为北约音标，例如 A → Alfa",
        ids::OBFUSCATE => "输入字符串后，这里会预览遮罩结果",
        ids::RULER => "输入长度，例如 16px、1.5rem 或 2cm",
        ids::SVG_EDIT => "粘贴 SVG 源码后可美化或压缩（不是路径画布编辑器）",
        ids::JSON_CSV => "粘贴对象数组 JSON 或 CSV，例如 [{\"name\":\"a\"}]",
        ids::QR_CODE => "输入文本后显示二维码预览与可复制的 SVG 源码",
        ids::WIFI_QR => "第 1 行 SSID，第 2 行 WPA/WEP/nopass，第 3 行密码",
        ids::ENCRYPT => "填写口令与正文后加密或解密",
        ids::BIP39 => "可生成助记词，或粘贴助记词校验",
        ids::RSA_KEYGEN => "点击生成 RSA PEM 密钥对",
        ids::DOCKER_RUN => "粘贴 docker run 命令后生成 compose 片段",
        ids::SQL_FORMAT => "粘贴 SQL 后美化或压缩（轻量启发式）",
        ids::BINARY => "输入文本、二进制或十六进制后互相转换",
        id if is_batch_generate_tool(id) => "点击生成",
        _ => "结果会显示在这里",
    }
}

fn result_preview(s: &App, theme: &Theme, k: &Kit) -> Option<El> {
    let _ = k;
    let id = s.batch.tool_id;
    if id == ids::OBFUSCATE {
        let preview = s
            .batch
            .rows
            .iter()
            .find(|(label, _)| *label == "保留两端 2")
            .or_else(|| s.batch.rows.first())
            .map(|(_, value)| value.as_str())?;
        return Some(
            col()
                .key("obfuscate-preview")
                .w_full()
                .gap(4.0)
                .px(6.0)
                .py(8.0)
                .radius(k.radius.sm)
                .child(
                    text("预览")
                        .font(TextStyle::new(11.0, 500.0))
                        .color(theme.muted),
                )
                .child(
                    text(preview.to_string())
                        .font(TextStyle::new(18.0, 500.0).mono())
                        .color(theme.text)
                        .wrap()
                        .w_full(),
                ),
        );
    }
    if id == ids::QR_CODE || id == ids::WIFI_QR {
        let payload = if id == ids::WIFI_QR {
            s.batch
                .rows
                .iter()
                .find(|(label, _)| *label == "WIFI 字符串")
                .map(|(_, v)| v.as_str())
                .unwrap_or(s.batch.input.text.as_str())
        } else {
            s.batch.input.text.as_str()
        };
        if let Ok(matrix) = qr_tool::modules(payload) {
            if let Some(preview) =
                widgets::qr_module_preview(theme, matrix.width, &matrix.dark, 160.0)
            {
                return Some(
                    col()
                        .key("qr-preview-wrap")
                        .w_full()
                        .gap(4.0)
                        .px(6.0)
                        .py(8.0)
                        .child(
                            text("预览")
                                .font(TextStyle::new(11.0, 500.0))
                                .color(theme.muted),
                        )
                        .child(preview),
                );
            }
        }
    }
    None
}

fn options_bar(s: &App, theme: &Theme, k: &Kit) -> Vec<El> {
    let id = s.batch.tool_id;
    let mut out = Vec::new();
    match id {
        ids::IP_CALC => out.push(mode_chips(
            theme,
            k,
            IpCalcMode::ALL,
            s.batch.opts.ip_mode,
            |m| m.label(),
            |s, m| {
                s.batch.opts.ip_mode = m;
                s.batch.refresh();
            },
        )),
        ids::URL_ENCODE => out.push(mode_chips(
            theme,
            k,
            UrlMode::ALL,
            s.batch.opts.url_mode,
            |m| m.label(),
            |s, m| {
                s.batch.opts.url_mode = m;
                s.batch.refresh();
            },
        )),
        ids::HTML_ESCAPE => out.push(mode_chips(
            theme,
            k,
            HtmlMode::ALL,
            s.batch.opts.html_mode,
            |m| m.label(),
            |s, m| {
                s.batch.opts.html_mode = m;
                s.batch.refresh();
            },
        )),
        ids::SQL_FORMAT => out.push(mode_chips(
            theme,
            k,
            SqlMode::ALL,
            s.batch.opts.sql_mode,
            |m| m.label(),
            |s, m| {
                s.batch.opts.sql_mode = m;
                s.batch.refresh();
            },
        )),
        ids::XML_TOOL => out.push(mode_chips(
            theme,
            k,
            XmlMode::ALL,
            s.batch.opts.xml_mode,
            |m| m.label(),
            |s, m| {
                s.batch.opts.xml_mode = m;
                s.batch.refresh();
            },
        )),
        ids::UNICODE_ESC => out.push(mode_chips(
            theme,
            k,
            UnicodeMode::ALL,
            s.batch.opts.unicode_mode,
            |m| m.label(),
            |s, m| {
                s.batch.opts.unicode_mode = m;
                s.batch.refresh();
            },
        )),
        ids::HASH => out.push(mode_chips(
            theme,
            k,
            HashEncoding::ALL,
            s.batch.opts.hash_encoding,
            |m| m.label(),
            |s, m| {
                s.batch.opts.hash_encoding = m;
                s.batch.refresh();
            },
        )),
        ids::BASE64_FILE => out.push(mode_chips(
            theme,
            k,
            Base64FileMode::ALL,
            s.batch.opts.b64_file_mode,
            |m| m.label(),
            |s, m| {
                s.batch.opts.b64_file_mode = m;
                s.batch.refresh();
            },
        )),
        ids::BASE64_IMAGE => out.push(mode_chips(
            theme,
            k,
            Base64ImageMode::ALL,
            s.batch.opts.b64_image_mode,
            |m| m.label(),
            |s, m| {
                s.batch.opts.b64_image_mode = m;
                s.batch.refresh();
            },
        )),
        ids::SVG_EDIT => out.push(mode_chips(
            theme,
            k,
            SvgMode::ALL,
            s.batch.opts.svg_mode,
            |m| m.label(),
            |s, m| {
                s.batch.opts.svg_mode = m;
                s.batch.refresh();
            },
        )),
        ids::ENCRYPT => {
            out.push(mode_chips(
                theme,
                k,
                EncryptMode::ALL,
                s.batch.opts.encrypt_mode,
                |m| m.label(),
                |s, m| {
                    s.batch.opts.encrypt_mode = m;
                    s.batch.refresh();
                },
            ));
            out.push(
                TextInput::new(&s.batch.password)
                    .placeholder("密码（可选）")
                    .width(Some(160.0))
                    .on_edit(|s: &mut App| &mut s.batch.password)
                    .on_change(|s: &mut App, _| s.batch.refresh())
                    .build(k),
            );
        }
        ids::NUMBER_BASE => out.push(mode_chips(
            theme,
            k,
            Base::ALL,
            s.batch.opts.num_from,
            |m| m.label(),
            |s, m| {
                s.batch.opts.num_from = m;
                s.batch.refresh();
            },
        )),
        ids::RSA_KEYGEN => out.push(chips_usize(
            theme,
            k,
            &[2048, 3072, 4096],
            s.batch.opts.rsa_bits,
            |n| format!("{n}"),
            |s, n| {
                s.batch.opts.rsa_bits = n;
            },
        )),
        ids::BIP39 => out.push(chips_usize(
            theme,
            k,
            &[12, 24],
            s.batch.opts.bip39_words,
            |n| format!("{n} 词"),
            |s, n| {
                s.batch.opts.bip39_words = n;
            },
        )),
        _ => {}
    }
    if is_batch_generate_tool(id) {
        out.push(chips_usize(
            theme,
            k,
            quantity::CHOICES,
            s.batch.opts.qty,
            |n| format!("{n}"),
            |s, n| {
                s.batch.opts.qty = n;
            },
        ));
    }
    // silence unused import if Base64Mode not used — keep for completeness
    let _ = Base64Mode::default_mode();
    let _ = B64Alphabet::Standard;
    out
}

fn mode_chips<T: Copy + PartialEq + 'static>(
    theme: &Theme,
    k: &Kit,
    all: impl IntoIterator<Item = T>,
    current: T,
    label: impl Fn(T) -> &'static str,
    set: impl Fn(&mut App, T) + Copy + 'static,
) -> El {
    widgets::cluster(
        theme,
        k,
        all.into_iter().map(move |mode| {
            widgets::chip(
                theme,
                k,
                label(mode),
                current == mode,
                move |s: &mut App| {
                    set(s, mode);
                },
            )
        }),
    )
}

fn chips_usize(
    theme: &Theme,
    k: &Kit,
    all: &[usize],
    current: usize,
    label: impl Fn(usize) -> String,
    set: impl Fn(&mut App, usize) + Copy + 'static,
) -> El {
    widgets::cluster(
        theme,
        k,
        all.iter().copied().map(move |n| {
            widgets::chip(theme, k, label(n), current == n, move |s: &mut App| {
                set(s, n);
            })
        }),
    )
}
