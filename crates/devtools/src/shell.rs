//! Window chrome: category rail, tool list, workbench, and command palette.

use devtools_core::Category;
use rune::{Color, Cursor, El, ScrollSpec, TextStyle, col, el, row, text};
use rune_kit::{Kit, TextInput};

use crate::app::{App, SidebarGroup};
use crate::theme::Theme;
use crate::tools;
use crate::widgets;

pub fn view(s: &App, cx: &mut rune::Cx<App>) -> El {
    let dark = s.is_dark(cx.system_dark());
    let (theme, k) = crate::theme::kit(dark);
    let mut layer = Vec::new();

    let body = row()
        .key("shell")
        .w_full()
        .h_full()
        .fill(theme.bg)
        .child(nav(s, &theme, &k, dark))
        .child(main_column(s, &theme, &k, dark).grow(1.0).min_w(0.0));

    palette_layer(s, &theme, &k, &mut layer);
    rune_kit::root(body, layer)
}

fn nav(s: &App, theme: &Theme, k: &Kit, dark: bool) -> El {
    let mut bar = row()
        .key("nav")
        .h_full()
        .fill(theme.sidebar)
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
        .child(rail(s, theme, k, dark));
    if !s.sidebar_collapsed {
        bar = bar.child(tool_list(s, theme, k));
    }
    bar
}

fn rail(s: &App, theme: &Theme, k: &Kit, dark: bool) -> El {
    let searching = !s.sidebar_query.text.trim().is_empty();
    let mut items = col()
        .key("rail-items")
        .w_full()
        .gap(2.0)
        .child(rail_item(
            theme,
            k,
            "favorites",
            "收藏",
            !searching && s.sidebar_group == SidebarGroup::Favorites,
            |s: &mut App| s.set_sidebar_group(SidebarGroup::Favorites),
        ))
        .child(rail_item(
            theme,
            k,
            "recents",
            "最近",
            !searching && s.sidebar_group == SidebarGroup::Recents,
            |s: &mut App| s.set_sidebar_group(SidebarGroup::Recents),
        ))
        .child(el().w_full().h(1.0).my(4.0).fill(theme.border).mx(8.0));
    for cat in Category::ALL {
        let selected = !searching && s.sidebar_group == SidebarGroup::Category(cat);
        items = items.child(rail_item(
            theme,
            k,
            cat.id(),
            cat.label(),
            selected,
            move |s: &mut App| s.set_sidebar_group(SidebarGroup::Category(cat)),
        ));
    }

    col()
        .key("rail")
        .w(56.0)
        .h_full()
        .py(8.0)
        .gap(4.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.border_subtle)
        .child(items.grow(1.0).min_h(0.0).scroll(ScrollSpec::default()))
        .child(theme_toggle(theme, k, dark))
        .child(collapse_rail_button(theme, k, s.sidebar_collapsed))
}

fn rail_item<F: Fn(&mut App) + 'static>(
    theme: &Theme,
    k: &Kit,
    key: &str,
    caption: &str,
    selected: bool,
    on: F,
) -> El {
    let bg = if selected {
        theme.selected
    } else {
        Color::TRANSPARENT
    };
    let fg = if selected { theme.text } else { theme.muted };
    el().key(format!("rail-{key}"))
        .role("button")
        .label(caption)
        .cursor(Cursor::Pointer)
        .w_full()
        .px(4.0)
        .py(8.0)
        .radius(k.radius.sm)
        .fill(bg)
        .on_press(on)
        .child(text(caption).font(TextStyle::new(11.0, 500.0)).color(fg))
}

fn collapse_rail_button(theme: &Theme, k: &Kit, collapsed: bool) -> El {
    let caption = if collapsed { "›" } else { "‹" };
    el().key("sidebar-toggle")
        .role("button")
        .label(if collapsed {
            "展开工具列表"
        } else {
            "收起工具列表"
        })
        .cursor(Cursor::Pointer)
        .w_full()
        .px(4.0)
        .py(6.0)
        .radius(k.radius.sm)
        .child(
            text(caption)
                .font(TextStyle::new(14.0, 500.0))
                .color(theme.muted),
        )
        .on_press(|s: &mut App| s.sidebar_collapsed = !s.sidebar_collapsed)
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
        .w_full()
        .px(4.0)
        .py(6.0)
        .radius(k.radius.sm)
        .child(
            text(caption)
                .font(TextStyle::new(10.5, 500.0))
                .color(theme.muted),
        )
        .on_press(move |s: &mut App| s.set_dark(!dark))
}

fn tool_list(s: &App, theme: &Theme, k: &Kit) -> El {
    let search = TextInput::new(&s.sidebar_query)
        .placeholder("搜索…")
        .width(None)
        .on_edit(|s: &mut App| &mut s.sidebar_query)
        .build(k);

    let (heading, tools) = s.group_tools();
    let mut list = col().key("tool-rows").w_full().gap(1.0);
    if tools.is_empty() {
        list = list.child(
            widgets::label(
                if s.sidebar_query.text.trim().is_empty() {
                    "此分组暂无工具"
                } else {
                    "没有匹配的工具"
                },
                TextStyle::new(12.0, 400.0),
                theme.faint,
            )
            .padding(8.0),
        );
    }
    for tool in &tools {
        list = list.child(tool_row(s, theme, tool));
    }

    col()
        .key("tool-list")
        .w(208.0)
        .h_full()
        .px(8.0)
        .py(10.0)
        .gap(8.0)
        .child(search)
        .child(widgets::label(heading, TextStyle::new(11.0, 500.0), theme.faint).w_full())
        .child(
            col()
                .key("tool-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list),
        )
        .child(
            widgets::label(
                "Rune 预览 · 部分工具",
                TextStyle::new(10.5, 400.0),
                theme.faint,
            )
            .w_full(),
        )
}

fn tool_row(s: &App, theme: &Theme, tool: &devtools_core::ToolMeta) -> El {
    let id = tool.id;
    let selected = s.selected == id;
    let ported = tools::is_ported(id);
    let favorite = s.prefs.is_favorite(id);
    let name_color = if !ported {
        theme.muted
    } else if selected {
        theme.text
    } else {
        theme.text
    };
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
        .key(format!("tool-{id}"))
        .role("button")
        .label(tool.name)
        .cursor(Cursor::Pointer)
        .w_full()
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(7.0)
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

fn main_column(s: &App, theme: &Theme, k: &Kit, _dark: bool) -> El {
    let favorite = s.prefs.is_favorite(s.selected);
    let header = row()
        .key("toolbar")
        .w_full()
        .h(44.0)
        .px(16.0)
        .center_y()
        .gap(10.0)
        .child(if s.notice.is_empty() {
            el().grow(1.0)
        } else {
            widgets::label(s.notice.clone(), TextStyle::new(12.0, 400.0), theme.muted).grow(1.0)
        })
        .child(
            el().key("fav-header")
                .role("button")
                .label(if favorite {
                    "取消收藏"
                } else {
                    "加入收藏"
                })
                .cursor(Cursor::Pointer)
                .padding(6.0)
                .radius(k.radius.sm)
                .child(widgets::star_icon(theme, favorite, 14.0))
                .on_press(|s: &mut App| s.toggle_favorite(s.selected)),
        )
        .child(palette_trigger(theme, k));

    col().w_full().h_full().min_w(0.0).child(header).child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .min_w(0.0)
            .padding(12.0)
            .child(tools::workbench(s, theme, k).w_full().h_full()),
    )
}

fn palette_trigger(theme: &Theme, k: &Kit) -> El {
    row()
        .key("palette-trigger")
        .role("button")
        .label("打开命令面板")
        .cursor(Cursor::Pointer)
        .h(30.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(theme.well)
        .border(1.0, theme.border_subtle)
        .on_press(|s: &mut App| s.toggle_palette())
        .child(widgets::search_icon(theme, 13.0))
        .child(widgets::label("搜索工具…", TextStyle::new(12.5, 400.0), theme.muted).pr(24.0))
        .child(widgets::shortcut_chip(theme, k, widgets::palette_mod()))
}

fn palette_layer(s: &App, theme: &Theme, k: &Kit, layer: &mut Vec<El>) {
    if !s.palette_open {
        return;
    }
    let tools = s.palette_tools();
    let recent_count = s.palette_recent_count().min(tools.len());
    let search = TextInput::new(&s.palette_query)
        .placeholder("搜索全部工具…")
        .width(None)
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
                .py(7.0)
                .gap(8.0)
                .center_y()
                .radius(7.0)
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
        .max_w(520.0)
        .radius(10.0)
        .fill(theme.sidebar)
        .border(1.0, theme.border)
        .padding(10.0)
        .gap(8.0)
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
