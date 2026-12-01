//! Native offline developer workbench — Rune UI preview.

mod app;
mod prefs;
mod shell;
mod theme;
mod tools;
mod widgets;

use rune::{AppSpec, KeyEvent, Tx};

use app::App;

fn view(s: &App, cx: &mut rune::Cx<App>) -> rune::El {
    shell::view(s, cx)
}

fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    app::on_key(s, ev, tx)
}

fn main() {
    rune::run(AppSpec::<App> {
        min_size: Some((860.0, 560.0)),
        scenes: SCENES,
        on_key: Some(on_key),
        ..AppSpec::new("Devtools", (1240.0, 780.0), App::init, view)
    });
}

const LONG_JSON: &str = r#"{
  "name": "devtools",
  "note": "This is a deliberately long single-line string that should wrap in the JSON output pane instead of overflowing the workbench: https://example.com/very/long/path/to/a/resource?query=abcdefghijklmnopqrstuvwxyz0123456789",
  "items": [1, 2, 3],
  "nested": {"ok": true, "count": 2}
}"#;

const SAMPLE_JSON: &str = r#"{"hello":"world","items":[1,2,3],"nested":{"ok":true}}"#;

fn scene_dark_shell(s: &mut App) {
    s.theme_override = Some(true);
    s.select_tool(devtools_core::ids::JSON);
    s.json.input.replace_text(SAMPLE_JSON);
    s.json.preview_status();
}

fn scene_light_shell(s: &mut App) {
    s.theme_override = Some(false);
    s.select_tool(devtools_core::ids::JSON);
    s.json.input.replace_text(SAMPLE_JSON);
    s.json.preview_status();
}

fn scene_dark_json(s: &mut App) {
    s.theme_override = Some(true);
    s.select_tool(devtools_core::ids::JSON);
    s.json.input.replace_text(LONG_JSON);
    s.json.format();
}

fn scene_light_json(s: &mut App) {
    s.theme_override = Some(false);
    s.select_tool(devtools_core::ids::JSON);
    s.json.input.replace_text(LONG_JSON);
    s.json.format();
}

fn scene_dark_json_tree(s: &mut App) {
    s.theme_override = Some(true);
    s.select_tool(devtools_core::ids::JSON);
    s.json.input.replace_text(LONG_JSON);
    s.json.preview_status();
    s.json.mode = tools::JsonMode::Tree;
}

fn scene_light_json_tree(s: &mut App) {
    s.theme_override = Some(false);
    s.select_tool(devtools_core::ids::JSON);
    s.json.input.replace_text(LONG_JSON);
    s.json.preview_status();
    s.json.mode = tools::JsonMode::Tree;
}

fn scene_dark_color(s: &mut App) {
    s.theme_override = Some(true);
    s.select_tool(devtools_core::ids::COLOR);
}

fn scene_light_color(s: &mut App) {
    s.theme_override = Some(false);
    s.select_tool(devtools_core::ids::COLOR);
}

fn scene_dark_base64(s: &mut App) {
    s.theme_override = Some(true);
    s.select_tool(devtools_core::ids::BASE64);
    s.base64.input.replace_text("hello world");
    s.base64.convert();
}

fn scene_light_base64(s: &mut App) {
    s.theme_override = Some(false);
    s.select_tool(devtools_core::ids::BASE64);
    s.base64.input.replace_text("hello world");
    s.base64.convert();
}

fn scene_dark_data_format(s: &mut App) {
    s.theme_override = Some(true);
    s.select_tool(devtools_core::ids::DATA_FORMAT);
    s.data_format.input.replace_text(SAMPLE_JSON);
    s.data_format.output_kind = devtools_tools::data_format::FormatKind::Yaml;
    s.data_format.convert();
}

fn scene_light_data_format(s: &mut App) {
    s.theme_override = Some(false);
    s.select_tool(devtools_core::ids::DATA_FORMAT);
    s.data_format.input.replace_text(SAMPLE_JSON);
    s.data_format.output_kind = devtools_tools::data_format::FormatKind::Yaml;
    s.data_format.convert();
}

fn scene_dark_palette(s: &mut App) {
    s.theme_override = Some(true);
    s.select_tool(devtools_core::ids::JSON);
    s.toggle_palette();
}

fn scene_light_palette(s: &mut App) {
    s.theme_override = Some(false);
    s.select_tool(devtools_core::ids::JSON);
    s.toggle_palette();
}

fn scene_placeholder(s: &mut App) {
    s.theme_override = Some(true);
    s.select_tool(devtools_core::ids::HASH);
}

const SCENES: &[(&str, fn(&mut App))] = &[
    ("dark-shell", scene_dark_shell),
    ("light-shell", scene_light_shell),
    ("dark-json", scene_dark_json),
    ("light-json", scene_light_json),
    ("dark-json-tree", scene_dark_json_tree),
    ("light-json-tree", scene_light_json_tree),
    ("dark-color", scene_dark_color),
    ("light-color", scene_light_color),
    ("dark-base64", scene_dark_base64),
    ("light-base64", scene_light_base64),
    ("dark-data-format", scene_dark_data_format),
    ("light-data-format", scene_light_data_format),
    ("dark-palette", scene_dark_palette),
    ("light-palette", scene_light_palette),
    ("placeholder", scene_placeholder),
];
