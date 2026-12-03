//! Tool workbenches. Custom pages for JSON and Color; shared workbenches for the rest.

mod base64;
mod batch;
mod color;
mod data_format;
mod dispatch;
mod generate;
mod geo;
mod inspector;
mod json;
mod log;
mod network;
mod palettes;
mod placeholder;
mod tailwind;

use std::path::PathBuf;

use rune::{El, KeyEvent, Tx};
use rune_kit::Kit;

use crate::app::App;
use crate::theme::Theme;
use crate::widgets::StatusKind;
use devtools_core::ids;
use devtools_tools::{
    is_batch_generate_tool, is_batch_tool, is_inspector_tool, is_log_viewer_tool, is_network_tool,
    is_transform_tool,
};

pub use base64::Base64State;
pub use batch::BatchState;
pub use color::ColorState;
pub use data_format::DataFormatState;
pub use generate::GenerateState;
pub use geo::GeoState;
pub use inspector::InspectorState;
pub use json::{JsonMode, JsonState};
pub use log::LogState;
pub use network::NetworkState;
pub use palettes::PalettesState;

pub fn is_ported(id: &str) -> bool {
    matches!(
        id,
        ids::JSON | ids::COLOR | ids::TAILWIND_COLORS | ids::GEO_CHECK
    ) || is_batch_tool(id)
        || is_transform_tool(id)
        || is_inspector_tool(id)
        || is_network_tool(id)
        || is_log_viewer_tool(id)
}

pub fn workbench(s: &App, theme: &Theme, k: &Kit) -> El {
    match s.selected {
        ids::JSON => json::view(s, theme, k),
        ids::COLOR => color::view(s, theme, k),
        ids::BASE64 => base64::view(s, theme, k),
        ids::DATA_FORMAT => data_format::view(s, theme, k),
        ids::TAILWIND_COLORS => tailwind::view(s, theme, k),
        ids::COLOR_PALETTES => palettes::view(s, theme, k),
        ids::GEO_CHECK => geo::view(s, theme, k),
        id if is_log_viewer_tool(id) => log::view(s, theme, k),
        id if is_inspector_tool(id) => inspector::view(s, theme, k),
        id if is_network_tool(id) => network::view(s, theme, k),
        id if is_transform_tool(id) => generate::view(s, theme, k),
        id if is_batch_tool(id) => batch::view(s, theme, k),
        _ => placeholder::view(s, theme, k),
    }
}

pub fn run_active(s: &mut App) {
    match s.selected {
        ids::JSON => s.json.format(),
        ids::COLOR => s.color.refresh(),
        ids::BASE64 => s.base64.convert(),
        ids::DATA_FORMAT => s.data_format.convert(),
        ids::GEO_CHECK => s.geo.lookup(),
        id if is_log_viewer_tool(id) => s.log.scan(),
        id if is_inspector_tool(id) => s.inspector.refresh(),
        id if is_network_tool(id) => s.network.run(),
        id if is_transform_tool(id) => s.generate.generate(),
        id if is_batch_generate_tool(id) && s.batch.input.text.trim().is_empty() => {
            s.batch.generate();
        }
        id if is_batch_tool(id) => s.batch.refresh(),
        _ => {}
    }
}

pub fn paste_target(s: &mut App) -> &mut rune::TextEdit {
    match s.selected {
        ids::JSON => &mut s.json.input,
        ids::COLOR => &mut s.color.hex,
        ids::BASE64 => &mut s.base64.input,
        ids::DATA_FORMAT => &mut s.data_format.input,
        ids::GEO_CHECK => &mut s.geo.query,
        id if is_log_viewer_tool(id) => &mut s.log.search,
        id if is_inspector_tool(id) => &mut s.inspector.primary,
        id if is_network_tool(id) => &mut s.network.primary,
        id if is_transform_tool(id) => &mut s.generate.name,
        id if is_batch_tool(id) => &mut s.batch.input,
        _ => &mut s.paste_scratch,
    }
}

pub fn after_paste(s: &mut App) {
    match s.selected {
        ids::COLOR => s.color.sync_from_hex(),
        ids::COLOR_PALETTES => {
            s.palettes.sync_from_input(&s.batch.input.text.clone());
            s.batch.refresh();
        }
        ids::BASE64 => s.base64.convert(),
        ids::DATA_FORMAT => s.data_format.convert(),
        ids::JSON => s.json.preview_status(),
        ids::GEO_CHECK => s.geo.lookup(),
        id if is_inspector_tool(id) => s.inspector.refresh(),
        id if is_batch_tool(id) && !is_batch_generate_tool(id) => s.batch.refresh(),
        id if is_batch_tool(id) && id == ids::BIP39 => s.batch.refresh(),
        _ => {}
    }
}

pub fn chrome_status(s: &App) -> (String, StatusKind) {
    match s.selected {
        ids::JSON => status_pair(
            &s.json.status,
            s.json.ok,
            s.json.input.text.trim().is_empty(),
        ),
        ids::COLOR => {
            if let Some(err) = &s.color.error {
                (err.clone(), StatusKind::Error)
            } else {
                (String::new(), StatusKind::Neutral)
            }
        }
        ids::BASE64 => status_pair(
            &s.base64.status,
            s.base64.ok,
            s.base64.input.text.is_empty(),
        ),
        ids::DATA_FORMAT => status_pair(
            &s.data_format.status,
            s.data_format.ok,
            s.data_format.input.text.trim().is_empty(),
        ),
        ids::GEO_CHECK => status_pair(
            &s.geo.status,
            s.geo.ok,
            s.geo.query.text.trim().is_empty() && s.geo.rows.is_empty(),
        ),
        id if is_log_viewer_tool(id) => {
            if s.log.result.truncated && s.log.ok {
                (s.log.status.clone(), StatusKind::Warning)
            } else {
                status_pair(&s.log.status, s.log.ok, s.log.sources.is_empty())
            }
        }
        id if is_inspector_tool(id) => status_pair(
            &s.inspector.status,
            s.inspector.ok,
            s.inspector.primary.text.trim().is_empty()
                && s.inspector.secondary.text.trim().is_empty(),
        ),
        id if is_network_tool(id) => status_pair(
            &s.network.status,
            s.network.ok,
            matches!(s.network.result, network::NetworkResult::Idle),
        ),
        id if is_transform_tool(id) => status_pair(
            &s.generate.status,
            s.generate.ok,
            s.generate.output.text.is_empty(),
        ),
        id if is_batch_tool(id) => {
            let empty = s.batch.rows.is_empty() && s.batch.error.is_none();
            let ok = s.batch.error.is_none();
            status_pair(&s.batch.status, ok, empty)
        }
        _ => (String::new(), StatusKind::Neutral),
    }
}

fn status_pair(status: &str, ok: bool, empty: bool) -> (String, StatusKind) {
    let kind = if !ok {
        StatusKind::Error
    } else if empty {
        StatusKind::Neutral
    } else {
        StatusKind::Success
    };
    (status.to_owned(), kind)
}

pub fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if is_log_viewer_tool(s.selected) {
        return log::on_key(s, ev, tx);
    }
    false
}

pub fn bind_selected(s: &mut App) {
    let id = s.selected;
    if is_log_viewer_tool(id) {
        return;
    }
    if is_inspector_tool(id) {
        s.inspector.bind(id);
    } else if is_network_tool(id) {
        s.network.bind(id);
    } else if is_transform_tool(id) {
        s.generate.bind(id);
    } else if is_batch_tool(id)
        && !matches!(id, ids::JSON | ids::COLOR | ids::BASE64 | ids::DATA_FORMAT)
    {
        s.batch.bind(id);
        if id == ids::COLOR_PALETTES {
            s.palettes.sync_from_input(&s.batch.input.text.clone());
        }
    }
}

pub fn apply_dropped_paths(s: &mut App, paths: &[PathBuf]) {
    if paths.is_empty() {
        return;
    }
    match s.selected {
        id if is_log_viewer_tool(id) => {
            s.log.add_paths(paths);
            s.notice = format!("已处理 {} 个路径", paths.len());
        }
        ids::BASE64_FILE | ids::BASE64_IMAGE => {
            s.batch.bind(s.selected);
            s.batch.input.replace_text(paths[0].display().to_string());
            s.batch.refresh();
            s.notice = "已放入文件路径".into();
        }
        _ => match std::fs::read_to_string(&paths[0]) {
            Ok(text) if text.len() <= 2_000_000 => {
                paste_target(s).replace_text(text);
                after_paste(s);
                s.notice = format!("已读入 {}", paths[0].display());
            }
            Ok(_) => s.notice = "文件过大，未读入".into(),
            Err(err) => s.notice = format!("无法读取：{err}"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_tool_has_a_workbench() {
        for tool in devtools_tools::catalog() {
            assert!(
                is_ported(tool.id),
                "catalog tool {} has no Rune workbench",
                tool.id
            );
        }
    }
}
