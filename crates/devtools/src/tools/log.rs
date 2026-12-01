//! Log viewer workbench: multi-file scan, filter, and virtualized-ish row list.

use std::path::PathBuf;

use devtools_tools::log_viewer::{
    self, LogLevel, LogQuery, LogRow, LogSource, ScanResult, format_row_time, row_copy_text,
};
use rune::{Color, El, ScrollSpec, Span, TextEdit, TextStyle, Tx, col, el, row, text};
use rune_kit::{Kit, TextInput};

use crate::app::App;
use crate::theme::Theme;
use crate::widgets;

const LEVELS: [LogLevel; 5] = [
    LogLevel::Error,
    LogLevel::Warn,
    LogLevel::Info,
    LogLevel::Debug,
    LogLevel::Trace,
];

pub struct LogState {
    pub sources: Vec<LogSource>,
    pub search: TextEdit,
    pub use_regex: bool,
    pub levels: Vec<LogLevel>,
    pub result: ScanResult,
    pub status: String,
    pub ok: bool,
}

impl LogState {
    pub fn new() -> Self {
        Self {
            sources: Vec::new(),
            search: TextEdit::new(""),
            use_regex: false,
            levels: Vec::new(),
            result: ScanResult::default(),
            status: "拖入日志文件或添加路径后扫描".into(),
            ok: true,
        }
    }

    pub fn add_paths(&mut self, paths: &[PathBuf]) {
        let notices = log_viewer::add_sources(&mut self.sources, paths);
        if !notices.is_empty() {
            self.status = notices.join(" · ");
            self.ok = true;
        }
        if !self.sources.is_empty() {
            self.scan();
        }
    }

    pub fn remove_at(&mut self, index: usize) {
        if index < self.sources.len() {
            self.sources.remove(index);
            self.scan();
        }
    }

    pub fn clear(&mut self) {
        self.sources.clear();
        self.search.replace_text("");
        self.use_regex = false;
        self.levels.clear();
        self.result = ScanResult::default();
        self.status = "拖入日志文件或添加路径后扫描".into();
        self.ok = true;
    }

    pub fn toggle_level(&mut self, level: LogLevel) {
        if let Some(pos) = self.levels.iter().position(|l| *l == level) {
            self.levels.remove(pos);
        } else {
            self.levels.push(level);
        }
        self.scan();
    }

    pub fn scan(&mut self) {
        if self.sources.is_empty() {
            self.result = ScanResult::default();
            self.status = "尚未添加文件".into();
            self.ok = true;
            return;
        }
        let query = LogQuery {
            search: self.search.text.clone(),
            use_regex: self.use_regex,
            from: None,
            to: None,
            levels: self.levels.clone(),
        };
        let result = log_viewer::scan(&self.sources, &query);
        let mut status = format!(
            "{} 文件 · 扫描 {} 行 · 匹配 {} · 显示 {}",
            result.files, result.scanned_lines, result.matched_total, result.shown
        );
        if result.truncated {
            status.push_str(" · 已截断");
        }
        if !result.errors.is_empty() {
            status.push_str(" · ");
            status.push_str(&result.errors.join("；"));
            self.ok = false;
        } else {
            self.ok = true;
        }
        self.status = status;
        self.result = result;
    }
}

pub fn view(s: &App, theme: &Theme, k: &Kit) -> El {
    let search = TextInput::new(&s.log.search)
        .placeholder("过滤文本…")
        .width(None)
        .on_edit(|s: &mut App| &mut s.log.search)
        .on_submit(|s: &mut App, _| s.log.scan())
        .build(k)
        .w_full();
    let regex = widgets::chip(theme, k, "正则", s.log.use_regex, |s: &mut App| {
        s.log.use_regex = !s.log.use_regex;
        s.log.scan();
    });
    let levels = widgets::cluster(
        theme,
        k,
        LEVELS.iter().map(|level| {
            let level = *level;
            widgets::chip(
                theme,
                k,
                level.as_str(),
                s.log.levels.contains(&level),
                move |s: &mut App| s.log.toggle_level(level),
            )
        }),
    );
    let scan = widgets::primary_button(k, "扫描", |s: &mut App| s.log.scan());
    let paste = widgets::ghost_button_tx(
        k,
        "粘贴",
        widgets::clipboard_into(widgets::PasteTarget::LogSearch),
    );
    let clear = widgets::ghost_button(k, "清空", |s: &mut App| s.log.clear());

    let mut sources = row().w_full().gap(6.0).flex_wrap().center_y();
    if s.log.sources.is_empty() {
        sources = sources.child(
            text("将日志文件拖到此窗口")
                .font(TextStyle::new(12.0, 400.0))
                .color(theme.faint),
        );
    } else {
        for (i, source) in s.log.sources.iter().enumerate() {
            sources = sources.child(source_chip(theme, k, i, source));
        }
    }

    let list = row_list(s, theme, k);

    widgets::tool_page(
        theme,
        k,
        widgets::toolbar_bar([search.w(240.0), regex, levels, scan], [paste, clear]),
        col()
            .w_full()
            .h_full()
            .gap(8.0)
            .min_h(0.0)
            .child(sources)
            .child(list.grow(1.0)),
    )
}

fn source_chip(theme: &Theme, k: &Kit, index: usize, source: &LogSource) -> El {
    row()
        .key(format!("src-{index}"))
        .gap(6.0)
        .px(8.0)
        .py(3.0)
        .center_y()
        .radius(k.radius.sm)
        .fill(theme.selected)
        .child(
            text(format!(
                "{} ({})",
                source.file_name,
                short_size(source.size_bytes)
            ))
            .font(TextStyle::new(11.0, 500.0))
            .color(theme.text),
        )
        .child(widgets::ghost_button(k, "×", move |s: &mut App| {
            s.log.remove_at(index);
        }))
}

fn short_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn level_color(theme: &Theme, level: LogLevel) -> Color {
    match level {
        LogLevel::Error => theme.error,
        LogLevel::Warn => theme.warning,
        LogLevel::Info => theme.accent,
        LogLevel::Debug => theme.muted,
        LogLevel::Trace | LogLevel::Unknown => theme.faint,
    }
}

fn row_list(s: &App, theme: &Theme, k: &Kit) -> El {
    let mut list = col().w_full().gap(1.0).padding(4.0);
    // Scan already caps at MAX_SHOWN_ROWS. Render in a scroll view so
    // long result sets stay usable without a dedicated virtual-list control.
    for (i, row) in s.log.result.rows.iter().enumerate() {
        list = list.child(log_row(theme, k, i, row));
    }
    if s.log.result.rows.is_empty() {
        list = list.child(
            text(if s.log.sources.is_empty() {
                "拖入或添加日志文件"
            } else {
                "没有匹配的行"
            })
            .font(TextStyle::new(12.0, 400.0))
            .color(theme.faint)
            .padding(10.0),
        );
    }
    widgets::well(
        theme,
        k,
        el().w_full()
            .h_full()
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(list),
    )
}

fn log_row(theme: &Theme, k: &Kit, index: usize, item: &LogRow) -> El {
    let copied = row_copy_text(item);
    let time = format_row_time(item.timestamp);
    let level = item.level.as_str();
    let level_fg = level_color(theme, item.level);
    let mut spans = Vec::new();
    for (start, end) in &item.highlight {
        let b0 = char_to_byte(&item.message, *start);
        let b1 = char_to_byte(&item.message, *end);
        if b1 > b0 {
            spans.push(Span::new(b0, b1).color(theme.accent));
        }
    }
    let message = text(item.message.clone())
        .font(TextStyle::new(12.0, 400.0).mono())
        .color(theme.text)
        .spans(spans)
        .wrap()
        .grow(1.0)
        .min_w(0.0);

    row()
        .key(format!("log-{index}-{}", item.line_no))
        .w_full()
        .gap(8.0)
        .px(6.0)
        .py(3.0)
        .center_y()
        .child(
            text(time)
                .font(TextStyle::new(11.0, 400.0).mono())
                .color(theme.faint)
                .w(168.0),
        )
        .child(
            text(level)
                .font(TextStyle::new(11.0, 600.0).mono())
                .color(level_fg)
                .w(56.0),
        )
        .child(
            text(format!("{}:{}", item.source_name, item.line_no))
                .font(TextStyle::new(11.0, 400.0).mono())
                .color(theme.muted)
                .w(140.0),
        )
        .child(message)
        .child(widgets::copy_icon_button(
            k,
            move |s: &mut App, tx: &mut Tx| {
                tx.copy(copied.clone());
                s.notice = "已复制（保留换行）".into();
            },
        ))
}

fn char_to_byte(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(i, _)| i)
        .unwrap_or(s.len())
}
