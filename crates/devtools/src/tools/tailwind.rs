//! Tailwind default palette browser.

use devtools_core::ids;
use devtools_tools::tailwind_colors;
use rune::{Color, Cursor, El, ScrollSpec, TextStyle, Tx, col, el, row, text};
use rune_kit::Kit;

use crate::app::App;
use crate::theme::Theme;
use crate::widgets;

pub fn view(s: &App, theme: &Theme, k: &Kit) -> El {
    let query = s.batch.input.text.trim().to_ascii_lowercase();
    let hint = widgets::label(
        "浏览 Tailwind 默认色板。输入 blue-500 或 #3b82f6，或点选色系。点击色块复制色名，长按需求用右侧复制 HEX。",
        TextStyle::new(12.0, 400.0),
        theme.muted,
    )
    .w_full()
    .wrap();

    let search = widgets::text_field(
        k,
        &s.batch.input,
        "色名、色系或 HEX，例如 blue-500 / blue / #3b82f6",
        |s: &mut App| &mut s.batch.input,
        |s: &mut App, _| s.batch.refresh(),
    );

    let paste = widgets::ghost_button_tx(
        k,
        "粘贴",
        widgets::clipboard_into(widgets::PasteTarget::Batch),
    );
    let clear = widgets::ghost_button(k, "清空", |s: &mut App| s.batch.clear());

    let active_family = current_family(&query);
    let mut family_row = row().key("tw-families").gap(4.0).center_y();
    for fam in tailwind_colors::families() {
        let selected = active_family == Some(*fam);
        let name = *fam;
        family_row = family_row.child(widgets::chip(
            theme,
            k,
            name,
            selected,
            move |s: &mut App| {
                s.batch.input.replace_text(name);
                s.batch.refresh();
            },
        ));
    }
    let families = el()
        .key("tw-family-scroll")
        .w_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(family_row);

    let body_inner = palette_body(s, theme, k, &query, active_family);
    let body = col()
        .w_full()
        .h_full()
        .gap(8.0)
        .min_h(0.0)
        .child(hint)
        .child(widgets::related_links(
            theme,
            k,
            &[
                (ids::COLOR, "Color Inspector"),
                (ids::COLOR_PALETTES, "Color Palettes"),
            ],
        ))
        .child(search)
        .child(families)
        .child(
            el().key("tw-grid")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(body_inner),
        );

    widgets::tool_page(theme, k, widgets::toolbar_bar([], [paste, clear]), body)
}

fn current_family(query: &str) -> Option<&'static str> {
    if query.is_empty() {
        return Some("slate");
    }
    tailwind_colors::families()
        .iter()
        .copied()
        .find(|fam| query == *fam || query.starts_with(&format!("{fam}-")))
}

fn palette_body(s: &App, theme: &Theme, k: &Kit, query: &str, family: Option<&'static str>) -> El {
    if let Some(rgb) = tailwind_colors::parse_hex(query) {
        return nearest_card(s, theme, k, query, rgb);
    }
    if let Some(fam) = family {
        let shades = tailwind_colors::shades(fam);
        if !shades.is_empty() {
            return shade_grid(s, theme, k, fam, &shades);
        }
    }
    // Keyword search across names.
    match tailwind_colors::convert_all(query) {
        Ok(rows) => {
            let mut list = col().w_full().gap(6.0);
            for (name, hex) in rows {
                if name == "用法" {
                    continue;
                }
                list = list.child(color_row(s, theme, k, name, &hex));
            }
            list
        }
        Err(err) => widgets::label(err, TextStyle::new(12.0, 400.0), theme.error)
            .padding(8.0)
            .wrap(),
    }
}

fn nearest_card(s: &App, theme: &Theme, k: &Kit, query: &str, _rgb: [u8; 3]) -> El {
    match tailwind_colors::convert_all(query) {
        Ok(rows) => {
            let nearest = rows
                .iter()
                .find(|(label, _)| *label == "最近")
                .map(|(_, v)| v.clone())
                .unwrap_or_default();
            let (name, hex) = nearest
                .split_once(' ')
                .map(|(n, h)| (n.to_string(), h.to_string()))
                .unwrap_or_else(|| (nearest.clone(), String::new()));
            let mut col_ = col().w_full().gap(8.0).padding(4.0);
            col_ = col_.child(widgets::label(
                "最接近的 Tailwind 色",
                TextStyle::new(12.0, 500.0),
                theme.muted,
            ));
            if !hex.is_empty() {
                col_ = col_.child(color_row(s, theme, k, &name, &hex));
            }
            for (label, value) in rows {
                if label == "最近" || label == name {
                    continue;
                }
                col_ = col_.child(widgets::label(
                    format!("{label}  {value}"),
                    TextStyle::new(12.0, 400.0),
                    theme.muted,
                ));
            }
            col_
        }
        Err(err) => widgets::label(err, TextStyle::new(12.0, 400.0), theme.error).padding(8.0),
    }
}

fn shade_grid(
    s: &App,
    theme: &Theme,
    k: &Kit,
    family: &str,
    shades: &[(&'static str, &'static str)],
) -> El {
    let mut grid = col().w_full().gap(6.0).padding(2.0);
    grid = grid.child(widgets::label(
        format!("{family} · 点击色块复制色名"),
        TextStyle::new(12.0, 500.0),
        theme.muted,
    ));
    for (name, hex) in shades {
        grid = grid.child(color_row(s, theme, k, name, hex));
    }
    grid
}

fn color_row(s: &App, theme: &Theme, k: &Kit, name: &str, hex: &str) -> El {
    let _ = s;
    let fill = rune::color::hex(hex).unwrap_or(Color::BLACK);
    let name_owned = name.to_string();
    let hex_owned = hex.to_string();
    let hex_copy = hex_owned.clone();
    let name_copy = name_owned.clone();
    row()
        .key(format!("tw-{name}"))
        .w_full()
        .h(36.0)
        .gap(10.0)
        .center_y()
        .px(4.0)
        .radius(6.0)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(format!("复制 {name}"))
        .on_press_tx({
            let name_copy = name_copy.clone();
            move |s: &mut App, tx: &mut Tx| {
                tx.copy(name_copy.clone());
                s.notice = format!("已复制 {name_copy}");
            }
        })
        .child(
            el().size(28.0, 28.0)
                .radius(6.0)
                .fill(fill)
                .border(1.0, theme.border),
        )
        .child(
            text(name_owned)
                .font(TextStyle::new(13.0, 500.0).mono())
                .color(theme.text)
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            text(hex_owned)
                .font(TextStyle::new(12.0, 400.0).mono())
                .color(theme.muted),
        )
        .child(widgets::copy_icon_button(
            k,
            move |s: &mut App, tx: &mut Tx| {
                tx.copy(hex_copy.clone());
                s.notice = format!("已复制 {hex_copy}");
            },
        ))
}
