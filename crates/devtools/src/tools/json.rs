use std::collections::BTreeSet;

use devtools_tools::json::{self as json_tool, FormatOptions, IndentStyle, JsonDocument, JsonKind};
use rune::{Cursor, El, ScrollSpec, TextEdit, TextStyle, Tx, col, el, text};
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
    pub collapsed: BTreeSet<usize>,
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
            collapsed: BTreeSet::new(),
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
            self.collapsed.clear();
            return;
        }
        match JsonDocument::parse(&raw) {
            Ok(doc) => {
                self.status = format!("有效 JSON · {} 个节点", doc.nodes().len());
                self.ok = true;
                self.tree = Some(doc);
                self.collapsed.clear();
            }
            Err(err) => {
                self.status = err.to_string();
                self.ok = false;
                self.tree = None;
                self.collapsed.clear();
            }
        }
    }

    pub fn toggle_node(&mut self, id: usize) {
        if !self.collapsed.remove(&id) {
            self.collapsed.insert(id);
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

    let mode_chips = widgets::cluster(
        theme,
        k,
        [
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
        ],
    );

    let indent_chips = widgets::cluster(
        theme,
        k,
        IndentStyle::ALL.iter().map(|style| {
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
        }),
    );

    let result: El = match s.json.mode {
        JsonMode::Format => {
            let src = s.json.output.text.clone();
            let spans = widgets::highlight_json(&src, theme);
            col()
                .key("json-format-out")
                .w_full()
                .h_full()
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(widgets::syntax_document(theme, &src, spans))
        }
        JsonMode::Tree => tree_view(s, theme, k),
    };

    let paste = widgets::ghost_button_tx(
        k,
        format!("粘贴 {}", widgets::paste_hint()),
        widgets::clipboard_into(widgets::PasteTarget::Json),
    );
    let clear = widgets::ghost_button(k, "清空", |s: &mut App| {
        s.json.input.replace_text("");
        s.json.output.replace_text("");
        s.json.preview_status();
    });
    let format = widgets::primary_button(k, "格式化", |s: &mut App| s.json.format());
    let copy = widgets::copy_icon_button(k, |s: &mut App, tx: &mut Tx| {
        let text = if s.json.mode == JsonMode::Tree {
            s.json
                .tree
                .as_ref()
                .map(|doc| doc.format(true))
                .unwrap_or_else(|| s.json.output.text.clone())
        } else {
            s.json.output.text.clone()
        };
        tx.copy(text);
        s.notice = "已复制（保留换行）".into();
    });

    widgets::tool_page(
        theme,
        k,
        "JSON",
        "格式化、压缩或检查 JSON，长行会在输出中换行。",
        widgets::status_pill(theme, k, s.json.status.clone(), status_kind),
        widgets::toolbar_bar([mode_chips, indent_chips], [paste, clear, format]),
        widgets::split_workbench(
            widgets::io_pane(
                theme,
                k,
                "输入",
                None,
                widgets::editor_area(
                    k,
                    &s.json.input,
                    "粘贴 JSON…",
                    14,
                    |s: &mut App| &mut s.json.input,
                    |s, _| s.json.preview_status(),
                ),
            ),
            widgets::io_pane(
                theme,
                k,
                if s.json.mode == JsonMode::Tree {
                    "树视图"
                } else {
                    "结果"
                },
                Some(copy),
                result,
            ),
        ),
    )
}

fn tree_view(s: &App, theme: &Theme, k: &Kit) -> El {
    let Some(doc) = s.json.tree.as_ref() else {
        return text("输入有效 JSON 后在此以文档形式显示。")
            .font(TextStyle::new(13.0, 400.0))
            .color(theme.muted)
            .padding(10.0);
    };

    let mut list = col().key("json-tree").w_full().gap(0.0);
    let mut hidden = BTreeSet::new();
    for (i, node) in doc.nodes().iter().enumerate() {
        if let Some(parent) = node.parent
            && (hidden.contains(&parent) || s.json.collapsed.contains(&parent))
        {
            hidden.insert(i);
            continue;
        }
        list = list.child(tree_row(theme, k, doc, i, s.json.collapsed.contains(&i)));
    }
    col()
        .key("json-tree-scroll")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(list)
}

fn tree_row(theme: &Theme, k: &Kit, doc: &JsonDocument, id: usize, collapsed: bool) -> El {
    let node = &doc.nodes()[id];
    let depth = depth_of(doc, id);
    let value = if node.kind.is_container() {
        node.preview.clone()
    } else {
        doc.node_value(id).unwrap_or_else(|| node.preview.clone())
    };
    let key = if id == 0 && node.label == "$" {
        String::new()
    } else {
        node.label.clone()
    };
    let key_color = theme.syn_key;
    let value_color = match node.kind {
        JsonKind::String => theme.syn_string,
        JsonKind::Number => theme.syn_number,
        JsonKind::Boolean | JsonKind::Null => theme.syn_bool,
        JsonKind::Object | JsonKind::Array => theme.muted,
    };

    let mut line = String::new();
    let mut spans = Vec::new();
    if node.kind.is_container() {
        let chev = if collapsed { "▸ " } else { "▾ " };
        line.push_str(chev);
        spans.push(rune::Span::new(0, chev.len()).color(theme.faint));
    } else {
        line.push_str("  ");
    }
    if !key.is_empty() {
        let start = line.len();
        line.push_str(&key);
        spans.push(rune::Span::new(start, line.len()).color(key_color));
        let sep = line.len();
        line.push_str(": ");
        spans.push(rune::Span::new(sep, line.len()).color(theme.syn_punct));
    }
    let v_start = line.len();
    line.push_str(&value);
    spans.push(rune::Span::new(v_start, line.len()).color(value_color));

    let body = text(line)
        .font(TextStyle::new(13.0, 400.0).mono())
        .color(theme.text)
        .w_full()
        .min_w(0.0)
        .wrap()
        .spans(spans);

    let row = el()
        .key(format!("json-node-{id}"))
        .w_full()
        .pl(10.0 + depth as f32 * 14.0)
        .pr(8.0)
        .py(1.5)
        .radius(k.radius.sm)
        .child(body);

    if node.kind.is_container() {
        row.role("button")
            .label(if collapsed { "展开" } else { "折叠" })
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut App| s.json.toggle_node(id))
    } else {
        row
    }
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
