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
                text("没有与当前工具 id 匹配的工作台。已注册的目录工具都有对应页面；若看到这里，说明这个 id 尚未接入。")
                    .font(TextStyle::new(13.0, 400.0))
                    .color(theme.text)
                    .w_full(),
            ),
    )
}
