use rune::{El, TextStyle, col, text};
use rune_kit::Kit;

use crate::app::App;
use crate::theme::Theme;
use crate::widgets;

pub fn view(s: &App, theme: &Theme, k: &Kit) -> El {
    let summary = s.registry.get(s.selected).map(|t| t.summary).unwrap_or("");
    widgets::pane(
        theme,
        k,
        col()
            .w_full()
            .gap(8.0)
            .child(
                text(summary)
                    .font(TextStyle::new(13.0, 400.0))
                    .color(theme.muted)
                    .w_full(),
            )
            .child(
                text("此工作台尚未从 GPUI 迁到 Rune。已迁移的有 Color Inspector、JSON、Base64 和数据格式。")
                    .font(TextStyle::new(13.0, 400.0))
                    .color(theme.text)
                    .w_full(),
            ),
    )
}
