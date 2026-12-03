//! Window chrome: a single tool-list sidebar, workbench, and command palette.

use devtools_core::Category;
use rune::{Color, Cursor, El, ScrollSpec, TextStyle, col, el, row, text};
use rune_kit::{Kit, TextInput};

use crate::app::App;
use crate::theme::Theme;
use crate::tools;
use crate::widgets;

pub fn view(s: &App, cx: &mut rune::Cx<App>) -> El {
    let dark = s.is_dark(cx.system_dark());
    let (theme, k) = crate::theme::kit(dark);
    let mut layer = Vec::new();

    let inset = cx.titlebar_inset();
    let body = row()
        .key("shell")
        .w_full()
        .h_full()
        .fill(theme.bg)
        .accepts_files(|_| true)
        .on_drop_files(|s: &mut App, files, _tx| {
            tools::apply_dropped_paths(s, files);
        })
        .child(sidebar(s, &theme, &k, dark, inset))
        .child(main_column(s, &theme, &k).grow(1.0).min_w(0.0));

    palette_layer(s, &theme, &k, &mut layer);
    rune_kit::root(body, layer)
}

/// Leading padding so the sidebar title sits past the macOS traffic lights.
/// `inset` is `Cx::titlebar_inset()` (0 on Linux/Windows and in full screen).
fn title_leading(inset: f32) -> f32 {
    if inset > 0.0 { inset + 8.0 } else { 10.0 }
}

fn sidebar(s: &App, theme: &Theme, k: &Kit, dark: bool, inset: f32) -> El {
    let leading = title_leading(inset);
    if s.sidebar_collapsed {
        let width = 36.0_f32.max(leading + 26.0);
        return col()
            .key("sidebar-collapsed")
            .w(width)
            .h_full()
            .fill(theme.sidebar)
            .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
            .child(
                row()
                    .w_full()
                    .h(36.0)
                    .pl(leading)
                    .pr(8.0)
                    .center_y()
                    .window_drag()
                    .child(collapse_button(theme, true)),
            );
    }

    col()
        .key("sidebar")
        .w(228.0)
        .h_full()
        .fill(theme.sidebar)
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
        .child(
            row()
                .w_full()
                .h(36.0)
                .pl(leading)
                .pr(10.0)
                .center_y()
                .window_drag()
                .child(
                    widgets::label("Devtools", TextStyle::new(13.0, 600.0), theme.text).grow(1.0),
                )
                .child(collapse_button(theme, false)),
        )
        .child(
            col()
                .key("tool-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(6.0)
                .scroll(ScrollSpec::default())
                .child(tool_list(s, theme)),
        )
        .child(sidebar_footer(theme, k, dark))
}

fn collapse_button(theme: &Theme, collapsed: bool) -> El {
    let caption = if collapsed { "›" } else { "‹" };
    el().key("sidebar-toggle")
        .role("button")
        .label(if collapsed {
            "展开侧栏"
        } else {
            "收起侧栏"
        })
        .cursor(Cursor::Pointer)
        .px(6.0)
        .py(4.0)
        .child(
            text(caption)
                .font(TextStyle::new(14.0, 500.0))
                .color(theme.muted),
        )
        .on_press(|s: &mut App| s.sidebar_collapsed = !s.sidebar_collapsed)
}

fn sidebar_footer(theme: &Theme, k: &Kit, dark: bool) -> El {
    row()
        .w_full()
        .h(32.0)
        .px(10.0)
        .center_y()
        .gap(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.border_subtle)
        .child(theme_toggle(theme, k, dark))
        .child(el().grow(1.0))
        .child(widgets::label(
            "Ctrl+K",
            TextStyle::new(10.5, 400.0),
            theme.faint,
        ))
}

fn theme_toggle(theme: &Theme, k: &Kit, dark: bool) -> El {
    let caption = if dark { "浅色" } else { "深色" };
    el().key("theme-toggle")
        .role("button")
        .label(if dark {
            "切换到浅色"
        } else {
            "切换到深色"
        })
        .cursor(Cursor::Pointer)
        .px(4.0)
        .py(2.0)
        .radius(k.radius.sm)
        .child(
            text(caption)
                .font(TextStyle::new(11.0, 500.0))
                .color(theme.muted),
        )
        .on_press(move |s: &mut App| s.set_dark(!dark))
}

fn tool_list(s: &App, theme: &Theme) -> El {
    let mut list = col().key("tool-rows").w_full().gap(1.0);

    let favorites: Vec<_> = s
        .prefs
        .favorites
        .iter()
        .filter_map(|id| s.registry.get(id).copied())
        .collect();
    if !favorites.is_empty() {
        list = list.child(section_heading(theme, "收藏"));
        for tool in &favorites {
            list = list.child(tool_row(s, theme, tool, "fav"));
        }
    }

    let recents: Vec<_> = s
        .prefs
        .recent_ids()
        .into_iter()
        .filter_map(|id| s.registry.get(id).copied())
        .collect();
    if !recents.is_empty() {
        list = list.child(section_heading(theme, "最近使用"));
        for tool in &recents {
            list = list.child(tool_row(s, theme, tool, "recent"));
        }
    }

    for cat in Category::ALL {
        let tools = s.sidebar_tools(Some(cat));
        if tools.is_empty() {
            continue;
        }
        list = list.child(section_heading(theme, cat.label()));
        for tool in &tools {
            list = list.child(tool_row(s, theme, tool, "tool"));
        }
    }
    list
}

fn section_heading(theme: &Theme, caption: &str) -> El {
    widgets::label(caption, TextStyle::new(11.0, 500.0), theme.faint)
        .w_full()
        .px(8.0)
        .pt(10.0)
        .pb(3.0)
}

fn tool_row(s: &App, theme: &Theme, tool: &devtools_core::ToolMeta, key_prefix: &str) -> El {
    let id = tool.id;
    let selected = s.selected == id;
    let ported = tools::is_ported(id);
    let favorite = s.prefs.is_favorite(id);
    let name_color = if !ported { theme.muted } else { theme.text };
    let trailing = el()
        .key(format!("fav-{id}"))
        .role("button")
        .label(if favorite {
            "取消收藏"
        } else {
            "加入收藏"
        })
        .cursor(Cursor::Pointer)
        .padding(4.0)
        .child(widgets::star_icon(theme, favorite, 12.0))
        .on_press(move |s: &mut App| s.toggle_favorite(id));

    row()
        .key(format!("{key_prefix}-{id}"))
        .role("button")
        .label(tool.name)
        .cursor(Cursor::Pointer)
        .w_full()
        .h(26.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .fill(if selected {
            theme.selected
        } else {
            Color::TRANSPARENT
        })
        .on_press(move |s: &mut App| s.select_tool(id))
        .child(
            widgets::label(tool.name, TextStyle::new(13.0, 500.0), name_color)
                .grow(1.0)
                .min_w(0.0),
        )
        .child(trailing)
}

fn main_column(s: &App, theme: &Theme, k: &Kit) -> El {
    let favorite = s.prefs.is_favorite(s.selected);
    let name = s.selected_meta().map(|t| t.name).unwrap_or(s.selected);
    let (status, status_kind) = tools::chrome_status(s);
    let status_color = widgets::status_color(theme, status_kind);

    let mut title = row()
        .gap(10.0)
        .center_y()
        .grow(1.0)
        .min_w(0.0)
        .child(widgets::label(
            name,
            TextStyle::new(14.0, 600.0),
            theme.text,
        ));
    if !status.is_empty() {
        title = title.child(widgets::label(
            status,
            TextStyle::new(12.0, 400.0),
            status_color,
        ));
    }
    if !s.notice.is_empty() {
        title = title.child(widgets::label(
            s.notice.clone(),
            TextStyle::new(12.0, 400.0),
            theme.muted,
        ));
    }

    let header = row()
        .key("toolbar")
        .w_full()
        .h(36.0)
        .px(12.0)
        .center_y()
        .gap(8.0)
        .window_drag()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(title)
        .child(
            el().key("fav-header")
                .role("button")
                .label(if favorite {
                    "取消收藏"
                } else {
                    "加入收藏"
                })
                .cursor(Cursor::Pointer)
                .padding(4.0)
                .child(widgets::star_icon(theme, favorite, 13.0))
                .on_press(|s: &mut App| s.toggle_favorite(s.selected)),
        );

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
        .child(header)
        .child(
            tools::workbench(s, theme, k)
                .w_full()
                .h_full()
                .grow(1.0)
                .min_h(0.0)
                .min_w(0.0),
        )
}

fn palette_layer(s: &App, theme: &Theme, k: &Kit, layer: &mut Vec<El>) {
    if !s.palette_open {
        return;
    }
    let tools = s.palette_tools();
    let recent_count = s.palette_recent_count().min(tools.len());
    // `.plain()` so only the surrounding row draws a frame (no double border).
    let search = TextInput::new(&s.palette_query)
        .placeholder("搜索全部工具…")
        .width(None)
        .plain()
        .on_edit(|s: &mut App| &mut s.palette_query)
        .on_change(|s: &mut App, _| s.palette_index = 0)
        .on_submit(|s: &mut App, _| s.palette_confirm())
        .build(k);

    let mut list = col().key("palette-list").w_full().gap(1.0);
    if tools.is_empty() {
        list = list.child(
            widgets::label("没有匹配的工具", TextStyle::new(13.0, 400.0), theme.muted)
                .padding(12.0),
        );
    }
    for (i, tool) in tools.iter().take(28).enumerate() {
        if recent_count > 0 && i == 0 {
            list = list.child(palette_heading(theme, "最近"));
        }
        if recent_count > 0 && i == recent_count {
            list = list.child(palette_heading(theme, "全部"));
        }
        if recent_count == 0 && i == 0 && s.palette_query.text.trim().is_empty() {
            list = list.child(palette_heading(theme, "全部"));
        }
        let id = tool.id;
        let selected = i == s.palette_index;
        let ported = tools::is_ported(id);
        list = list.child(
            row()
                .key(format!("pal-{id}"))
                .role("button")
                .label(tool.name)
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(if selected {
                    theme.selected
                } else {
                    Color::TRANSPARENT
                })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut App| s.select_tool(id))
                .child(widgets::label(tool.name, TextStyle::new(13.0, 500.0), theme.text).grow(1.0))
                .child(if ported {
                    el()
                } else {
                    widgets::label("尚未迁移", TextStyle::new(11.0, 400.0), theme.faint)
                }),
        );
    }

    let footer = row()
        .w_full()
        .center_y()
        .gap(12.0)
        .pt(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.border_subtle)
        .child(footer_hint(theme, k, "↑↓", "选择"))
        .child(footer_hint(theme, k, "Enter", "打开"))
        .child(footer_hint(theme, k, "Esc", "关闭"));

    let panel = col()
        .key("command-palette-dialog")
        .role("dialog")
        .label("命令面板")
        .w_full()
        .max_w(480.0)
        .radius(8.0)
        .fill(theme.sidebar)
        .border(1.0, theme.border)
        .padding(8.0)
        .gap(6.0)
        .modal(true, |s: &mut App| s.palette_open = false)
        .modal_click_outside(true)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .px(8.0)
                .py(4.0)
                .radius(k.radius.md)
                .fill(theme.well)
                .border(1.0, theme.border_subtle)
                .child(widgets::search_icon(theme, 14.0))
                .child(search.grow(1.0)),
        )
        .child(
            col()
                .key("palette-scroll")
                .w_full()
                .max_h(360.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list),
        )
        .child(footer);

    layer.push(
        el().key("command-palette-scrim")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .fill(Color::BLACK.alpha(if theme.is_dark { 0.45 } else { 0.28 })),
    );
    layer.push(
        col()
            .key("command-palette-layer")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .padding(16.0)
            .center()
            .child(panel),
    );
}

fn palette_heading(theme: &Theme, caption: &str) -> El {
    widgets::label(caption, TextStyle::new(11.0, 500.0), theme.faint)
        .w_full()
        .px(10.0)
        .pt(8.0)
        .pb(4.0)
}

fn footer_hint(theme: &Theme, k: &Kit, keys: &str, action: &str) -> El {
    row()
        .gap(6.0)
        .center_y()
        .child(widgets::shortcut_chip(theme, k, keys))
        .child(widgets::label(
            action,
            TextStyle::new(11.0, 400.0),
            theme.faint,
        ))
}
