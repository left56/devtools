use devtools_tools::base64::{self as b64, Alphabet, Base64Mode};
use rune::{El, TextEdit, TextStyle, Tx, col, el, row, text};
use rune_kit::Kit;

use crate::app::App;
use crate::theme::Theme;
use crate::widgets::{self, StatusKind};

pub struct Base64State {
    pub input: TextEdit,
    pub output: TextEdit,
    pub mode: Base64Mode,
    pub alphabet: Alphabet,
    pub status: String,
    pub ok: bool,
}

impl Base64State {
    pub fn new() -> Self {
        let mut this = Self {
            input: TextEdit::new(""),
            output: TextEdit::new(""),
            mode: Base64Mode::default_mode(),
            alphabet: Alphabet::Standard,
            status: "等待输入".into(),
            ok: true,
        };
        this.convert();
        this
    }

    pub fn convert(&mut self) {
        let raw = self.input.text.clone();
        if raw.is_empty() {
            self.output.replace_text("");
            self.status = "等待输入".into();
            self.ok = true;
            return;
        }
        match b64::convert_mode(&raw, self.mode, self.alphabet) {
            Ok(rows) => {
                let out = rows
                    .into_iter()
                    .map(|(_, value)| value)
                    .collect::<Vec<_>>()
                    .join("\n");
                self.output.replace_text(out);
                self.status = match self.mode {
                    Base64Mode::Encode => "已编码".into(),
                    Base64Mode::Decode => "已解码".into(),
                };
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
    let kind = if s.base64.ok {
        StatusKind::Success
    } else {
        StatusKind::Error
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
                        text("Base64")
                            .font(TextStyle::new(18.0, 600.0))
                            .color(theme.text),
                    )
                    .child(widgets::status_pill(
                        theme,
                        k,
                        s.base64.status.clone(),
                        kind,
                    ))
                    .child(el().grow(1.0)),
            )
            .child(widgets::toolbar([
                row()
                    .gap(6.0)
                    .center_y()
                    .children(Base64Mode::ALL.iter().map(|mode| {
                        let mode = *mode;
                        widgets::chip(
                            theme,
                            k,
                            mode.label(),
                            s.base64.mode == mode,
                            move |s: &mut App| {
                                s.base64.mode = mode;
                                s.base64.convert();
                            },
                        )
                    })),
                row()
                    .gap(6.0)
                    .center_y()
                    .children(Alphabet::ALL.iter().map(|alpha| {
                        let alpha = *alpha;
                        widgets::chip(
                            theme,
                            k,
                            alpha.label(),
                            s.base64.alphabet == alpha,
                            move |s: &mut App| {
                                s.base64.alphabet = alpha;
                                s.base64.convert();
                            },
                        )
                    })),
                widgets::secondary_button(
                    k,
                    "粘贴",
                    widgets::clipboard_into(widgets::PasteTarget::Base64),
                ),
                widgets::secondary_button(k, "清空", |s: &mut App, _| {
                    s.base64.input.replace_text("");
                    s.base64.convert();
                }),
                widgets::secondary_button(k, "复制结果", |s: &mut App, tx: &mut Tx| {
                    tx.copy(s.base64.output.text.clone());
                    s.notice = "已复制（保留换行）".into();
                }),
            ]))
            .child(widgets::section_label(theme, "输入"))
            .child(
                widgets::input_area(
                    k,
                    &s.base64.input,
                    "输入原文或 Base64…",
                    8,
                    |s: &mut App| &mut s.base64.input,
                    |s, _| s.base64.convert(),
                )
                .grow(1.0),
            )
            .child(widgets::section_label(theme, "结果"))
            .child(widgets::output_area(k, &s.base64.output, 8).grow(1.0)),
    )
}
