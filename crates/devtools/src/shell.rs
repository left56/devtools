//! Window chrome: sidebar, tool body, and command palette.

use devtools_core::Category;
use rune::{Color, Cursor, El, ScrollSpec, TextStyle, Tx, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, Dialog, Kit, Sidebar, SidebarRow, SidebarSection, TextInput,
};

use crate::app::App;
use crate::theme::Theme;
use crate::tools;
use crate::widgets;

fn label(content: impl Into<String>, style: TextStyle, color: Color) -> El {
    text(content).font(style).color(color)
}

pub fn view(s: &App, cx: &mut rune::Cx<App>) -> El {
    let dark = s.is_dark(cx.system_dark());
    let (theme, k) = crate::theme::kit(dark);
    let mut layer = Vec::new();

    let body = row()
        .key("shell")
        .w_full()
        .h_full()
        .fill(theme.bg)
        .child(sidebar(s, &theme, &k))
        .child(main_column(s, &theme, &k).grow(1.0).min_w(0.0));

    palette_layer(s, &theme, &k, &mut layer);
    rune_kit::root(body, layer)
}

fn sidebar(s: &App, theme: &Theme, k: &Kit) -> El {
    if s.sidebar_collapsed {
        return col()
            .key("sidebar-collapsed")
            .w(48.0)
            .h_full()
            .fill(theme.sidebar)
            .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
            .padding(8.0)
            .gap(8.0)
            .child(
                Button::new("›")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut App| s.sidebar_collapsed = false)
                    .build(k),
            );
    }

    let search = TextInput::new(&s.sidebar_query)
        .placeholder("搜索工具…")
        .width(None)
        .on_edit(|s: &mut App| &mut s.sidebar_query)
        .on_change(|s: &mut App, _| s.palette_index = 0)
        .build(k);

    let mut bar = Sidebar::new().label("Devtools").header(
        col()
            .w_full()
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(label("Devtools", TextStyle::new(16.0, 650.0), theme.text).grow(1.0))
                    .child(
                        Button::new("«")
                            .variant(ButtonVariant::Ghost)
                            .on_press(|s: &mut App| s.sidebar_collapsed = true)
                            .build(k),
                    ),
            )
            .child(search)
            .child(
                label(
                    "Rune 预览 · 部分工具",
                    TextStyle::new(11.0, 500.0),
                    theme.faint,
                )
                .w_full(),
            ),
    );

    let query = s.sidebar_query.text.trim();
    if query.is_empty() {
        let favorites: Vec<_> = s
            .prefs
            .favorites
            .iter()
            .filter_map(|id| s.registry.get(id).copied())
            .collect();
        if !favorites.is_empty() {
            bar = bar.section(tool_section(
                s,
                theme,
                k,
                "收藏",
                "favorites",
                &favorites,
                false,
            ));
        }
        let recents: Vec<_> = s
            .prefs
            .recent_ids()
            .into_iter()
            .filter_map(|id| s.registry.get(id).copied())
            .collect();
        if !recents.is_empty() {
            bar = bar.section(tool_section(
                s, theme, k, "最近", "recents", &recents, false,
            ));
        }
        for cat in Category::ALL {
            let tools = s.sidebar_tools(Some(cat));
            if tools.is_empty() {
                continue;
            }
            let collapsed = s.collapsed_categories.contains(cat.id());
            bar = bar.section(tool_section(
                s,
                theme,
                k,
                cat.label(),
                cat.id(),
                &tools,
                collapsed,
            ));
        }
    } else {
        let found = s.sidebar_tools(None);
        bar = bar.section(tool_section(
            s,
            theme,
            k,
            "搜索结果",
            "search",
            &found,
            false,
        ));
    }

    col()
        .key("sidebar")
        .w(260.0)
        .h_full()
        .fill(theme.sidebar)
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
        .child(bar.build(k).w_full().h_full())
}

fn tool_section(
    s: &App,
    theme: &Theme,
    k: &Kit,
    title: &str,
    key: &'static str,
    tools: &[devtools_core::ToolMeta],
    collapsed: bool,
) -> SidebarSection {
    let cat_key = key;
    let mut section = SidebarSection::new(title)
        .key(key)
        .count(tools.len())
        .collapsed(collapsed)
        .on_toggle(move |s: &mut App, _| s.toggle_category(cat_key));
    if collapsed {
        return section;
    }
    for tool in tools {
        let id = tool.id;
        let ported = tools::is_ported(id);
        let favorite = s.prefs.is_favorite(id);
        let star = if favorite { "★" } else { "☆" };
        let trailing = el()
            .key(format!("fav-{id}"))
            .role("button")
            .label(if favorite {
                "取消收藏"
            } else {
                "加入收藏"
            })
            .cursor(Cursor::Pointer)
            .child(label(
                star,
                TextStyle::new(12.0, 500.0),
                if favorite { theme.accent } else { theme.faint },
            ))
            .on_press(move |s: &mut App| s.toggle_favorite(id));
        let mut row = SidebarRow::new(tool.name)
            .subtitle(if ported { tool.summary } else { "尚未迁移" })
            .selected(s.selected == id)
            .trailing(trailing)
            .on_select(move |s: &mut App, _| s.select_tool(id));
        if !ported {
            row = row.badge("预览");
        }
        section = section.row(row.build(k));
    }
    section
}

fn main_column(s: &App, theme: &Theme, k: &Kit) -> El {
    let meta = s.selected_meta();
    let name = meta.map(|t| t.name).unwrap_or(s.selected);
    let category = meta.map(|t| t.category.label()).unwrap_or("");
    let favorite = s.prefs.is_favorite(s.selected);

    let header = row()
        .key("toolbar")
        .w_full()
        .h(52.0)
        .px(16.0)
        .center_y()
        .gap(10.0)
        .fill(theme.bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(label(name, TextStyle::new(16.0, 650.0), theme.text))
        .child(label(category, TextStyle::new(11.0, 500.0), theme.faint))
        .child(el().grow(1.0))
        .child(if s.notice.is_empty() {
            el()
        } else {
            widgets::status_pill(theme, k, s.notice.clone(), widgets::StatusKind::Accent)
        })
        .child(
            Button::new(if favorite {
                "★ 已收藏"
            } else {
                "☆ 收藏"
            })
            .variant(ButtonVariant::Ghost)
            .on_press(|s: &mut App| s.toggle_favorite(s.selected))
            .build(k),
        )
        .child(
            Button::new(if cfg!(target_os = "macos") {
                "命令面板 ⌘K"
            } else {
                "命令面板 Ctrl+K"
            })
            .variant(ButtonVariant::Outline)
            .on_press(|s: &mut App| s.toggle_palette())
            .build(k),
        );

    col().w_full().h_full().min_w(0.0).child(header).child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(16.0)
            .child(tools::workbench(s, theme, k).w_full().h_full()),
    )
}

fn palette_layer(s: &App, theme: &Theme, k: &Kit, layer: &mut Vec<El>) {
    let tools = s.palette_tools();
    let search = TextInput::new(&s.palette_query)
        .placeholder("搜索全部工具…")
        .width(None)
        .on_edit(|s: &mut App| &mut s.palette_query)
        .on_change(|s: &mut App, _| s.palette_index = 0)
        .on_submit(|s: &mut App, _| s.palette_confirm())
        .build(k);

    let mut list = col().key("palette-list").w_full().gap(2.0);
    if tools.is_empty() {
        list = list
            .child(label("没有匹配的工具", TextStyle::new(13.0, 400.0), theme.muted).padding(12.0));
    }
    for (i, tool) in tools.iter().take(24).enumerate() {
        let id = tool.id;
        let selected = i == s.palette_index;
        list = list.child(
            row()
                .key(format!("pal-{id}"))
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .radius(k.radius.md)
                .fill(if selected {
                    theme.selected
                } else {
                    Color::TRANSPARENT
                })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut App| s.select_tool(id))
                .child(label(tool.name, TextStyle::new(13.0, 600.0), theme.text))
                .child(label(
                    tool.category.label(),
                    TextStyle::new(11.0, 400.0),
                    theme.faint,
                ))
                .child(el().grow(1.0))
                .child(label(
                    if tools::is_ported(id) {
                        "已迁移"
                    } else {
                        "占位"
                    },
                    TextStyle::new(11.0, 500.0),
                    if tools::is_ported(id) {
                        theme.success
                    } else {
                        theme.faint
                    },
                )),
        );
    }

    let body = col()
        .w_full()
        .gap(10.0)
        .child(search)
        .child(label(
            "↑↓ 选择 · Enter 打开 · Esc 关闭",
            TextStyle::new(11.0, 400.0),
            theme.faint,
        ))
        .child(
            col()
                .key("palette-scroll")
                .w_full()
                .max_h(360.0)
                .scroll(ScrollSpec::default())
                .child(list),
        );

    Dialog::new("command-palette", "命令面板")
        .open(s.palette_open)
        .width(520.0)
        .click_outside(true)
        .close_button(true)
        .on_close(|s: &mut App| s.palette_open = false)
        .child(body)
        .build(k, layer);
}

// Silence unused import if rustc is picky about Tx in this module.
#[allow(dead_code)]
fn _tx(_: &Tx) {}
