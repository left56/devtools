//! Native offline developer workbench — Rune UI.

mod app;
mod prefs;
mod shell;
mod theme;
mod tools;
mod widgets;

use rune::{AppSpec, Chrome, KeyEvent, Tx};

use app::App;

fn view(s: &App, cx: &mut rune::Cx<App>) -> rune::El {
    shell::view(s, cx)
}

fn on_key(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    app::on_key(s, ev, tx)
}

fn window_chrome() -> Chrome {
    // macOS uses a full-size content view so the app can draw under a transparent
    // titlebar. Traffic lights then sit over the sidebar header; the view pads by
    // `cx.titlebar_inset()`. Other platforms keep their native frame and must not
    // advertise traffic lights, or headless `--snap` would reserve a macOS inset.
    #[cfg(target_os = "macos")]
    {
        Chrome {
            full_size_content: true,
            // Center the 14 pt buttons in the 36 pt header: (36 - 14) / 2 = 11.
            traffic_lights: Some((12.0, 11.0)),
            drag_regions: true,
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        Chrome {
            full_size_content: false,
            traffic_lights: None,
            drag_regions: true,
        }
    }
}

fn main() {
    let app = rune::App::new(AppSpec::<App> {
        min_size: Some((860.0, 560.0)),
        scenes: SCENES,
        on_key: Some(on_key),
        ..AppSpec::new("Devtools", (1240.0, 780.0), App::init, view)
    })
    .chrome(window_chrome());
    let handle = app.handle();
    let shared = handle.clone();
    handle.update(move |s, _| s.handle = Some(shared));
    app.run();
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

const SAMPLE_JWT: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";

fn scene_dark_hash(s: &mut App) {
    s.theme_override = Some(true);
    s.select_tool(devtools_core::ids::HASH);
    s.batch.input.replace_text("hello world");
    s.batch.refresh();
}

fn scene_dark_jwt(s: &mut App) {
    s.theme_override = Some(true);
    s.select_tool(devtools_core::ids::JWT);
    s.inspector.primary.replace_text(SAMPLE_JWT);
    s.inspector.refresh();
}

fn scene_dark_uuid(s: &mut App) {
    s.theme_override = Some(true);
    s.select_tool(devtools_core::ids::UUID);
    s.generate.qty = 5;
    s.generate.generate();
}

fn scene_dark_diff(s: &mut App) {
    s.theme_override = Some(true);
    s.select_tool(devtools_core::ids::DIFF);
    s.inspector.primary.replace_text("alpha\nbeta\ngamma\n");
    s.inspector
        .secondary
        .replace_text("alpha\nbeta-prime\ngamma\ndelta\n");
    s.inspector.refresh();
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
    ("dark-hash", scene_dark_hash),
    ("dark-jwt", scene_dark_jwt),
    ("dark-uuid", scene_dark_uuid),
    ("dark-diff", scene_dark_diff),
];
