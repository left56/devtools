use devtools_tools::json::{self as json_tool, FormatOptions, IndentStyle, JsonDocument};
use rune::{El, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text};
use rune_kit::Kit;

use crate::app::App;
use crate::theme::Theme;
use crate::widgets::{self, StatusKind};

pub struct JsonState {
    pub input: TextEdit,
    pub output: TextEdit,
    pub indent: IndentStyle,
    pub mode: JsonMode,
    pub status: String,
    pub ok: bool,
    pub tree: Option<JsonDocument>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum JsonMode {
    Format,
    Tree,
}

impl JsonState {
    pub fn new() -> Self {
        let mut this = Self {
            input: TextEdit::new(""),
            output: TextEdit::new(""),
            indent: IndentStyle::default_style(),
            mode: JsonMode::Format,
            status: "等待输入".into(),
            ok: true,
            tree: None,
        };
        this.preview_status();
        this
    }

    pub fn preview_status(&mut self) {
        let raw = self.input.text.clone();
        if raw.trim().is_empty() {
            self.status = "等待输入".into();
            self.ok = true;
            self.tree = None;
            return;
        }
        match JsonDocument::parse(&raw) {
            Ok(doc) => {
                self.status = format!("有效 JSON · {} 个节点", doc.nodes().len());
                self.ok = true;
                self.tree = Some(doc);
            }
            Err(err) => {
                self.status = err.to_string();
                self.ok = false;
                self.tree = None;
            }
        }
    }

    pub fn format(&mut self) {
        self.preview_status();
        let mut opts = FormatOptions::default_options();
        opts.indent = self.indent;
        match json_tool::format_with_options(&self.input.text, opts) {
            Ok(formatted) => {
                self.output.replace_text(formatted);
                if self.ok {
                    self.status = "已格式化（长行会自动换行）".into();
                }
            }
            Err(err) => {
                self.status = err.to_string();
                self.ok = false;
            }
        }
    }
}

pub fn view(s: &App, theme: &Theme, k: &Kit) -> El {
    let status_kind = if s.json.ok {
        if s.json.input.text.trim().is_empty() {
            StatusKind::Neutral
        } else {
            StatusKind::Success
        }
    } else {
        StatusKind::Error
    };

    let indent_chips = row()
        .gap(6.0)
        .center_y()
        .children(IndentStyle::ALL.iter().map(|style| {
            let style = *style;
            widgets::chip(
                theme,
                k,
                style.label(),
                s.json.indent == style,
                move |s: &mut App| {
                    s.json.indent = style;
                },
            )
        }));

    let mode_chips = row().gap(6.0).center_y().children([
        widgets::chip(
            theme,
            k,
            "格式化",
            s.json.mode == JsonMode::Format,
            |s: &mut App| {
                s.json.mode = JsonMode::Format;
            },
        ),
        widgets::chip(
            theme,
            k,
            "树视图",
            s.json.mode == JsonMode::Tree,
            |s: &mut App| {
                s.json.mode = JsonMode::Tree;
                s.json.preview_status();
            },
        ),
    ]);

    let result: El = match s.json.mode {
        JsonMode::Format => widgets::output_area(k, &s.json.output, 12),
        JsonMode::Tree => tree_view(s, theme, k),
    };

    widgets::pane(
        theme,
        k,
        col()
            .w_full()
            .h_full()
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(
                        text("JSON")
                            .font(TextStyle::new(18.0, 600.0))
                            .color(theme.text),
                    )
                    .child(widgets::status_pill(
                        theme,
                        k,
                        s.json.status.clone(),
                        status_kind,
                    ))
                    .child(el().grow(1.0)),
            )
            .child(widgets::toolbar([
                mode_chips,
                indent_chips,
                widgets::primary_button(k, "格式化", |s: &mut App| s.json.format()),
                widgets::secondary_button(
                    k,
                    "粘贴",
                    widgets::clipboard_into(widgets::PasteTarget::Json),
                ),
                widgets::secondary_button(k, "清空", |s: &mut App, _| {
                    s.json.input.replace_text("");
                    s.json.output.replace_text("");
                    s.json.preview_status();
                }),
                widgets::secondary_button(k, "复制结果", |s: &mut App, tx: &mut Tx| {
                    tx.copy(s.json.output.text.clone());
                    s.notice = "已复制（保留换行）".into();
                }),
            ]))
            .child(widgets::section_label(theme, "输入"))
            .child(
                widgets::input_area(
                    k,
                    &s.json.input,
                    "粘贴 JSON…",
                    10,
                    |s: &mut App| &mut s.json.input,
                    |s, _| s.json.preview_status(),
                )
                .grow(1.0),
            )
            .child(widgets::section_label(theme, "结果（长行自动换行）"))
            .child(result.grow(1.0)),
    )
}

fn tree_view(s: &App, theme: &Theme, k: &Kit) -> El {
    let Some(doc) = s.json.tree.as_ref() else {
        return el()
            .w_full()
            .grow(1.0)
            .padding(12.0)
            .radius(k.radius.md)
            .fill(theme.elevated)
            .border(1.0, theme.border_subtle)
            .child(
                text("输入有效 JSON 后在此显示树。")
                    .font(TextStyle::new(13.0, 400.0))
                    .color(theme.muted),
            );
    };

    let mut list = col().key("json-tree").w_full().gap(2.0);
    for (i, node) in doc.nodes().iter().enumerate() {
        let depth = depth_of(doc, i);
        let line = if node.kind.is_container() {
            format!("{}  {}  ·  {}", node.label, node.kind.label(), node.preview)
        } else {
            format!("{}  {}", node.label, node.preview)
        };
        list = list.child(
            el().key(format!("json-node-{i}"))
                .w_full()
                .pl(12.0 + depth as f32 * 16.0)
                .pr(8.0)
                .py(3.0)
                .radius(k.radius.sm)
                .child(
                    text(line)
                        .font(TextStyle::new(12.5, 400.0).mono())
                        .color(theme.text)
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                ),
        );
    }
    col()
        .key("json-tree-scroll")
        .w_full()
        .grow(1.0)
        .min_h(80.0)
        .padding(8.0)
        .radius(k.radius.md)
        .fill(theme.elevated)
        .border(1.0, theme.border_subtle)
        .scroll(ScrollSpec::default())
        .child(list)
}

fn depth_of(doc: &JsonDocument, mut id: usize) -> usize {
    let mut depth = 0;
    while let Some(parent) = doc.node(id).and_then(|n| n.parent) {
        depth += 1;
        id = parent;
        if depth > 64 {
            break;
        }
    }
    depth
}
