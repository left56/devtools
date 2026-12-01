//! Shared chrome widgets for the Rune preview.

use rune::{Cursor, El, Span, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, TextArea, glyphs,
};

use crate::theme::Theme;

pub fn label(content: impl Into<String>, style: TextStyle, color: rune::Color) -> El {
    text(content).font(style).color(color)
}

pub fn primary_button<S: 'static>(
    k: &Kit,
    caption: impl Into<String>,
    on: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(caption)
        .variant(ButtonVariant::Contrast)
        .control_size(ControlSize::Regular)
        .on_press(on)
        .build(k)
}

pub fn ghost_button<S: 'static>(
    k: &Kit,
    caption: impl Into<String>,
    on: impl Fn(&mut S) + 'static,
) -> El {
    Button::new(caption)
        .variant(ButtonVariant::GhostMuted)
        .control_size(ControlSize::Regular)
        .on_press(on)
        .build(k)
}

pub fn ghost_button_tx<S: 'static>(
    k: &Kit,
    caption: impl Into<String>,
    on: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    Button::new(caption)
        .variant(ButtonVariant::GhostMuted)
        .control_size(ControlSize::Regular)
        .on_press_tx(on)
        .build(k)
}

pub fn copy_icon_button<S: 'static>(k: &Kit, on: impl Fn(&mut S, &mut Tx) + 'static) -> El {
    IconButton::new(&glyphs::COPY)
        .variant(IconButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .label("复制")
        .help("复制")
        .on_press_tx(on)
        .build(k)
}

pub fn chip<S: 'static>(
    theme: &Theme,
    k: &Kit,
    caption: impl Into<String>,
    active: bool,
    on: impl Fn(&mut S) + 'static,
) -> El {
    let caption = caption.into();
    let (bg, fg) = if active {
        (theme.selected, theme.text)
    } else {
        (rune::Color::TRANSPARENT, theme.muted)
    };
    el().key(format!("chip-{caption}"))
        .role("button")
        .label(caption.clone())
        .cursor(Cursor::Pointer)
        .px(10.0)
        .py(5.0)
        .radius(k.radius.sm)
        .fill(bg)
        .child(text(caption).font(TextStyle::new(12.0, 500.0)).color(fg))
        .on_press(on)
}

pub fn cluster(theme: &Theme, k: &Kit, children: impl IntoIterator<Item = El>) -> El {
    let kids: Vec<El> = children.into_iter().collect();
    let mut r = row()
        .center_y()
        .radius(k.radius.lg)
        .border(1.0, theme.border)
        .fill(theme.bg)
        .padding(2.0);
    for (i, child) in kids.into_iter().enumerate() {
        if i > 0 {
            r = r.child(el().w(1.0).h(14.0).fill(theme.border));
        }
        r = r.child(child);
    }
    r
}

pub fn status_pill(theme: &Theme, k: &Kit, caption: impl Into<String>, kind: StatusKind) -> El {
    let (fg, bg) = match kind {
        StatusKind::Neutral => (theme.muted, theme.well),
        StatusKind::Accent => (theme.accent, theme.selected),
        StatusKind::Warning => (theme.warning, theme.warning_bg),
        StatusKind::Error => (theme.error, theme.error_bg),
        StatusKind::Success => (theme.success, theme.success_bg),
    };
    el().px(8.0).py(3.0).radius(k.radius.sm).fill(bg).child(
        text(caption.into())
            .font(TextStyle::new(11.0, 500.0))
            .color(fg),
    )
}

#[derive(Clone, Copy)]
pub enum StatusKind {
    Neutral,
    #[allow(dead_code)]
    Accent,
    Warning,
    Error,
    Success,
}

pub fn section_label(theme: &Theme, caption: impl Into<String>) -> El {
    text(caption.into())
        .font(TextStyle::new(11.0, 500.0))
        .color(theme.faint)
}

pub fn shortcut_chip(theme: &Theme, k: &Kit, caption: impl Into<String>) -> El {
    el().px(6.0)
        .py(1.0)
        .radius(k.radius.sm)
        .border(1.0, theme.border)
        .child(
            text(caption.into())
                .font(TextStyle::new(10.5, 500.0))
                .color(theme.faint),
        )
}

pub fn editor_area<S: 'static>(
    k: &Kit,
    edit: &rune::TextEdit,
    placeholder: &str,
    rows: usize,
    lens: impl for<'a> Fn(&'a mut S) -> &'a mut rune::TextEdit + 'static,
    on_change: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    TextArea::new(edit)
        .placeholder(placeholder)
        .plain()
        .width(None)
        .rows(rows)
        .on_edit(lens)
        .on_change(on_change)
        .build(k)
        .w_full()
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
}

pub fn output_editor(k: &Kit, edit: &rune::TextEdit, rows: usize) -> El {
    TextArea::new(edit)
        .placeholder("结果会显示在这里")
        .plain()
        .width(None)
        .rows(rows)
        .read_only(true)
        .build(k)
        .w_full()
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
}

pub fn well(theme: &Theme, k: &Kit, child: El) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .radius(k.radius.md)
        .fill(theme.well)
        .border(1.0, theme.border_subtle)
        .child(child)
}

pub fn io_pane(theme: &Theme, k: &Kit, caption: &str, trailing: Option<El>, body: El) -> El {
    let mut head = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .h(22.0)
        .child(section_label(theme, caption).grow(1.0));
    if let Some(t) = trailing {
        head = head.child(t);
    }
    col()
        .grow(1.0)
        .min_w(340.0)
        .min_h(160.0)
        .gap(6.0)
        .child(head)
        .child(well(theme, k, body))
}

pub fn split_workbench(input: El, output: El) -> El {
    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(14.0)
        .flex_wrap()
        .child(input)
        .child(output)
}

pub fn tool_page(
    theme: &Theme,
    k: &Kit,
    title: &str,
    purpose: &str,
    status: El,
    toolbar: El,
    body: El,
) -> El {
    pane(
        theme,
        k,
        col()
            .w_full()
            .h_full()
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .items_end()
                    .child(
                        col()
                            .gap(3.0)
                            .grow(1.0)
                            .min_w(0.0)
                            .child(
                                text(title)
                                    .font(TextStyle::new(22.0, 650.0))
                                    .color(theme.text),
                            )
                            .child(
                                text(purpose)
                                    .font(TextStyle::new(13.0, 400.0))
                                    .color(theme.muted)
                                    .w_full(),
                            ),
                    )
                    .child(status),
            )
            .child(toolbar)
            .child(body.grow(1.0).min_h(0.0).min_w(0.0)),
    )
}

pub fn toolbar_bar(
    leading: impl IntoIterator<Item = El>,
    trailing: impl IntoIterator<Item = El>,
) -> El {
    row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .flex_wrap()
                .grow(1.0)
                .min_w(0.0)
                .children(leading),
        )
        .child(row().gap(6.0).center_y().children(trailing))
}

pub fn pane(theme: &Theme, k: &Kit, child: El) -> El {
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
        .padding(18.0)
        .gap(12.0)
        .radius(k.radius.lg)
        .fill(theme.panel)
        .border(1.0, theme.border_subtle)
        .child(child)
}

pub fn syntax_document(theme: &Theme, src: &str, spans: Vec<Span>) -> El {
    if src.is_empty() {
        return text("结果会显示在这里")
            .font(TextStyle::new(13.0, 400.0))
            .color(theme.faint)
            .padding(10.0);
    }
    text(src)
        .font(TextStyle::new(13.0, 400.0).mono())
        .color(theme.text)
        .w_full()
        .min_w(0.0)
        .padding(10.0)
        .wrap()
        .spans(spans)
}

/// Lightweight JSON highlighter. Byte offsets stay on UTF-8 char boundaries.
pub fn highlight_json(src: &str, theme: &Theme) -> Vec<Span> {
    let bytes = src.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == b'"' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += next_char(bytes, i);
            }
            let end = i;
            let mut j = end;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let color = if j < bytes.len() && bytes[j] == b':' {
                theme.syn_key
            } else {
                theme.syn_string
            };
            spans.push(Span::new(start, end).color(color));
            continue;
        }
        if c == b'-' || c.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < bytes.len() && is_number_byte(bytes[i]) {
                i += 1;
            }
            spans.push(Span::new(start, i).color(theme.syn_number));
            continue;
        }
        if let Some((end, color)) = match_ident(src, i, theme) {
            spans.push(Span::new(i, end).color(color));
            i = end;
            continue;
        }
        if matches!(c, b'{' | b'}' | b'[' | b']' | b':' | b',') {
            spans.push(Span::new(i, i + 1).color(theme.syn_punct));
            i += 1;
            continue;
        }
        i += next_char(bytes, i);
    }
    spans
}

fn is_number_byte(c: u8) -> bool {
    c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-')
}

fn match_ident(src: &str, start: usize, theme: &Theme) -> Option<(usize, rune::Color)> {
    for (word, color) in [
        ("true", theme.syn_bool),
        ("false", theme.syn_bool),
        ("null", theme.syn_bool),
    ] {
        if src[start..].starts_with(word) {
            let end = start + word.len();
            let ok_end = end == src.len()
                || src.as_bytes()[end].is_ascii_whitespace()
                || matches!(src.as_bytes()[end], b',' | b'}' | b']');
            if ok_end {
                return Some((end, color));
            }
        }
    }
    None
}

fn next_char(bytes: &[u8], i: usize) -> usize {
    let c = bytes[i];
    if c < 0x80 {
        1
    } else if c < 0xE0 {
        2
    } else if c < 0xF0 {
        3
    } else {
        4
    }
    .min(bytes.len() - i)
}

pub fn paste_hint() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘⇧V"
    } else {
        "Ctrl+Shift+V"
    }
}

pub fn palette_mod() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘K"
    } else {
        "Ctrl+K"
    }
}

pub fn search_icon(theme: &Theme, size: f32) -> El {
    icon(&glyphs::SEARCH, size).color(theme.muted)
}

pub fn star_icon(theme: &Theme, filled: bool, size: f32) -> El {
    if filled {
        icon(&glyphs::STAR_FILLED, size).color(theme.accent)
    } else {
        icon(&glyphs::STAR, size).color(theme.faint)
    }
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
