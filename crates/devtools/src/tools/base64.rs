use devtools_tools::base64::{self as b64, Alphabet, Base64Mode};
use rune::{El, TextEdit, Tx};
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
        if s.base64.input.text.is_empty() {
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
        Base64Mode::ALL.iter().map(|mode| {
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
        }),
    );
    let alpha_chips = widgets::cluster(
        theme,
        k,
        Alphabet::ALL.iter().map(|alpha| {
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
        }),
    );

    let paste = widgets::ghost_button_tx(
        k,
        format!("粘贴 {}", widgets::paste_hint()),
        widgets::clipboard_into(widgets::PasteTarget::Base64),
    );
    let clear = widgets::ghost_button(k, "清空", |s: &mut App| {
        s.base64.input.replace_text("");
        s.base64.convert();
    });
    let copy = widgets::copy_icon_button(k, |s: &mut App, tx: &mut Tx| {
        tx.copy(s.base64.output.text.clone());
        s.notice = "已复制（保留换行）".into();
    });

    widgets::tool_page(
        theme,
        k,
        "Base64",
        "编码或解码 Base64，可选标准或 URL-safe 字母表。",
        widgets::status_pill(theme, k, s.base64.status.clone(), kind),
        widgets::toolbar_bar([mode_chips, alpha_chips], [paste, clear]),
        widgets::split_workbench(
            widgets::io_pane(
                theme,
                k,
                "输入",
                None,
                widgets::editor_area(
                    k,
                    &s.base64.input,
                    "输入原文或 Base64…",
                    12,
                    |s: &mut App| &mut s.base64.input,
                    |s, _| s.base64.convert(),
                ),
            ),
            widgets::io_pane(
                theme,
                k,
                "结果",
                Some(copy),
                widgets::output_editor(k, &s.base64.output, 12),
            ),
        ),
    )
}
