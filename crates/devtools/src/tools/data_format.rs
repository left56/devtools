use devtools_tools::data_format::{self as df, FormatKind};
use rune::{El, TextEdit, TextStyle, Tx, col, el, row, text};
use rune_kit::Kit;

use crate::app::App;
use crate::theme::Theme;
use crate::widgets::{self, StatusKind};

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
    let kind = if s.data_format.ok {
        StatusKind::Success
    } else {
        StatusKind::Error
    };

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
                        text("数据格式")
                            .font(TextStyle::new(18.0, 600.0))
                            .color(theme.text),
                    )
                    .child(widgets::status_pill(
                        theme,
                        k,
                        s.data_format.status.clone(),
                        kind,
                    ))
                    .child(el().grow(1.0)),
            )
            .child(widgets::toolbar([
                row()
                    .gap(6.0)
                    .center_y()
                    .child(widgets::section_label(theme, "输入"))
                    .children(input_chips),
                row()
                    .gap(6.0)
                    .center_y()
                    .child(widgets::section_label(theme, "输出"))
                    .children(output_chips),
                widgets::secondary_button(
                    k,
                    "粘贴",
                    widgets::clipboard_into(widgets::PasteTarget::DataFormat),
                ),
                widgets::secondary_button(k, "清空", |s: &mut App, _| {
                    s.data_format.input.replace_text("");
                    s.data_format.convert();
                }),
                widgets::secondary_button(k, "复制结果", |s: &mut App, tx: &mut Tx| {
                    tx.copy(s.data_format.output.text.clone());
                    s.notice = "已复制（保留换行）".into();
                }),
            ]))
            .child(widgets::section_label(theme, "输入"))
            .child(
                widgets::input_area(
                    k,
                    &s.data_format.input,
                    "粘贴 JSON / YAML / TOML / XML…",
                    8,
                    |s: &mut App| &mut s.data_format.input,
                    |s, _| s.data_format.convert(),
                )
                .grow(1.0),
            )
            .child(widgets::section_label(theme, "结果（长行自动换行）"))
            .child(widgets::output_area(k, &s.data_format.output, 8).grow(1.0)),
    )
}
