//! Dedicated generators: UUID, ULID, Token, Lorem.

use devtools_core::ids;
use devtools_tools::lorem;
use devtools_tools::quantity;
use devtools_tools::token_gen::{self, Alphabet};
use devtools_tools::ulid_tool;
use devtools_tools::uuid_tool::{self, NameParams, NamespaceKind, Version};
use rune::{El, TextEdit, Tx};
use rune_kit::{Kit, TextInput};

use crate::app::App;
use crate::theme::Theme;
use crate::widgets;

pub struct GenerateState {
    pub tool_id: &'static str,
    pub qty: usize,
    pub uuid_version: Version,
    pub namespace: NamespaceKind,
    pub custom_ns: TextEdit,
    pub name: TextEdit,
    pub token_len: usize,
    pub alphabet: Alphabet,
    pub lorem_paragraphs: usize,
    pub output: TextEdit,
    pub status: String,
    pub ok: bool,
}

impl GenerateState {
    pub fn new() -> Self {
        Self {
            tool_id: ids::UUID,
            qty: 1,
            uuid_version: Version::V4,
            namespace: NamespaceKind::Dns,
            custom_ns: TextEdit::new(""),
            name: TextEdit::new(""),
            token_len: 32,
            alphabet: Alphabet::Alphanumeric,
            lorem_paragraphs: 1,
            output: TextEdit::new(""),
            status: "点击生成".into(),
            ok: true,
        }
    }

    pub fn bind(&mut self, tool_id: &'static str) {
        self.tool_id = tool_id;
    }

    pub fn generate(&mut self) {
        let result = match self.tool_id {
            ids::UUID => {
                let params = if self.uuid_version.needs_name() {
                    Some(NameParams {
                        namespace: self.namespace,
                        custom_namespace: self.custom_ns.text.clone(),
                        name: self.name.text.clone(),
                    })
                } else {
                    None
                };
                uuid_tool::generate_many(self.uuid_version, self.qty, params.as_ref())
            }
            ids::ULID => Ok(ulid_tool::generate_many(self.qty)),
            ids::TOKEN => Ok(token_gen::generate_many(
                self.token_len,
                self.alphabet,
                self.qty,
            )),
            ids::LOREM => Ok(lorem::generate_many(self.lorem_paragraphs, self.qty)),
            _ => Err("未知生成工具".into()),
        };
        match result {
            Ok(text) => {
                self.output.replace_text(text);
                self.status = "已生成".into();
                self.ok = true;
            }
            Err(err) => {
                self.status = err;
                self.ok = false;
            }
        }
    }

    pub fn clear(&mut self) {
        self.output.replace_text("");
        self.status = "点击生成".into();
        self.ok = true;
    }
}

pub fn view(s: &App, theme: &Theme, k: &Kit) -> El {
    let mut options = Vec::new();
    match s.generate.tool_id {
        ids::UUID => {
            options.push(widgets::cluster(
                theme,
                k,
                Version::ALL.iter().map(|ver| {
                    let ver = *ver;
                    widgets::chip(
                        theme,
                        k,
                        ver.label(),
                        s.generate.uuid_version == ver,
                        move |s: &mut App| s.generate.uuid_version = ver,
                    )
                }),
            ));
            if s.generate.uuid_version.needs_name() {
                options.push(widgets::cluster(
                    theme,
                    k,
                    NamespaceKind::ALL.iter().map(|ns| {
                        let ns = *ns;
                        widgets::chip(
                            theme,
                            k,
                            ns.label(),
                            s.generate.namespace == ns,
                            move |s: &mut App| s.generate.namespace = ns,
                        )
                    }),
                ));
                if s.generate.namespace == NamespaceKind::Custom {
                    options.push(
                        TextInput::new(&s.generate.custom_ns)
                            .placeholder("自定义命名空间 UUID")
                            .width(Some(220.0))
                            .on_edit(|s: &mut App| &mut s.generate.custom_ns)
                            .build(k),
                    );
                }
                options.push(
                    TextInput::new(&s.generate.name)
                        .placeholder("名称")
                        .width(Some(180.0))
                        .on_edit(|s: &mut App| &mut s.generate.name)
                        .build(k),
                );
            }
        }
        ids::TOKEN => {
            options.push(widgets::cluster(
                theme,
                k,
                [16usize, 24, 32, 48, 64].iter().map(|n| {
                    let n = *n;
                    widgets::chip(
                        theme,
                        k,
                        format!("{n}"),
                        s.generate.token_len == n,
                        move |s: &mut App| s.generate.token_len = n,
                    )
                }),
            ));
            options.push(widgets::cluster(
                theme,
                k,
                Alphabet::ALL.iter().map(|alpha| {
                    let alpha = *alpha;
                    widgets::chip(
                        theme,
                        k,
                        alpha.label(),
                        s.generate.alphabet == alpha,
                        move |s: &mut App| s.generate.alphabet = alpha,
                    )
                }),
            ));
        }
        ids::LOREM => options.push(widgets::cluster(
            theme,
            k,
            [1usize, 2, 3, 5].iter().map(|n| {
                let n = *n;
                widgets::chip(
                    theme,
                    k,
                    format!("{n} 段"),
                    s.generate.lorem_paragraphs == n,
                    move |s: &mut App| s.generate.lorem_paragraphs = n,
                )
            }),
        )),
        _ => {}
    }
    options.push(widgets::cluster(
        theme,
        k,
        quantity::CHOICES.iter().map(|n| {
            let n = *n;
            widgets::chip(
                theme,
                k,
                format!("{n}"),
                s.generate.qty == n,
                move |s: &mut App| s.generate.qty = n,
            )
        }),
    ));
    options.push(widgets::primary_button(k, "生成", |s: &mut App| {
        s.generate.generate();
    }));

    let clear = widgets::ghost_button(k, "清空", |s: &mut App| s.generate.clear());
    let copy = widgets::copy_icon_button(k, |s: &mut App, tx: &mut Tx| {
        tx.copy(s.generate.output.text.clone());
        s.notice = "已复制（保留换行）".into();
    });

    widgets::tool_page(
        theme,
        k,
        widgets::toolbar_bar(options, [clear]),
        widgets::io_pane(
            theme,
            k,
            "结果",
            Some(copy),
            widgets::well(theme, k, widgets::output_editor(k, &s.generate.output, 16)),
        ),
    )
}
