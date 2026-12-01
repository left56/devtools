use devtools_core::ids;
use devtools_tools::data_format::{self as df, FormatKind};
use rune::{El, TextEdit, Tx, col};
use rune_kit::Kit;

use crate::app::App;
use crate::theme::Theme;
use crate::widgets;

pub struct DataFormatState {
    pub input: TextEdit,
    pub output: TextEdit,
    pub input_kind: Option<FormatKind>,
    pub output_kind: FormatKind,
    pub status: String,
    pub ok: bool,
}

impl DataFormatState {
    pub fn new() -> Self {
        let mut this = Self {
            input: TextEdit::new(""),
            output: TextEdit::new(""),
            input_kind: None,
            output_kind: FormatKind::default_output(),
            status: "等待输入".into(),
            ok: true,
        };
        this.convert();
        this
    }

    pub fn convert(&mut self) {
        let raw = self.input.text.clone();
        if raw.trim().is_empty() {
            self.output.replace_text("");
            self.status = "等待输入".into();
            self.ok = true;
            return;
        }
        match df::convert(&raw, self.input_kind, self.output_kind) {
            Ok((detected, out)) => {
                self.output.replace_text(out);
                self.status = format!(
                    "已识别为 {} → {}",
                    detected.label(),
                    self.output_kind.label()
                );
                self.ok = true;
            }
            Err(err) => {
                self.status = err;
                self.ok = false;
            }
        }
    }
}

pub fn view(s: &App, theme: &Theme, k: &Kit) -> El {
    let mut input_chips = vec![widgets::chip(
        theme,
        k,
        "自动",
        s.data_format.input_kind.is_none(),
        |s: &mut App| {
            s.data_format.input_kind = None;
            s.data_format.convert();
        },
    )];
    for fmt in FormatKind::ALL {
        input_chips.push(widgets::chip(
            theme,
            k,
            fmt.label(),
            s.data_format.input_kind == Some(fmt),
            move |s: &mut App| {
                s.data_format.input_kind = Some(fmt);
                s.data_format.convert();
            },
        ));
    }

    let output_chips = FormatKind::ALL.iter().map(|fmt| {
        let fmt = *fmt;
        widgets::chip(
            theme,
            k,
            fmt.label(),
            s.data_format.output_kind == fmt,
            move |s: &mut App| {
                s.data_format.output_kind = fmt;
                s.data_format.convert();
            },
        )
    });

    let paste = widgets::ghost_button_tx(
        k,
        "粘贴",
        widgets::clipboard_into(widgets::PasteTarget::DataFormat),
    );
    let clear = widgets::ghost_button(k, "清空", |s: &mut App| {
        s.data_format.input.replace_text("");
        s.data_format.convert();
    });
    let copy = widgets::copy_icon_button(k, |s: &mut App, tx: &mut Tx| {
        tx.copy(s.data_format.output.text.clone());
        s.notice = "已复制（保留换行）".into();
    });

    widgets::tool_page(
        theme,
        k,
        widgets::toolbar_bar(
            [
                widgets::cluster(theme, k, input_chips),
                widgets::cluster(theme, k, output_chips),
            ],
            [paste, clear],
        ),
        col()
            .w_full()
            .h_full()
            .gap(8.0)
            .min_h(0.0)
            .child(widgets::related_links(
                theme,
                k,
                &[
                    (ids::XML_TOOL, "XML"),
                    (ids::JSON_CSV, "JSON ↔ CSV"),
                    (ids::JSON, "JSON"),
                ],
            ))
            .child(
                widgets::split_workbench(
                    widgets::io_pane(
                        theme,
                        k,
                        "输入",
                        None,
                        widgets::editor_area(
                            k,
                            &s.data_format.input,
                            "粘贴 JSON / YAML / TOML / XML…",
                            12,
                            |s: &mut App| &mut s.data_format.input,
                            |s, _| s.data_format.convert(),
                        ),
                    ),
                    widgets::io_pane(
                        theme,
                        k,
                        "结果",
                        Some(copy),
                        widgets::output_editor(k, &s.data_format.output, 12),
                    ),
                )
                .grow(1.0),
            ),
    )
}
