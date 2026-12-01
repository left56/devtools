use rune::{El, TextStyle, col, text};
use rune_kit::Kit;

use crate::app::App;
use crate::theme::Theme;
use crate::widgets::{self, StatusKind};

pub fn view(s: &App, theme: &Theme, k: &Kit) -> El {
    let tool = s.registry.get(s.selected);
    let name = tool.map(|t| t.name).unwrap_or(s.selected);
    let summary = tool.map(|t| t.summary).unwrap_or("");
    widgets::pane(
        theme,
        k,
        col()
            .w_full()
            .h_full()
            .gap(12.0)
            .child(text(name).font(TextStyle::new(18.0, 600.0)).color(theme.text))
            .child(widgets::status_pill(theme, k, "尚未迁移", StatusKind::Warning))
            .child(text(summary).font(TextStyle::new(13.0, 400.0)).color(theme.muted).w_full())
            .child(
                text("这是 Rune 界面的预览分支：工具逻辑仍在 devtools-tools 里，但这块工作台还没从 GPUI 迁过来。已迁移的有 Color Inspector、JSON、Base64 和数据格式。")
                    .font(TextStyle::new(13.0, 400.0))
                    .color(theme.text)
                    .w_full(),
            ),
    )
}
