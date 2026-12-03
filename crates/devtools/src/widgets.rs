//! Shared chrome widgets for the Rune UI.

use std::rc::Rc;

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
        .px(8.0)
        .py(3.0)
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

#[derive(Clone, Copy)]
pub enum StatusKind {
    Neutral,
    #[allow(dead_code)]
    Accent,
    Warning,
    Error,
    Success,
}

pub fn status_color(theme: &Theme, kind: StatusKind) -> rune::Color {
    match kind {
        StatusKind::Neutral | StatusKind::Accent | StatusKind::Success => theme.muted,
        StatusKind::Warning => theme.warning,
        StatusKind::Error => theme.error,
    }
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
    // Rune's multiline field submits on plain Enter; Shift/Option+Enter insert a
    // break. Document editors must insert the newline in `on_submit`.
    let lens = Rc::new(lens);
    let on_change = Rc::new(on_change);
    let lens_edit = Rc::clone(&lens);
    let lens_submit = Rc::clone(&lens);
    let change = Rc::clone(&on_change);
    let change_submit = Rc::clone(&on_change);
    TextArea::new(edit)
        .placeholder(placeholder)
        .plain()
        .width(None)
        .rows(rows)
        .reveal_caret_on_focus(true)
        .on_edit(move |s| lens_edit(s))
        .on_change(move |s, tx| change(s, tx))
        .on_submit(move |s, tx| {
            lens_submit(s).insert("\n");
            change_submit(s, tx);
        })
        .build(k)
        .w_full()
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
}

/// Full-width single-line field with the kit's own chrome only (no extra well).
/// Wrapping a boxed `TextInput` in [`well`] painted a second frame — in light
/// mode a white rectangle sitting under the real input.
pub fn text_field<S: 'static>(
    k: &Kit,
    edit: &rune::TextEdit,
    placeholder: &str,
    lens: impl for<'a> Fn(&'a mut S) -> &'a mut rune::TextEdit + 'static,
    on_change: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let on_change = Rc::new(on_change);
    let change = Rc::clone(&on_change);
    let submit = Rc::clone(&on_change);
    rune_kit::TextInput::new(edit)
        .placeholder(placeholder)
        .width(None)
        .on_edit(lens)
        .on_change(move |s, tx| change(s, tx))
        .on_submit(move |s, tx| submit(s, tx))
        .build(k)
        .w_full()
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
        .min_w(280.0)
        .min_h(120.0)
        .gap(4.0)
        .child(head)
        .child(well(theme, k, body))
}

pub fn split_workbench(input: El, output: El) -> El {
    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .flex_wrap()
        .child(input)
        .child(output)
}

pub fn tool_page(theme: &Theme, k: &Kit, toolbar: El, body: El) -> El {
    pane(
        theme,
        k,
        col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .min_w(0.0)
            .gap(8.0)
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

pub const LEARNING_WARNING: &str = "仅供学习，勿用于生产密钥或资产";
pub const JWT_WARNING: &str = "只解码，不验证签名。不要据此信任 token。";

pub fn warning_banner(theme: &Theme, message: &str) -> El {
    text(message.to_string())
        .font(TextStyle::new(12.0, 500.0))
        .color(theme.warning)
        .wrap()
        .w_full()
        .px(10.0)
        .py(7.0)
        .radius(6.0)
        .fill(theme.warning_bg)
        .border(1.0, theme.border)
}

pub fn related_links(theme: &Theme, _k: &Kit, links: &[(&'static str, &'static str)]) -> El {
    let mut row_el = row()
        .key("related-links")
        .w_full()
        .gap(6.0)
        .center_y()
        .flex_wrap()
        .child(
            text("相关")
                .font(TextStyle::new(11.0, 500.0))
                .color(theme.muted),
        );
    for (id, label) in links {
        let id = *id;
        let label = *label;
        row_el = row_el.child(
            el().key(format!("rel-{id}"))
                .role("link")
                .label(label)
                .cursor(Cursor::Pointer)
                .px(8.0)
                .py(3.0)
                .radius(6.0)
                .child(
                    text(label)
                        .font(TextStyle::new(11.0, 500.0))
                        .color(theme.accent),
                )
                .on_press(move |s: &mut crate::app::App| s.select_tool(id)),
        );
    }
    row_el
}

pub fn qr_module_preview(theme: &Theme, width: usize, dark: &[bool], max_px: f32) -> Option<El> {
    if width == 0 || dark.len() != width * width || width > 80 {
        return None;
    }
    let cell = (max_px / width as f32).floor().max(2.0);
    let mut grid = col().key("qr-modules").gap(0.0);
    for y in 0..width {
        let mut line = row().gap(0.0);
        for x in 0..width {
            let on = dark[y * width + x];
            line = line.child(el().size(cell, cell).fill(if on {
                rune::Color::BLACK
            } else {
                rune::Color::WHITE
            }));
        }
        grid = grid.child(line);
    }
    Some(
        el().key("qr-preview")
            .padding(cell * 2.0)
            .fill(rune::Color::WHITE)
            .border(1.0, theme.border)
            .radius(6.0)
            .child(grid),
    )
}

pub fn pane(theme: &Theme, _k: &Kit, child: El) -> El {
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
        .px(10.0)
        .py(8.0)
        .gap(8.0)
        .fill(theme.bg)
        .child(child)
}

pub fn syntax_document(theme: &Theme, src: &str, spans: Vec<Span>) -> El {
    if src.is_empty() {
        return text("结果会显示在这里")
            .font(TextStyle::new(13.0, 400.0))
            .color(theme.faint)
            .padding(8.0);
    }
    text(src)
        .font(TextStyle::new(13.0, 400.0).mono())
        .color(theme.text)
        .w_full()
        .min_w(0.0)
        .padding(8.0)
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
    Batch,
    InspectorPrimary,
    InspectorSecondary,
    Network,
    LogSearch,
    GeoQuery,
    Palettes,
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
                PasteTarget::Batch => {
                    s.batch.input.replace_text(pasted);
                    crate::tools::after_paste(s);
                }
                PasteTarget::InspectorPrimary => {
                    s.inspector.primary.replace_text(pasted);
                    s.inspector.refresh();
                }
                PasteTarget::InspectorSecondary => {
                    s.inspector.secondary.replace_text(pasted);
                    s.inspector.refresh();
                }
                PasteTarget::Network => {
                    s.network.primary.replace_text(pasted);
                }
                PasteTarget::LogSearch => {
                    s.log.search.replace_text(pasted);
                }
                PasteTarget::GeoQuery => {
                    s.geo.query.replace_text(pasted);
                }
                PasteTarget::Palettes => {
                    s.batch.input.replace_text(pasted);
                    s.palettes.sync_from_input(&s.batch.input.text.clone());
                    s.batch.refresh();
                }
            }
            s.notice = "已粘贴".into();
        });
    }
}
