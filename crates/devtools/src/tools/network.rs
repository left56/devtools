//! Explicit network tools. Opening a tool never contacts the network.

use devtools_core::ids;
use devtools_tools::dns_lookup::{self, CompareResult, RecordKind};
use devtools_tools::http_request::{self, Method};
use devtools_tools::{ip_location, network_info, page_fetch, speed_test, whois_tool};
use rune::{El, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text};
use rune_kit::Kit;

use crate::app::App;
use crate::theme::Theme;
use crate::widgets;

const METHODS: [Method; 6] = [
    Method::Get,
    Method::Post,
    Method::Put,
    Method::Delete,
    Method::Patch,
    Method::Head,
];

pub enum NetworkResult {
    Idle,
    Rows(Vec<(String, String)>),
}

pub struct NetworkState {
    pub tool_id: &'static str,
    pub method: Method,
    pub primary: TextEdit,
    pub headers: TextEdit,
    pub body: TextEdit,
    pub result: NetworkResult,
    pub status: String,
    pub ok: bool,
    pub dns_kind: RecordKind,
    pub custom_server: TextEdit,
    pub dns_compare: Option<CompareResult>,
}

impl NetworkState {
    pub fn new() -> Self {
        Self {
            tool_id: ids::HTTP_REQUEST,
            method: Method::Get,
            primary: TextEdit::new(""),
            headers: TextEdit::new(""),
            body: TextEdit::new(""),
            result: NetworkResult::Idle,
            status: "打开工具不会联网 · 点击运行".into(),
            ok: true,
            dns_kind: RecordKind::Address,
            custom_server: TextEdit::new(""),
            dns_compare: None,
        }
    }

    pub fn bind(&mut self, tool_id: &'static str) {
        if self.tool_id != tool_id {
            self.tool_id = tool_id;
            self.result = NetworkResult::Idle;
            self.status = "打开工具不会联网 · 点击运行".into();
            self.ok = true;
            self.dns_compare = None;
        }
    }

    pub fn clear(&mut self) {
        self.primary.replace_text("");
        self.headers.replace_text("");
        self.body.replace_text("");
        self.result = NetworkResult::Idle;
        self.status = "打开工具不会联网 · 点击运行".into();
        self.ok = true;
        self.dns_compare = None;
    }

    pub fn run(&mut self) {
        let primary = self.primary.text.clone();
        let headers = self.headers.text.clone();
        let body = self.body.text.clone();
        let result = match self.tool_id {
            ids::HTTP_REQUEST => {
                match http_request::prepare(self.method, &primary, &headers, &body) {
                    Ok(prepared) => http_request::execute(&prepared)
                        .map(|resp| {
                            let mut rows = vec![
                                ("URL".into(), resp.url),
                                (
                                    "状态".into(),
                                    format!("{} {}", resp.status, resp.status_text),
                                ),
                            ];
                            for (name, value) in resp.headers {
                                rows.push((name, value));
                            }
                            rows.push(("Body".into(), resp.body));
                            rows
                        })
                        .map_err(|e| e.to_string()),
                    Err(err) => Err(err.to_string()),
                }
            }
            ids::DNS_LOOKUP => {
                match dns_lookup::compare(&primary, self.dns_kind, &self.custom_server.text) {
                    Ok(cmp) => {
                        self.dns_compare = Some(cmp.clone());
                        let mut rows = vec![
                            ("名称".into(), cmp.name.clone()),
                            ("类型".into(), cmp.kind.label().to_string()),
                            ("系统配置".into(), cmp.system.source.clone()),
                        ];
                        if !cmp.system.nameservers.is_empty() {
                            rows.push(("系统 DNS".into(), cmp.system.nameservers.join(", ")));
                        }
                        if cmp.mismatch {
                            rows.push(("对比".into(), "各路径结果不一致".into()));
                        }
                        for note in &cmp.notes {
                            rows.push(("说明".into(), note.clone()));
                        }
                        for method in &cmp.results {
                            if let Some(err) = &method.error {
                                rows.push((
                                    method.method.clone(),
                                    format!("失败（{} ms）：{err}", method.latency_ms),
                                ));
                            } else {
                                let answers = method
                                    .answers
                                    .iter()
                                    .map(|(k, v)| format!("{k} {v}"))
                                    .collect::<Vec<_>>()
                                    .join(" · ");
                                rows.push((
                                    method.method.clone(),
                                    format!("{answers}  ({} ms)", method.latency_ms),
                                ));
                            }
                        }
                        Ok(rows)
                    }
                    Err(e) => {
                        self.dns_compare = None;
                        Err(e.to_string())
                    }
                }
            }
            ids::IP_LOCATION => ip_location::lookup(&primary),
            ids::NETWORK_INFO => network_info::collect(true),
            ids::SPEED_TEST => speed_test::run(),
            ids::WHOIS => whois_tool::lookup(&primary),
            ids::PAGE_FETCH => page_fetch::fetch(&primary),
            _ => Err("未知联网工具".into()),
        };
        match result {
            Ok(rows) => {
                self.result = NetworkResult::Rows(rows);
                self.status = "已更新结果".into();
                self.ok = true;
            }
            Err(err) => {
                self.result = NetworkResult::Idle;
                self.status = err;
                self.ok = false;
            }
        }
    }
}

fn needs_primary(id: &str) -> bool {
    !matches!(id, ids::NETWORK_INFO | ids::SPEED_TEST)
}

fn placeholder(id: &str) -> &'static str {
    match id {
        ids::HTTP_REQUEST => "https://…",
        ids::DNS_LOOKUP => "主机名，例如 example.com",
        ids::IP_LOCATION => "IP 地址",
        ids::WHOIS => "域名或 IP",
        ids::PAGE_FETCH => "https://…",
        _ => "",
    }
}

pub fn view(s: &App, theme: &Theme, k: &Kit) -> El {
    if s.network.tool_id == ids::DNS_LOOKUP {
        return dns_view(s, theme, k);
    }
    let id = s.network.tool_id;
    let mut options = Vec::new();
    if id == ids::HTTP_REQUEST {
        options.push(widgets::cluster(
            theme,
            k,
            METHODS.iter().map(|method| {
                let method = *method;
                widgets::chip(
                    theme,
                    k,
                    method.as_str(),
                    s.network.method == method,
                    move |s: &mut App| s.network.method = method,
                )
            }),
        ));
    }
    options.push(widgets::primary_button(k, "运行", |s: &mut App| {
        s.network.run();
    }));
    let paste = widgets::ghost_button_tx(
        k,
        "粘贴",
        widgets::clipboard_into(widgets::PasteTarget::Network),
    );
    let clear = widgets::ghost_button(k, "清空", |s: &mut App| s.network.clear());

    let mut input = col().w_full().gap(8.0).min_h(0.0);
    if needs_primary(id) {
        input = input.child(widgets::text_field(
            k,
            &s.network.primary,
            placeholder(id),
            |s: &mut App| &mut s.network.primary,
            |_, _| {},
        ));
    }
    if id == ids::HTTP_REQUEST {
        input = input.child(
            widgets::split_workbench(
                widgets::io_pane(
                    theme,
                    k,
                    "请求头",
                    None,
                    widgets::editor_area(
                        k,
                        &s.network.headers,
                        "Header: value",
                        6,
                        |s: &mut App| &mut s.network.headers,
                        |_, _| {},
                    ),
                ),
                widgets::io_pane(
                    theme,
                    k,
                    "Body",
                    None,
                    widgets::editor_area(
                        k,
                        &s.network.body,
                        "请求体（可选）",
                        6,
                        |s: &mut App| &mut s.network.body,
                        |_, _| {},
                    ),
                ),
            )
            .grow(1.0),
        );
    }

    let rows = match &s.network.result {
        NetworkResult::Rows(rows) => rows
            .iter()
            .map(|(l, v)| (l.clone(), v.clone()))
            .collect::<Vec<_>>(),
        NetworkResult::Idle => Vec::new(),
    };
    let results = result_rows(theme, k, &rows);

    let body = if id == ids::HTTP_REQUEST {
        col()
            .w_full()
            .h_full()
            .gap(8.0)
            .min_h(0.0)
            .child(input.grow(1.0))
            .child(results.grow(1.0))
    } else if needs_primary(id) {
        col()
            .w_full()
            .h_full()
            .gap(8.0)
            .min_h(0.0)
            .child(input)
            .child(results.grow(1.0))
    } else {
        results
    };

    widgets::tool_page(
        theme,
        k,
        widgets::toolbar_bar(options, [paste, clear]),
        body,
    )
}

fn dns_view(s: &App, theme: &Theme, k: &Kit) -> El {
    let kinds = widgets::cluster(
        theme,
        k,
        RecordKind::ALL.iter().map(|kind| {
            let kind = *kind;
            widgets::chip(
                theme,
                k,
                kind.label(),
                s.network.dns_kind == kind,
                move |s: &mut App| s.network.dns_kind = kind,
            )
        }),
    );
    let run = widgets::primary_button(k, "运行对比", |s: &mut App| s.network.run());
    let paste = widgets::ghost_button_tx(
        k,
        "粘贴",
        widgets::clipboard_into(widgets::PasteTarget::Network),
    );
    let clear = widgets::ghost_button(k, "清空", |s: &mut App| s.network.clear());

    let host = widgets::text_field(
        k,
        &s.network.primary,
        "主机名，例如 example.com（也可粘贴 URL）",
        |s: &mut App| &mut s.network.primary,
        |_, _| {},
    );
    let server = widgets::text_field(
        k,
        &s.network.custom_server,
        "可选：额外 DNS 服务器，例如 1.1.1.1 或 8.8.8.8:53",
        |s: &mut App| &mut s.network.custom_server,
        |_, _| {},
    );

    let hint = widgets::label(
        "对比本机系统解析器（大多数应用使用）、系统配置的 DNS、公共 UDP DNS 与 DoH。用于排查「nslookup 有结果但网页打不开」。打开工具不会联网。",
        TextStyle::new(12.0, 400.0),
        theme.muted,
    )
    .w_full()
    .wrap();

    let body = col()
        .w_full()
        .h_full()
        .gap(8.0)
        .min_h(0.0)
        .child(hint)
        .child(host)
        .child(server)
        .child(dns_results(s, theme, k).grow(1.0).min_h(0.0));

    widgets::tool_page(
        theme,
        k,
        widgets::toolbar_bar([kinds, run], [paste, clear]),
        body,
    )
}

fn dns_results(s: &App, theme: &Theme, k: &Kit) -> El {
    let cmp = s.network.dns_compare.as_ref();
    let mut rows: Vec<(String, String)> = Vec::new();
    if let Some(cmp) = cmp {
        rows.push(("系统配置".into(), cmp.system.source.clone()));
        if !cmp.system.nameservers.is_empty() {
            rows.push(("系统 DNS".into(), cmp.system.nameservers.join(", ")));
        }
        if !cmp.system.search.is_empty() {
            rows.push(("search".into(), cmp.system.search.join(" ")));
        }
        for note in &cmp.notes {
            rows.push(("说明".into(), note.clone()));
        }
        rows.push((
            "对比".into(),
            if cmp.mismatch {
                "各路径结果不一致".into()
            } else {
                "已比较路径结果一致（失败的路径不计入）".into()
            },
        ));
        for method in &cmp.results {
            if let Some(err) = &method.error {
                rows.push((
                    method.method.clone(),
                    format!("失败（{} ms）：{err}", method.latency_ms),
                ));
            } else {
                let answers = method
                    .answers
                    .iter()
                    .map(|(kind, data)| format!("{kind} {data}"))
                    .collect::<Vec<_>>()
                    .join(" · ");
                rows.push((
                    method.method.clone(),
                    format!("{answers}  ({} ms)", method.latency_ms),
                ));
            }
        }
    }
    result_rows(theme, k, &rows)
}

fn result_rows(theme: &Theme, k: &Kit, rows: &[(String, String)]) -> El {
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
                row()
                    .key(format!("net-{i}-{label}"))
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
