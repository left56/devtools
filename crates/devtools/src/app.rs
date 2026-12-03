//! App state for the Rune product UI.

use std::collections::BTreeSet;

use devtools_core::{Category, Registry, ToolMeta, ids};
use rune::{AppHandle, Key, KeyEvent, TextEdit, Tx};

use crate::prefs::{self, Prefs};
use crate::theme::Theme;
use crate::tools::{
    self, Base64State, BatchState, ColorState, DataFormatState, GenerateState, GeoState,
    InspectorState, JsonState, LogState, NetworkState, PalettesState,
};

pub struct App {
    /// Filled from `main` after `App::new` so background work can update the UI.
    pub handle: Option<AppHandle<App>>,
    pub registry: Registry,
    pub prefs: Prefs,
    pub selected: &'static str,
    pub sidebar_collapsed: bool,
    pub palette_open: bool,
    pub palette_query: TextEdit,
    pub palette_index: usize,
    pub notice: String,
    /// Sink for paste when no tool field is active (unused in the shipped catalog).
    pub paste_scratch: TextEdit,
    /// Scene / test override. `None` follows env then the system appearance.
    pub theme_override: Option<bool>,
    pub json: JsonState,
    pub color: ColorState,
    pub base64: Base64State,
    pub data_format: DataFormatState,
    pub batch: BatchState,
    pub generate: GenerateState,
    pub inspector: InspectorState,
    pub network: NetworkState,
    pub log: LogState,
    pub geo: GeoState,
    pub palettes: PalettesState,
}

impl App {
    pub fn init() -> Self {
        let theme_override = Theme::force_from_env();
        Self {
            handle: None,
            registry: Registry::new(devtools_tools::catalog()),
            prefs: prefs::load(),
            selected: ids::JSON,
            sidebar_collapsed: false,
            palette_open: false,
            palette_query: TextEdit::new(""),
            palette_index: 0,
            notice: String::new(),
            paste_scratch: TextEdit::new(""),
            theme_override,
            json: JsonState::new(),
            color: ColorState::new(),
            base64: Base64State::new(),
            data_format: DataFormatState::new(),
            batch: BatchState::new(),
            generate: GenerateState::new(),
            inspector: InspectorState::new(),
            network: NetworkState::new(),
            log: LogState::new(),
            geo: GeoState::new(),
            palettes: PalettesState::new(),
        }
    }

    pub fn is_dark(&self, system_dark: bool) -> bool {
        self.theme_override.unwrap_or(system_dark)
    }

    pub fn set_dark(&mut self, dark: bool) {
        self.theme_override = Some(dark);
    }

    pub fn selected_meta(&self) -> Option<&ToolMeta> {
        self.registry.get(self.selected)
    }

    pub fn select_tool(&mut self, id: &str) {
        let Some(tool) = self.registry.get(id) else {
            return;
        };
        self.selected = tool.id;
        self.prefs.touch_recent(tool.id);
        if let Err(err) = prefs::save(&self.prefs) {
            eprintln!("devtools: failed to save prefs: {err}");
        }
        self.palette_open = false;
        self.notice.clear();
        tools::bind_selected(self);
    }

    pub fn toggle_favorite(&mut self, id: &str) {
        self.prefs.toggle_favorite(id);
        if let Err(err) = prefs::save(&self.prefs) {
            eprintln!("devtools: failed to save prefs: {err}");
        }
        self.notice = if self.prefs.is_favorite(id) {
            "已加入收藏".into()
        } else {
            "已取消收藏".into()
        };
    }

    pub fn toggle_palette(&mut self) {
        self.palette_open = !self.palette_open;
        if self.palette_open {
            self.palette_query.replace_text("");
            self.palette_index = 0;
        }
    }

    pub fn palette_tools(&self) -> Vec<ToolMeta> {
        let query = self.palette_query.text.clone();
        let searched: Vec<ToolMeta> = self
            .registry
            .search(&query, None)
            .into_iter()
            .copied()
            .collect();
        if !query.trim().is_empty() {
            return searched;
        }
        let mut ordered = Vec::new();
        let mut seen = BTreeSet::new();
        for id in self.prefs.recent_ids() {
            if let Some(tool) = self.registry.get(id)
                && seen.insert(tool.id)
            {
                ordered.push(*tool);
            }
        }
        for tool in searched {
            if seen.insert(tool.id) {
                ordered.push(tool);
            }
        }
        ordered
    }

    pub fn palette_recent_count(&self) -> usize {
        if !self.palette_query.text.trim().is_empty() {
            return 0;
        }
        self.prefs
            .recent_ids()
            .into_iter()
            .filter(|id| self.registry.get(id).is_some())
            .count()
    }

    pub fn palette_move(&mut self, delta: i32) {
        let n = self.palette_tools().len();
        if n == 0 {
            self.palette_index = 0;
            return;
        }
        let idx = self.palette_index as i32 + delta;
        self.palette_index = idx.rem_euclid(n as i32) as usize;
    }

    pub fn palette_confirm(&mut self) {
        if let Some(tool) = self.palette_tools().get(self.palette_index).copied() {
            self.select_tool(tool.id);
        }
    }

    pub fn sidebar_tools(&self, category: Option<Category>) -> Vec<ToolMeta> {
        self.registry
            .search("", category)
            .into_iter()
            .copied()
            .collect()
    }
}

pub fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.is_command('k') && !ev.mods.shift {
        s.toggle_palette();
        return true;
    }
    if ev.is_command('b') && !ev.mods.shift && !ev.mods.alt {
        s.sidebar_collapsed = !s.sidebar_collapsed;
        return true;
    }
    if ev.key == Key::Escape && s.palette_open {
        s.palette_open = false;
        return true;
    }
    if s.palette_open {
        match ev.key {
            Key::Down => {
                s.palette_move(1);
                return true;
            }
            Key::Up => {
                s.palette_move(-1);
                return true;
            }
            Key::Enter => {
                s.palette_confirm();
                return true;
            }
            _ => {}
        }
    }
    // Explicit paste (never a background clipboard watch).
    if ev.is_command('v') && ev.mods.shift {
        tx.read_clipboard(|s: &mut App, content, _| {
            let pasted = content.text();
            if pasted.is_empty() {
                s.notice = "剪贴板为空".into();
                return;
            }
            tools::paste_target(s).replace_text(pasted);
            tools::after_paste(s);
            s.notice = "已粘贴".into();
        });
        return true;
    }
    if ev.key == Key::Enter && ev.mods.cmd {
        tools::run_active(s);
        return true;
    }
    if tools::on_key(s, ev, tx) {
        return true;
    }
    false
}
