//! Log viewer workbench: multi-file scan, filter, and a virtualized row list.

use std::borrow::Cow;
use std::path::PathBuf;

use devtools_tools::log_viewer::{
    self, CONTEXT_RADIUS, ContextResult, LogLevel, LogQuery, LogRow, LogSource, ScanResult,
    format_row_time, query_is_active, row_copy_text,
};
use rune::{
    Color, Cursor, El, GrowthSpec, Key, KeyEvent, ScrollSpec, Span, TextEdit, TextStyle, Tx, col,
    el, row, text,
};
use rune_kit::{Kit, SegmentedControl, TextInput};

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

/// Estimated height of one compact, single-line log row (padding + 12px type).
const ROW_ESTIMATE: f32 = 28.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListMode {
    /// Only rows that match the current filter (or the capped scan list).
    Matches,
    /// Same-file neighbors around the selected row, with matches highlighted.
    Context,
}

pub struct LogState {
    pub sources: Vec<LogSource>,
    pub search: TextEdit,
    pub use_regex: bool,
    pub levels: Vec<LogLevel>,
    pub result: ScanResult,
    pub status: String,
    pub ok: bool,
    /// Bumped whenever the visible row set changes, so `virtual_rows` can skip a full rekey.
    pub list_epoch: u64,
    pub mode: ListMode,
    /// Selected row identity (`source_name`, 1-based `line_no`).
    pub selected: Option<(String, u64)>,
    pub context: ContextResult,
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
            list_epoch: 0,
            mode: ListMode::Matches,
            selected: None,
            context: ContextResult::default(),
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
        self.context = ContextResult::default();
        self.selected = None;
        self.mode = ListMode::Matches;
        self.status = "拖入日志文件或添加路径后扫描".into();
        self.ok = true;
        self.list_epoch = self.list_epoch.wrapping_add(1);
    }

    pub fn toggle_level(&mut self, level: LogLevel) {
        if let Some(pos) = self.levels.iter().position(|l| *l == level) {
            self.levels.remove(pos);
        } else {
            self.levels.push(level);
        }
        self.scan();
    }

    pub fn query(&self) -> LogQuery {
        LogQuery {
            search: self.search.text.clone(),
            use_regex: self.use_regex,
            from: None,
            to: None,
            levels: self.levels.clone(),
        }
    }

    pub fn filter_active(&self) -> bool {
        query_is_active(&self.query())
    }

    pub fn visible_rows(&self) -> &[LogRow] {
        if self.mode == ListMode::Context && !self.context.rows.is_empty() {
            &self.context.rows
        } else {
            &self.result.rows
        }
    }

    pub fn is_selected(&self, row: &LogRow) -> bool {
        self.selected
            .as_ref()
            .is_some_and(|(name, no)| *name == row.source_name && *no == row.line_no)
    }

    pub fn scan(&mut self) {
        if self.sources.is_empty() {
            self.result = ScanResult::default();
            self.context = ContextResult::default();
            self.selected = None;
            self.status = "尚未添加文件".into();
            self.ok = true;
            self.list_epoch = self.list_epoch.wrapping_add(1);
            return;
        }
        let result = log_viewer::scan(&self.sources, &self.query());
        self.ok = result.errors.is_empty();
        self.result = result;
        if let Some((name, no)) = self.selected.as_ref() {
            let still = self
                .result
                .rows
                .iter()
                .any(|r| r.source_name == *name && r.line_no == *no);
            if !still {
                self.selected = None;
            }
        }
        if self.mode == ListMode::Context {
            self.ensure_selection();
            self.reload_context();
        } else {
            self.context = ContextResult::default();
        }
        self.refresh_status();
        self.list_epoch = self.list_epoch.wrapping_add(1);
    }

    pub fn set_mode(&mut self, mode: ListMode) {
        if self.mode == mode {
            if mode == ListMode::Context {
                self.ensure_selection();
                self.reload_context();
                self.refresh_status();
                self.list_epoch = self.list_epoch.wrapping_add(1);
            }
            return;
        }
        self.mode = mode;
        if mode == ListMode::Context {
            self.ensure_selection();
            self.reload_context();
        }
        self.refresh_status();
        self.list_epoch = self.list_epoch.wrapping_add(1);
    }

    /// Select a visible row. In context mode, clicking a *match* recenters the
    /// file window on that line; neighbors are selected without a reload.
    pub fn select_row(&mut self, source_name: String, line_no: u64, is_match: bool) {
        let already = self
            .selected
            .as_ref()
            .is_some_and(|(n, l)| *n == source_name && *l == line_no);
        let recenter = self.mode == ListMode::Context
            && is_match
            && self.filter_active()
            && !already
            && !(self.context.around_line == line_no && self.context.source_name == source_name);
        self.selected = Some((source_name, line_no));
        if recenter {
            self.reload_context();
            self.refresh_status();
            self.list_epoch = self.list_epoch.wrapping_add(1);
        }
    }

    pub fn move_selection(&mut self, delta: i32) {
        let rows = self.visible_rows();
        if rows.is_empty() {
            return;
        }
        let current = self.selected.as_ref().and_then(|(name, no)| {
            rows.iter()
                .position(|r| r.source_name == *name && r.line_no == *no)
        });
        let last = rows.len() - 1;
        let next = match current {
            Some(i) => (i as i32 + delta).clamp(0, last as i32) as usize,
            None if delta >= 0 => 0,
            None => last,
        };
        let row = &rows[next];
        self.selected = Some((row.source_name.clone(), row.line_no));
        // Arrow keys stay inside the current list; they do not reload context.
    }

    pub fn jump_match(&mut self, delta: i32) {
        let rows = &self.result.rows;
        if rows.is_empty() {
            return;
        }
        let current = self.selected.as_ref().and_then(|(name, no)| {
            rows.iter()
                .position(|r| r.source_name == *name && r.line_no == *no)
        });
        let last = rows.len() - 1;
        let next = match current {
            Some(i) => (i as i32 + delta).clamp(0, last as i32) as usize,
            None if delta >= 0 => 0,
            None => last,
        };
        let row = &rows[next];
        self.selected = Some((row.source_name.clone(), row.line_no));
        if self.mode == ListMode::Context {
            self.reload_context();
            self.refresh_status();
            self.list_epoch = self.list_epoch.wrapping_add(1);
        }
    }

    fn ensure_selection(&mut self) {
        if self.selected.is_some() {
            return;
        }
        if let Some(row) = self.result.rows.first() {
            self.selected = Some((row.source_name.clone(), row.line_no));
        }
    }

    fn reload_context(&mut self) {
        self.context = ContextResult::default();
        let Some((name, line)) = self.selected.clone() else {
            return;
        };
        let Some(source) = self.sources.iter().find(|s| s.file_name == name).cloned() else {
            self.context.errors.push(format!("找不到文件 {name}"));
            return;
        };
        self.context = log_viewer::collect_context(&source, line, &self.query(), CONTEXT_RADIUS);
    }

    fn refresh_status(&mut self) {
        if self.sources.is_empty() {
            self.status = "尚未添加文件".into();
            return;
        }
        let result = &self.result;
        let mut status = if self.mode == ListMode::Context && self.selected.is_some() {
            format!(
                "{} 文件 · 扫描 {} 行 · 匹配 {} · 含上下文 ±{} · 显示 {}",
                result.files,
                result.scanned_lines,
                result.matched_total,
                self.context.radius,
                self.context.rows.len()
            )
        } else {
            format!(
                "{} 文件 · 扫描 {} 行 · 匹配 {} · 显示 {}",
                result.files, result.scanned_lines, result.matched_total, result.shown
            )
        };
        if result.truncated {
            status.push_str(" · 已截断");
        }
        let mut errors = result.errors.clone();
        errors.extend(self.context.errors.iter().cloned());
        if !errors.is_empty() {
            status.push_str(" · ");
            status.push_str(&errors.join("；"));
            self.ok = false;
        } else {
            self.ok = true;
        }
        self.status = status;
    }
}

pub fn on_key(s: &mut App, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if ev.mods.cmd || ev.mods.shift {
        return false;
    }
    match ev.key {
        Key::Up if ev.mods.alt => {
            s.log.jump_match(-1);
            true
        }
        Key::Down if ev.mods.alt => {
            s.log.jump_match(1);
            true
        }
        Key::Up => {
            s.log.move_selection(-1);
            true
        }
        Key::Down => {
            s.log.move_selection(1);
            true
        }
        _ => false,
    }
}

fn row_key(row: &LogRow) -> String {
    format!("log-{}:{}", row.source_name, row.line_no)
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

    let mode_bar = mode_bar(s, k);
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
            .min_w(0.0)
            .child(sources)
            .child(mode_bar)
            .child(list.grow(1.0).min_h(0.0).min_w(0.0)),
    )
}

fn mode_bar(s: &App, k: &Kit) -> El {
    let selected = match s.log.mode {
        ListMode::Matches => 0,
        ListMode::Context => 1,
    };
    let modes = SegmentedControl::new(&["仅匹配", "含上下文"], Some(selected))
        .fit()
        .label("列表显示")
        .help(0, "只列出筛选命中的行")
        .help(1, "查看选中行附近的日志")
        .on_pick(|s: &mut App, i, _tx| {
            s.log.set_mode(if i == 1 {
                ListMode::Context
            } else {
                ListMode::Matches
            });
        })
        .build(k);
    row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(modes)
        .child(widgets::ghost_button(k, "上一处", |s: &mut App| {
            s.log.jump_match(-1);
        }))
        .child(widgets::ghost_button(k, "下一处", |s: &mut App| {
            s.log.jump_match(1);
        }))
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
    let rows = s.log.visible_rows();
    let selected = s
        .log
        .selected
        .as_ref()
        .and_then(|(name, no)| {
            rows.iter()
                .find(|r| r.source_name == *name && r.line_no == *no)
                .map(row_key)
        })
        .unwrap_or_default();
    let body = if rows.is_empty() {
        let empty = if s.log.sources.is_empty() {
            "拖入或添加日志文件"
        } else if s.log.mode == ListMode::Context && !s.log.context.errors.is_empty() {
            "无法加载上下文"
        } else {
            "没有匹配的行"
        };
        text(empty)
            .font(TextStyle::new(12.0, 400.0))
            .color(theme.faint)
            .padding(10.0)
    } else {
        let theme = *theme;
        let k = k.clone();
        let selected = selected.clone();
        let reserve_time = rows
            .iter()
            .any(|r| r.timestamp.is_some() && !r.is_continuation);
        col()
            .key("log-rows")
            .w_full()
            .growth(GrowthSpec::default())
            .virtual_rows(
                s.log.visible_rows().len(),
                ROW_ESTIMATE,
                |s: &App, i| Cow::Owned(row_key(&s.log.visible_rows()[i])),
                move |s: &App, i| {
                    let item = &s.log.visible_rows()[i];
                    log_row(
                        &theme,
                        &k,
                        item,
                        s.log.is_selected(item),
                        s.log.mode == ListMode::Context,
                        s.log.filter_active(),
                        reserve_time,
                    )
                },
            )
            .virtual_rows_version(s.log.list_epoch)
            .reveal_selected(true)
            .virtual_selected_row(if selected.is_empty() {
                None
            } else {
                Some(selected.as_str())
            })
    };
    widgets::well(
        theme,
        k,
        col()
            .key("log-scroll")
            .w_full()
            .h_full()
            .grow(1.0)
            .min_h(0.0)
            .min_w(0.0)
            .scroll(ScrollSpec::default())
            .child(body),
    )
}

fn log_row(
    theme: &Theme,
    k: &Kit,
    item: &LogRow,
    selected: bool,
    in_context: bool,
    filter_on: bool,
    reserve_time: bool,
) -> El {
    let copied = row_copy_text(item);
    let source_name = item.source_name.clone();
    let line_no = item.line_no;
    let is_match = item.is_match;
    let continuation = item.is_continuation;
    let show_level = !continuation && item.level != LogLevel::Unknown;
    let show_time = reserve_time && !continuation && item.timestamp.is_some();
    let level_fg = level_color(theme, item.level);
    let mut spans = Vec::new();
    for (start, end) in &item.highlight {
        let b0 = char_to_byte(&item.message, *start);
        let b1 = char_to_byte(&item.message, *end);
        if b1 > b0 {
            spans.push(Span::new(b0, b1).color(theme.accent));
        }
    }

    let mark_match = in_context && filter_on && is_match && !continuation;
    let quiet = continuation || (in_context && filter_on && !is_match);
    let fill = if selected {
        theme.selected
    } else if mark_match {
        theme.accent_muted
    } else {
        Color::TRANSPARENT
    };
    let msg_color = if quiet { theme.muted } else { theme.text };
    let marker = if mark_match {
        theme.accent
    } else {
        Color::TRANSPARENT
    };

    let message = text(item.message.clone())
        .font(TextStyle::new(12.0, 400.0).mono())
        .color(msg_color)
        .spans(spans)
        .truncate()
        .grow(1.0)
        .min_w(0.0);

    let mut line = row()
        .key(row_key(item))
        .w_full()
        .min_w(0.0)
        .h(ROW_ESTIMATE)
        .gap(8.0)
        .pl(if continuation { 12.0 } else { 4.0 })
        .pr(6.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .fill(fill)
        .child(el_marker(marker))
        .on_press(move |s: &mut App| {
            s.log.select_row(source_name.clone(), line_no, is_match);
        });

    if reserve_time {
        line = line.child(if show_time {
            text(format_row_time(item.timestamp))
                .font(TextStyle::new(11.0, 400.0).mono())
                .color(theme.faint)
                .w(168.0)
        } else {
            el().w(168.0)
        });
    }

    line.child(if show_level {
        text(item.level.as_str())
            .font(TextStyle::new(11.0, 600.0).mono())
            .color(level_fg)
            .w(48.0)
    } else {
        el().w(48.0)
    })
    .child(message)
    .child(widgets::copy_icon_button(
        k,
        move |s: &mut App, tx: &mut Tx| {
            tx.copy(copied.clone());
            s.notice = "已复制（保留换行）".into();
        },
    ))
}

fn el_marker(color: Color) -> El {
    el().w(2.0).h(16.0).radius(1.0).fill(color)
}

fn char_to_byte(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(i, _)| i)
        .unwrap_or(s.len())
}
