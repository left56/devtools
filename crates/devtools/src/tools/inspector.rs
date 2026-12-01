//! Inspector workbenches: JWT, Regex, Cron, URL Parse, Diff, JSON diff.

use devtools_core::ids;
use devtools_tools::cron_tool::{self, Zone};
use devtools_tools::diff_tool::{self, LineKind};
use devtools_tools::json_diff_tool;
use devtools_tools::jwt;
use devtools_tools::regex_tool;
use devtools_tools::url_parse;
use rune::{El, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text};
use rune_kit::{Kit, TextInput};

use crate::app::App;
use crate::theme::Theme;
use crate::widgets;

pub struct InspectorState {
    pub tool_id: &'static str,
    pub primary: TextEdit,
    pub secondary: TextEdit,
    pub replacement: TextEdit,
    pub zone: Zone,
    pub status: String,
    pub ok: bool,
    pub jwt: Option<jwt::JwtDecode>,
    pub regex: Option<regex_tool::RegexResult>,
    pub cron: Option<cron_tool::CronResult>,
    pub url: Option<url_parse::UrlParts>,
    pub diff: Option<diff_tool::DiffResult>,
    pub json_diff: Option<json_diff_tool::JsonDiff>,
}

impl InspectorState {
    pub fn new() -> Self {
        Self {
            tool_id: ids::JWT,
            primary: TextEdit::new(""),
            secondary: TextEdit::new(""),
            replacement: TextEdit::new(""),
            zone: Zone::Local,
            status: "等待输入".into(),
            ok: true,
            jwt: None,
            regex: None,
            cron: None,
            url: None,
            diff: None,
            json_diff: None,
        }
    }

    pub fn bind(&mut self, tool_id: &'static str) {
        self.tool_id = tool_id;
        self.refresh();
    }

    pub fn clear(&mut self) {
        self.primary.replace_text("");
        self.secondary.replace_text("");
        self.replacement.replace_text("");
        self.jwt = None;
        self.regex = None;
        self.cron = None;
        self.url = None;
        self.diff = None;
        self.json_diff = None;
        self.ok = true;
        self.status = "等待输入".into();
    }

    pub fn refresh(&mut self) {
        self.jwt = None;
        self.regex = None;
        self.cron = None;
        self.url = None;
        self.diff = None;
        self.json_diff = None;
        match self.tool_id {
            ids::JWT => {
                if self.primary.text.trim().is_empty() {
                    self.ok = true;
                    self.status = "等待输入".into();
                    return;
                }
                match jwt::decode(&self.primary.text) {
                    Ok(decoded) => {
                        self.status = if decoded.alg_is_none {
                            "已解码 · alg=none（未验签）".into()
                        } else {
                            format!(
                                "已解码 · alg={}（未验签）",
                                decoded.alg.as_deref().unwrap_or("?")
                            )
                        };
                        self.ok = true;
                        self.jwt = Some(decoded);
                    }
                    Err(err) => {
                        self.status = err.to_string();
                        self.ok = false;
                    }
                }
            }
            ids::REGEX => {
                if self.primary.text.trim().is_empty() {
                    self.ok = true;
                    self.status = "输入模式".into();
                    return;
                }
                let replacement = self.replacement.text.trim();
                let replacement = if replacement.is_empty() {
                    None
                } else {
                    Some(replacement)
                };
                match regex_tool::run(&self.primary.text, &self.secondary.text, replacement) {
                    Ok(result) => {
                        self.status = format!("{} 处匹配", result.matches.len());
                        self.ok = true;
                        self.regex = Some(result);
                    }
                    Err(err) => {
                        self.status = err.to_string();
                        self.ok = false;
                    }
                }
            }
            ids::CRON => {
                if self.primary.text.trim().is_empty() {
                    self.ok = true;
                    self.status = "输入 cron 表达式".into();
                    return;
                }
                match cron_tool::next_runs(&self.primary.text, self.zone, 5) {
                    Ok(result) => {
                        self.status =
                            format!("之后 {} 次 · {}", result.next.len(), result.zone_label);
                        self.ok = true;
                        self.cron = Some(result);
                    }
                    Err(err) => {
                        self.status = err.to_string();
                        self.ok = false;
                    }
                }
            }
            ids::URL_PARSE => {
                if self.primary.text.trim().is_empty() {
                    self.ok = true;
                    self.status = "等待输入".into();
                    return;
                }
                match url_parse::parse(&self.primary.text) {
                    Ok(parts) => {
                        self.status = "已解析".into();
                        self.ok = true;
                        self.url = Some(parts);
                    }
                    Err(err) => {
                        self.status = err.to_string();
                        self.ok = false;
                    }
                }
            }
            ids::DIFF => {
                if self.primary.text.is_empty() && self.secondary.text.is_empty() {
                    self.ok = true;
                    self.status = "两侧输入文本".into();
                    return;
                }
                let result = diff_tool::line_diff(&self.primary.text, &self.secondary.text);
                self.status = format!("+{}  -{}", result.inserts, result.deletes);
                self.ok = true;
                self.diff = Some(result);
            }
            ids::JSON_DIFF => {
                if self.primary.text.trim().is_empty() && self.secondary.text.trim().is_empty() {
                    self.ok = true;
                    self.status = "两侧分别输入 JSON".into();
                    return;
                }
                match json_diff_tool::compare(&self.primary.text, &self.secondary.text) {
                    Ok(result) => {
                        self.status = if result.same {
                            "相同".into()
                        } else {
                            format!("{} 处差异", result.count)
                        };
                        self.ok = true;
                        self.json_diff = Some(result);
                    }
                    Err(err) => {
                        self.status = err;
                        self.ok = false;
                    }
                }
            }
            _ => {
                self.status = "未知检查工具".into();
                self.ok = false;
            }
        }
    }
}

pub fn view(s: &App, theme: &Theme, k: &Kit) -> El {
    match s.inspector.tool_id {
        ids::JWT => jwt_view(s, theme, k),
        ids::REGEX => regex_view(s, theme, k),
        ids::CRON => cron_view(s, theme, k),
        ids::URL_PARSE => url_view(s, theme, k),
        ids::DIFF => diff_view(s, theme, k),
        ids::JSON_DIFF => json_diff_view(s, theme, k),
        _ => widgets::tool_page(theme, k, widgets::toolbar_bar([], []), col()),
    }
}

fn paste_clear(k: &Kit) -> (El, El) {
    (
        widgets::ghost_button_tx(
            k,
            "粘贴",
            widgets::clipboard_into(widgets::PasteTarget::InspectorPrimary),
        ),
        widgets::ghost_button(k, "清空", |s: &mut App| s.inspector.clear()),
    )
}

fn jwt_view(s: &App, theme: &Theme, k: &Kit) -> El {
    let (paste, clear) = paste_clear(k);
    let mut rows: Vec<(String, String)> = Vec::new();
    if let Some(decoded) = &s.inspector.jwt {
        rows.push(("Header".into(), decoded.header_raw.clone()));
        rows.push(("Payload".into(), decoded.payload_raw.clone()));
        rows.push(("Signature".into(), decoded.signature_raw.clone()));
        if let Some(alg) = &decoded.alg {
            rows.push(("alg".into(), alg.clone()));
        }
        if let Some(exp) = &decoded.exp {
            let tag = if exp.expired {
                "已过期"
            } else {
                "未过期"
            };
            rows.push(("exp".into(), format!("{} · {tag}", exp.utc_display)));
        }
        rows.push(("注意".into(), decoded.unsigned_notice.to_string()));
    }
    widgets::tool_page(
        theme,
        k,
        widgets::toolbar_bar([], [paste, clear]),
        col()
            .w_full()
            .h_full()
            .gap(8.0)
            .min_h(0.0)
            .child(widgets::warning_banner(theme, widgets::JWT_WARNING))
            .child(
                widgets::split_workbench(
                    widgets::io_pane(
                        theme,
                        k,
                        "JWT",
                        None,
                        widgets::editor_area(
                            k,
                            &s.inspector.primary,
                            "header.payload.signature",
                            12,
                            |s: &mut App| &mut s.inspector.primary,
                            |s: &mut App, _| s.inspector.refresh(),
                        ),
                    ),
                    labeled_rows(theme, k, "解码", &rows),
                )
                .grow(1.0),
            ),
    )
}

fn regex_view(s: &App, theme: &Theme, k: &Kit) -> El {
    let (paste, clear) = paste_clear(k);
    let pattern = TextInput::new(&s.inspector.primary)
        .placeholder("Rust regex 模式")
        .width(None)
        .on_edit(|s: &mut App| &mut s.inspector.primary)
        .on_change(|s: &mut App, _| s.inspector.refresh())
        .build(k)
        .w_full();
    let replacement = TextInput::new(&s.inspector.replacement)
        .placeholder("替换（可选）")
        .width(Some(220.0))
        .on_edit(|s: &mut App| &mut s.inspector.replacement)
        .on_change(|s: &mut App, _| s.inspector.refresh())
        .build(k);
    let mut rows: Vec<(String, String)> = Vec::new();
    if let Some(result) = &s.inspector.regex {
        rows.push(("说明".into(), result.syntax_note.to_string()));
        if let Some(replaced) = &result.replaced {
            rows.push(("替换结果".into(), replaced.clone()));
        }
        for (i, m) in result.matches.iter().enumerate() {
            rows.push((
                format!("匹配 {}", i + 1),
                format!("{}  [{}..{}]", m.full, m.start, m.end),
            ));
            for cap in &m.captures {
                let name = cap.name.clone().unwrap_or_else(|| "?".into());
                rows.push((format!("  {name}"), cap.text.clone()));
            }
        }
    }
    widgets::tool_page(
        theme,
        k,
        widgets::toolbar_bar([replacement], [paste, clear]),
        col()
            .w_full()
            .h_full()
            .gap(8.0)
            .min_h(0.0)
            .child(pattern)
            .child(
                widgets::split_workbench(
                    widgets::io_pane(
                        theme,
                        k,
                        "文本",
                        None,
                        widgets::editor_area(
                            k,
                            &s.inspector.secondary,
                            "待匹配文本…",
                            12,
                            |s: &mut App| &mut s.inspector.secondary,
                            |s: &mut App, _| s.inspector.refresh(),
                        ),
                    ),
                    labeled_rows(theme, k, "结果", &rows),
                )
                .grow(1.0),
            ),
    )
}

fn cron_view(s: &App, theme: &Theme, k: &Kit) -> El {
    let (paste, clear) = paste_clear(k);
    let zones = widgets::cluster(
        theme,
        k,
        [Zone::Local, Zone::Utc].into_iter().map(|zone| {
            widgets::chip(
                theme,
                k,
                zone.label(),
                s.inspector.zone == zone,
                move |s: &mut App| {
                    s.inspector.zone = zone;
                    s.inspector.refresh();
                },
            )
        }),
    );
    let expr = TextInput::new(&s.inspector.primary)
        .placeholder("5 段 cron，例如 0 9 * * 1-5")
        .width(None)
        .on_edit(|s: &mut App| &mut s.inspector.primary)
        .on_change(|s: &mut App, _| s.inspector.refresh())
        .on_submit(|s: &mut App, _| s.inspector.refresh())
        .build(k)
        .w_full();
    let mut rows: Vec<(String, String)> = Vec::new();
    if let Some(result) = &s.inspector.cron {
        rows.push(("表达式".into(), result.normalized_expr.clone()));
        rows.push(("时区".into(), result.zone_label.to_string()));
        for (i, next) in result.next.iter().enumerate() {
            rows.push((format!("#{}", i + 1), next.clone()));
        }
    }
    widgets::tool_page(
        theme,
        k,
        widgets::toolbar_bar([zones], [paste, clear]),
        col()
            .w_full()
            .h_full()
            .gap(8.0)
            .min_h(0.0)
            .child(widgets::related_links(
                theme,
                k,
                &[(ids::CRON_PRESETS, "Cron presets")],
            ))
            .child(expr)
            .child(labeled_rows(theme, k, "下次运行", &rows).grow(1.0)),
    )
}

fn url_view(s: &App, theme: &Theme, k: &Kit) -> El {
    let (paste, clear) = paste_clear(k);
    let field = TextInput::new(&s.inspector.primary)
        .placeholder("https://…")
        .width(None)
        .on_edit(|s: &mut App| &mut s.inspector.primary)
        .on_change(|s: &mut App, _| s.inspector.refresh())
        .on_submit(|s: &mut App, _| s.inspector.refresh())
        .build(k)
        .w_full();
    let mut rows: Vec<(String, String)> = Vec::new();
    if let Some(parts) = &s.inspector.url {
        rows.extend([
            ("href".into(), parts.href.clone()),
            ("scheme".into(), parts.scheme.clone()),
            ("host".into(), parts.host.clone()),
            (
                "port".into(),
                parts.port.map(|p| p.to_string()).unwrap_or_default(),
            ),
            ("path".into(), parts.path.clone()),
            ("query".into(), parts.query.clone()),
            ("fragment".into(), parts.fragment.clone()),
            ("username".into(), parts.username.clone()),
            ("password".into(), parts.password.clone()),
        ]);
        for (k, v) in &parts.query_pairs {
            rows.push((format!("? {k}"), v.clone()));
        }
    }
    widgets::tool_page(
        theme,
        k,
        widgets::toolbar_bar([], [paste, clear]),
        col()
            .w_full()
            .h_full()
            .gap(8.0)
            .min_h(0.0)
            .child(field)
            .child(labeled_rows(theme, k, "各段", &rows).grow(1.0)),
    )
}

fn diff_view(s: &App, theme: &Theme, k: &Kit) -> El {
    let (paste, clear) = paste_clear(k);
    let paste_right = widgets::ghost_button_tx(
        k,
        "粘贴右侧",
        widgets::clipboard_into(widgets::PasteTarget::InspectorSecondary),
    );
    let mut list = col().w_full().gap(1.0).padding(6.0);
    if let Some(result) = &s.inspector.diff {
        for (i, line) in result.lines.iter().enumerate() {
            let (fg, prefix) = match line.kind {
                LineKind::Equal => (theme.text, "  "),
                LineKind::Insert => (theme.success, "+ "),
                LineKind::Delete => (theme.error, "- "),
            };
            list = list.child(
                text(format!("{prefix}{}", line.text))
                    .key(format!("diff-{i}"))
                    .font(TextStyle::new(12.0, 400.0).mono())
                    .color(fg)
                    .wrap()
                    .w_full(),
            );
        }
    }
    let result = el()
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(list);
    widgets::tool_page(
        theme,
        k,
        widgets::toolbar_bar([], [paste, paste_right, clear]),
        col()
            .w_full()
            .h_full()
            .gap(8.0)
            .min_h(0.0)
            .child(
                widgets::split_workbench(
                    widgets::io_pane(
                        theme,
                        k,
                        "左侧",
                        None,
                        widgets::editor_area(
                            k,
                            &s.inspector.primary,
                            "原文本…",
                            10,
                            |s: &mut App| &mut s.inspector.primary,
                            |s: &mut App, _| s.inspector.refresh(),
                        ),
                    ),
                    widgets::io_pane(
                        theme,
                        k,
                        "右侧",
                        None,
                        widgets::editor_area(
                            k,
                            &s.inspector.secondary,
                            "新文本…",
                            10,
                            |s: &mut App| &mut s.inspector.secondary,
                            |s: &mut App, _| s.inspector.refresh(),
                        ),
                    ),
                )
                .grow(1.0),
            )
            .child(
                widgets::io_pane(theme, k, "差异", None, result)
                    .h(180.0)
                    .grow(0.8),
            ),
    )
}

fn json_diff_view(s: &App, theme: &Theme, k: &Kit) -> El {
    let (paste, clear) = paste_clear(k);
    let paste_right = widgets::ghost_button_tx(
        k,
        "粘贴右侧",
        widgets::clipboard_into(widgets::PasteTarget::InspectorSecondary),
    );
    let mut rows: Vec<(String, String)> = Vec::new();
    if let Some(diff) = &s.inspector.json_diff {
        if diff.same {
            rows.push(("结果".into(), "相同".into()));
        } else {
            rows.push(("差异数".into(), diff.count.to_string()));
            for (i, line) in diff.lines.iter().take(40).enumerate() {
                rows.push((format!("差异 {}", i + 1), line.clone()));
            }
        }
    }
    let result = labeled_rows(theme, k, "差异", &rows);
    widgets::tool_page(
        theme,
        k,
        widgets::toolbar_bar([], [paste, paste_right, clear]),
        col()
            .w_full()
            .h_full()
            .gap(8.0)
            .min_h(0.0)
            .child(
                widgets::split_workbench(
                    widgets::io_pane(
                        theme,
                        k,
                        "左侧",
                        None,
                        widgets::editor_area(
                            k,
                            &s.inspector.primary,
                            "左侧 JSON…",
                            10,
                            |s: &mut App| &mut s.inspector.primary,
                            |s: &mut App, _| s.inspector.refresh(),
                        ),
                    ),
                    widgets::io_pane(
                        theme,
                        k,
                        "右侧",
                        None,
                        widgets::editor_area(
                            k,
                            &s.inspector.secondary,
                            "右侧 JSON…",
                            10,
                            |s: &mut App| &mut s.inspector.secondary,
                            |s: &mut App, _| s.inspector.refresh(),
                        ),
                    ),
                )
                .grow(1.0),
            )
            .child(result.h(180.0).grow(0.8)),
    )
}

fn labeled_rows(theme: &Theme, k: &Kit, caption: &str, rows: &[(String, String)]) -> El {
    let copy_all = if rows.is_empty() {
        None
    } else {
        let joined = rows
            .iter()
            .map(|(l, v)| format!("{l}: {v}"))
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
    let body = if rows.is_empty() {
        text("结果会显示在这里")
            .font(TextStyle::new(12.0, 400.0))
            .color(theme.faint)
            .padding(10.0)
    } else {
        let mut list = col().w_full().gap(2.0).padding(6.0);
        for (i, (label, value)) in rows.iter().enumerate() {
            let copied = value.clone();
            list = list.child(
                row()
                    .key(format!("insp-{i}-{label}"))
                    .w_full()
                    .gap(8.0)
                    .px(6.0)
                    .py(5.0)
                    .center_y()
                    .child(
                        text(label.clone())
                            .font(TextStyle::new(11.0, 500.0))
                            .color(theme.muted)
                            .w(92.0),
                    )
                    .child(
                        text(value.clone())
                            .font(TextStyle::new(12.0, 400.0).mono())
                            .color(theme.text)
                            .wrap()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(widgets::copy_icon_button(
                        k,
                        move |s: &mut App, tx: &mut Tx| {
                            tx.copy(copied.clone());
                            s.notice = "已复制（保留换行）".into();
                        },
                    )),
            );
        }
        el().w_full()
            .h_full()
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(list)
    };
    widgets::io_pane(theme, k, caption, copy_all, body)
}
