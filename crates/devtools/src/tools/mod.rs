//! Ported tool workbenches, plus a placeholder for everything else.

mod base64;
mod color;
mod data_format;
mod json;
mod placeholder;

use rune::El;
use rune_kit::Kit;

use crate::app::App;
use crate::theme::Theme;
use devtools_core::ids;

pub use base64::Base64State;
pub use color::ColorState;
pub use data_format::DataFormatState;
pub use json::{JsonMode, JsonState};

pub fn is_ported(id: &str) -> bool {
    matches!(id, ids::JSON | ids::COLOR | ids::BASE64 | ids::DATA_FORMAT)
}

pub fn workbench(s: &App, theme: &Theme, k: &Kit) -> El {
    match s.selected {
        ids::JSON => json::view(s, theme, k),
        ids::COLOR => color::view(s, theme, k),
        ids::BASE64 => base64::view(s, theme, k),
        ids::DATA_FORMAT => data_format::view(s, theme, k),
        _ => placeholder::view(s, theme, k),
    }
}

pub fn run_active(s: &mut App) {
    match s.selected {
        ids::JSON => s.json.format(),
        ids::COLOR => s.color.refresh(),
        ids::BASE64 => s.base64.convert(),
        ids::DATA_FORMAT => s.data_format.convert(),
        _ => s.notice = "此工具的界面尚未从 GPUI 迁到 Rune".into(),
    }
}

pub fn paste_target(s: &mut App) -> &mut rune::TextEdit {
    match s.selected {
        ids::JSON => &mut s.json.input,
        ids::COLOR => &mut s.color.hex,
        ids::BASE64 => &mut s.base64.input,
        ids::DATA_FORMAT => &mut s.data_format.input,
        _ => &mut s.sidebar_query,
    }
}

pub fn after_paste(s: &mut App) {
    match s.selected {
        ids::COLOR => s.color.sync_from_hex(),
        ids::BASE64 => s.base64.convert(),
        ids::DATA_FORMAT => s.data_format.convert(),
        ids::JSON => s.json.preview_status(),
        _ => {}
    }
}
