//! Shared chrome widgets for the Rune spike.

use rune::{Cursor, El, TextStyle, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Kit, TextArea};

use crate::theme::Theme;

pub fn primary_button<S: 'static>(
    k: &Kit,
    label: impl Into<String>,
    on: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(label)
        .variant(ButtonVariant::Contrast)
        .on_press(on)
        .build(k)
}

pub fn secondary_button<S: 'static>(
    k: &Kit,
    label: impl Into<String>,
    on: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    Button::new(label)
        .variant(ButtonVariant::Outline)
        .on_press_tx(on)
        .build(k)
}

pub fn chip<S: 'static>(
    theme: &Theme,
    k: &Kit,
    label: impl Into<String>,
    active: bool,
    on: impl Fn(&mut S) + 'static,
) -> El {
    let label = label.into();
    let (bg, fg, border) = if active {
        (theme.selected, theme.accent, theme.accent_muted)
    } else {
        (theme.panel, theme.muted, theme.border_subtle)
    };
    el().key(format!("chip-{label}"))
        .role("button")
        .label(label.clone())
        .cursor(Cursor::Pointer)
        .px(8.0)
        .py(3.0)
        .radius(k.radius.sm)
        .fill(bg)
        .border(1.0, border)
        .child(text(label).font(TextStyle::new(11.0, 500.0)).color(fg))
        .on_press(on)
}

pub fn status_pill(theme: &Theme, k: &Kit, label: impl Into<String>, kind: StatusKind) -> El {
    let (fg, bg, border) = match kind {
        StatusKind::Neutral => (theme.muted, theme.elevated, theme.border_subtle),
        StatusKind::Accent => (theme.accent, theme.selected, theme.accent_muted),
        StatusKind::Warning => (theme.warning, theme.warning_bg, theme.border_subtle),
        StatusKind::Error => (theme.error, theme.error_bg, theme.border_subtle),
        StatusKind::Success => (theme.success, theme.success_bg, theme.border_subtle),
    };
    el().px(8.0)
        .py(3.0)
        .radius(k.radius.sm)
        .fill(bg)
        .border(1.0, border)
        .child(
            text(label.into())
                .font(TextStyle::new(11.0, 500.0))
                .color(fg),
        )
}

#[derive(Clone, Copy)]
pub enum StatusKind {
    Neutral,
    Accent,
    Warning,
    Error,
    Success,
}

pub fn section_label(theme: &Theme, label: impl Into<String>) -> El {
    text(label.into())
        .font(TextStyle::new(11.0, 600.0))
        .color(theme.faint)
}

pub fn input_area<S: 'static>(
    k: &Kit,
    edit: &rune::TextEdit,
    placeholder: &str,
    rows: usize,
    lens: impl for<'a> Fn(&'a mut S) -> &'a mut rune::TextEdit + 'static,
    on_change: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    TextArea::new(edit)
        .placeholder(placeholder)
        .label("输入")
        .width(None)
        .rows(rows)
        .on_edit(lens)
        .on_change(on_change)
        .build(k)
}

pub fn output_area(k: &Kit, edit: &rune::TextEdit, rows: usize) -> El {
    TextArea::new(edit)
        .placeholder("结果会显示在这里")
        .label("结果")
        .width(None)
        .rows(rows)
        .read_only(true)
        .build(k)
}

pub fn toolbar(children: impl IntoIterator<Item = El>) -> El {
    row().gap(8.0).center_y().children(children)
}

pub fn pane(theme: &Theme, k: &Kit, child: El) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(16.0)
        .gap(12.0)
        .radius(k.radius.lg)
        .fill(theme.panel)
        .border(1.0, theme.border_subtle)
        .child(child)
}

#[derive(Clone, Copy)]
pub enum PasteTarget {
    Json,
    Color,
    Base64,
    DataFormat,
}

pub fn clipboard_into(target: PasteTarget) -> impl Fn(&mut crate::app::App, &mut Tx) + 'static {
    move |_, tx| {
        // Explicit, one-shot paste. Never watch the clipboard in the background.
        tx.read_clipboard(move |s: &mut crate::app::App, content, _tx| {
            let pasted = content.text();
            if pasted.is_empty() {
                s.notice = "剪贴板为空".into();
                return;
            }
            match target {
                PasteTarget::Json => {
                    s.json.input.replace_text(pasted);
                    s.json.preview_status();
                }
                PasteTarget::Color => {
                    s.color.hex.replace_text(pasted);
                    s.color.sync_from_hex();
                }
                PasteTarget::Base64 => {
                    s.base64.input.replace_text(pasted);
                    s.base64.convert();
                }
                PasteTarget::DataFormat => {
                    s.data_format.input.replace_text(pasted);
                    s.data_format.convert();
                }
            }
            s.notice = "已粘贴".into();
        });
    }
}
