//! Offline GeoIP / GeoSite workbench.

use std::path::PathBuf;

use devtools_core::ids;
use devtools_tools::geo_check::{self, BUILTIN_MIRRORS, DEFAULT_DATA_DIR, GeoDatabase, GeoSource};
use rune::{El, ScrollSpec, TextEdit, TextStyle, Tx, col, el, text};
use rune_kit::Kit;
use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::theme::Theme;
use crate::widgets;

const SETTINGS_FILE: &str = "geo-settings.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct GeoSettings {
    #[serde(default)]
    data_dir: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    mirror: String,
}

pub struct GeoState {
    pub query: TextEdit,
    pub path: TextEdit,
    pub source: GeoSource,
    pub mirror: String,
    pub custom_mirror: TextEdit,
    pub status: String,
    pub ok: bool,
    pub rows: Vec<(String, String)>,
    db: Option<GeoDatabase>,
    db_dir: Option<PathBuf>,
    db_error: Option<String>,
}

impl GeoState {
    pub fn new() -> Self {
        let settings = load_settings();
        let path = if settings.data_dir.trim().is_empty() {
            DEFAULT_DATA_DIR.to_string()
        } else {
            settings.data_dir
        };
        let source = GeoSource::from_id(&settings.source).unwrap_or(GeoSource::Loyalsoldier);
        let mirror = settings.mirror;
        let mut this = Self {
            query: TextEdit::new(""),
            path: TextEdit::new(path),
            source,
            mirror,
            custom_mirror: TextEdit::new(""),
            status: "打开工具不会联网 · 匹配在本地进行".into(),
            ok: true,
            rows: Vec::new(),
            db: None,
            db_dir: None,
            db_error: None,
        };
        if !BUILTIN_MIRRORS
            .iter()
            .any(|(p, _)| *p == this.mirror.as_str())
            && !this.mirror.is_empty()
        {
            this.custom_mirror.replace_text(&this.mirror);
        }
        this.reload_db();
        this
    }

    pub fn data_dir(&self) -> PathBuf {
        geo_check::expand_path(&self.path.text)
    }

    pub fn active_mirror(&self) -> String {
        if self.mirror == "custom" {
            self.custom_mirror.text.trim().to_string()
        } else {
            self.mirror.clone()
        }
    }

    pub fn persist(&self) {
        let settings = GeoSettings {
            data_dir: self.path.text.trim().to_string(),
            source: self.source.id().to_string(),
            mirror: if self.mirror == "custom" {
                self.custom_mirror.text.trim().to_string()
            } else {
                self.mirror.clone()
            },
        };
        if let Err(err) = save_settings(&settings) {
            eprintln!("devtools: failed to save geo settings: {err}");
        }
    }

    pub fn reload_db(&mut self) {
        let dir = self.data_dir();
        match geo_check::load_database(&dir) {
            Ok(db) => {
                self.db_error = None;
                self.db_dir = Some(dir.clone());
                self.db = Some(db);
                self.status = format!("已加载 {}", dir.display());
                self.ok = true;
            }
            Err(err) => {
                self.db = None;
                self.db_dir = Some(dir);
                self.db_error = Some(err.clone());
                self.status = err;
                self.ok = false;
            }
        }
        self.rows = geo_check::file_status(&self.data_dir())
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        if let Some(err) = &self.db_error {
            self.rows.push(("提示".into(), err.clone()));
        }
    }

    pub fn lookup(&mut self) {
        if self.db.is_none() {
            self.reload_db();
        }
        let Some(db) = self.db.as_ref() else {
            self.ok = false;
            self.status = self
                .db_error
                .clone()
                .unwrap_or_else(|| "尚未加载数据文件".into());
            return;
        };
        match geo_check::lookup(db, &self.query.text) {
            Ok(result) => {
                self.rows = result
                    .to_rows()
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), v))
                    .collect();
                self.status = if result.hits.is_empty() {
                    "未匹配到任何地区或分类".into()
                } else {
                    format!("匹配 {} 项", result.hits.len())
                };
                self.ok = true;
            }
            Err(err) => {
                self.status = err;
                self.ok = false;
            }
        }
    }

    pub fn sync(&mut self) {
        let dir = self.data_dir();
        let mirror = self.active_mirror();
        match geo_check::sync_files(&dir, self.source, &mirror) {
            Ok(msg) => {
                self.status = msg;
                self.ok = true;
                self.reload_db();
            }
            Err(err) => {
                self.status = err;
                self.ok = false;
            }
        }
    }

    pub fn clear(&mut self) {
        self.query.replace_text("");
        self.status = "打开工具不会联网 · 匹配在本地进行".into();
        self.ok = true;
        self.reload_db();
    }
}

fn settings_path() -> PathBuf {
    geo_check::default_data_dir().join(SETTINGS_FILE)
}

fn load_settings() -> GeoSettings {
    let path = settings_path();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(GeoSettings {
            data_dir: DEFAULT_DATA_DIR.to_string(),
            source: GeoSource::Loyalsoldier.id().to_string(),
            mirror: "https://gh-proxy.org".into(),
        })
}

fn save_settings(settings: &GeoSettings) -> Result<(), String> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

pub fn view(s: &App, theme: &Theme, k: &Kit) -> El {
    let sources = widgets::cluster(
        theme,
        k,
        GeoSource::ALL.iter().map(|src| {
            let src = *src;
            widgets::chip(
                theme,
                k,
                src.label(),
                s.geo.source == src,
                move |s: &mut App| {
                    s.geo.source = src;
                    s.geo.persist();
                },
            )
        }),
    );

    let mut mirrors: Vec<El> = BUILTIN_MIRRORS
        .iter()
        .map(|(prefix, label)| {
            let prefix = (*prefix).to_string();
            widgets::chip(
                theme,
                k,
                *label,
                s.geo.mirror == prefix,
                move |s: &mut App| {
                    s.geo.mirror = prefix.clone();
                    s.geo.persist();
                },
            )
        })
        .collect();
    mirrors.push(widgets::chip(
        theme,
        k,
        "自定义",
        s.geo.mirror == "custom",
        |s: &mut App| {
            s.geo.mirror = "custom".into();
            s.geo.persist();
        },
    ));
    let mirror_bar = widgets::cluster(theme, k, mirrors);

    let lookup = widgets::primary_button(k, "查询", |s: &mut App| s.geo.lookup());
    let sync = widgets::primary_button(k, "同步数据", |s: &mut App| s.geo.sync());
    let reload = widgets::ghost_button(k, "重新加载", |s: &mut App| s.geo.reload_db());
    let paste = widgets::ghost_button_tx(
        k,
        "粘贴",
        widgets::clipboard_into(widgets::PasteTarget::GeoQuery),
    );
    let clear = widgets::ghost_button(k, "清空", |s: &mut App| s.geo.clear());

    let hint = widgets::label(
        "离线查询 IP 或域名属于哪些 GeoIP / GeoSite 分类。数据不会打进安装包，请指定目录或从 GitHub 同步 Loyalsoldier / v2fly 的 .dat。打开工具不会联网。",
        TextStyle::new(12.0, 400.0),
        theme.muted,
    )
    .w_full()
    .wrap();

    let query = widgets::text_field(
        k,
        &s.geo.query,
        "IP 或域名，例如 1.1.1.1 / www.google.com",
        |s: &mut App| &mut s.geo.query,
        |_, _| {},
    );
    let path = widgets::text_field(
        k,
        &s.geo.path,
        "数据目录，默认 ~/.local/share/devtools",
        |s: &mut App| &mut s.geo.path,
        |s: &mut App, _| {
            s.geo.persist();
            s.geo.reload_db();
        },
    );

    let links = widgets::related_links(theme, k, &[(ids::IP_LOCATION, "IP Location")]);
    let mut fields = col()
        .w_full()
        .gap(8.0)
        .child(hint)
        .child(links)
        .child(query)
        .child(path);
    if s.geo.mirror == "custom" {
        fields = fields.child(widgets::text_field(
            k,
            &s.geo.custom_mirror,
            "自定义镜像前缀，例如 https://example-proxy.example",
            |s: &mut App| &mut s.geo.custom_mirror,
            |s: &mut App, _| s.geo.persist(),
        ));
    }
    fields = fields.child(
        widgets::label(
            format!(
                "将下载 {} 与 {}",
                s.geo.source.geoip_url(),
                s.geo.source.geosite_url()
            ),
            TextStyle::new(11.0, 400.0),
            theme.faint,
        )
        .w_full()
        .wrap(),
    );

    let results = result_list(theme, k, &s.geo.rows);
    let body = col()
        .w_full()
        .h_full()
        .gap(8.0)
        .min_h(0.0)
        .child(fields)
        .child(results.grow(1.0).min_h(0.0));

    widgets::tool_page(
        theme,
        k,
        widgets::toolbar_bar([sources, mirror_bar, lookup, sync, reload], [paste, clear]),
        body,
    )
}

fn result_list(theme: &Theme, k: &Kit, rows: &[(String, String)]) -> El {
    let copy_all = if rows.is_empty() {
        None
    } else {
        let joined = rows
            .iter()
            .map(|(l, v)| format!("{l}: {v}"))
            .collect::<Vec<_>>()
            .join("\n");
        Some(widgets::copy_icon_button(
            k,
            move |s: &mut App, tx: &mut Tx| {
                tx.copy(joined.clone());
                s.notice = "已复制（保留换行）".into();
            },
        ))
    };
    let body = if rows.is_empty() {
        text("结果会显示在这里")
            .font(TextStyle::new(12.0, 400.0))
            .color(theme.faint)
            .padding(10.0)
    } else {
        let mut list = col().w_full().gap(2.0).padding(6.0);
        for (i, (label, value)) in rows.iter().enumerate() {
            let copied = value.clone();
            list = list.child(
                rune::row()
                    .key(format!("geo-{i}-{label}"))
                    .w_full()
                    .gap(8.0)
                    .px(6.0)
                    .py(5.0)
                    .center_y()
                    .child(
                        text(label.clone())
                            .font(TextStyle::new(11.0, 500.0))
                            .color(theme.muted)
                            .w(120.0),
                    )
                    .child(
                        text(value.clone())
                            .font(TextStyle::new(12.0, 400.0).mono())
                            .color(theme.text)
                            .wrap()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(widgets::copy_icon_button(
                        k,
                        move |s: &mut App, tx: &mut Tx| {
                            tx.copy(copied.clone());
                            s.notice = "已复制（保留换行）".into();
                        },
                    )),
            );
        }
        el().w_full()
            .h_full()
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(list)
    };
    widgets::io_pane(theme, k, "结果", copy_all, body)
}
