//! Seed-color scheme generator with chip previews.

use devtools_tools::color_palettes::{self, DEFAULT_SEED, PaletteGroup};
use devtools_tools::color_tool;
use rune::{Color, Cursor, El, ScrollSpec, TextStyle, Tx, col, el, row, text};
use rune_kit::{ColorPicker, Hsv, Kit, TextInput};

use crate::app::App;
use crate::theme::Theme;
use crate::widgets;

pub struct PalettesState {
    pub hsv: Hsv,
}

impl PalettesState {
    pub fn new() -> Self {
        Self {
            hsv: hsv_from_seed(DEFAULT_SEED),
        }
    }

    pub fn sync_from_input(&mut self, input: &str) {
        let source = if input.trim().is_empty() {
            DEFAULT_SEED
        } else {
            input.trim()
        };
        if let Some(hsv) = Hsv::from_hex(source) {
            self.hsv = hsv;
        } else if let Ok(rgb) = color_tool::parse_color(source) {
            let hex = color_tool::to_hex(rgb);
            if let Some(hsv) = Hsv::from_hex(&hex) {
                self.hsv = hsv;
            }
        }
    }
}

fn hsv_from_seed(seed: &str) -> Hsv {
    Hsv::from_hex(seed).unwrap_or(Hsv {
        h: 220.0,
        s: 0.75,
        v: 0.8,
    })
}

pub fn view(s: &App, theme: &Theme, k: &Kit) -> El {
    let hint = widgets::label(
        "从种子色生成配色方案：互补、类似（±30°）、三元组与单色阶。点击色块复制 HEX。未输入时用示例种子 #3366CC。",
        TextStyle::new(12.0, 400.0),
        theme.muted,
    )
    .w_full()
    .wrap();

    let picker = ColorPicker::new(s.palettes.hsv)
        .size(240.0, 132.0)
        .on_change(|s: &mut App, hsv, _tx| {
            s.palettes.hsv = hsv;
            s.batch.input.replace_text(hsv.hex());
            s.batch.refresh();
        })
        .build(k);

    let field = TextInput::new(&s.batch.input)
        .placeholder("种子色，例如 #3366CC / rgb() / hsl()")
        .width(None)
        .on_edit(|s: &mut App| &mut s.batch.input)
        .on_change(|s: &mut App, _| {
            s.palettes.sync_from_input(&s.batch.input.text.clone());
            s.batch.refresh();
        })
        .on_submit(|s: &mut App, _| {
            s.palettes.sync_from_input(&s.batch.input.text.clone());
            s.batch.refresh();
        })
        .build(k);

    let paste = widgets::ghost_button_tx(
        k,
        "粘贴",
        widgets::clipboard_into(widgets::PasteTarget::Palettes),
    );
    let clear = widgets::ghost_button(k, "清空", |s: &mut App| {
        s.batch.clear();
        s.palettes.sync_from_input("");
    });

    let seed_row = row()
        .w_full()
        .center_y()
        .gap(10.0)
        .flex_wrap()
        .child(
            el().size(28.0, 28.0)
                .radius(6.0)
                .fill(s.palettes.hsv.to_color())
                .border(1.0, theme.border)
                .role("img")
                .label(format!("种子 {}", s.palettes.hsv.hex())),
        )
        .child(field.grow(1.0).min_w(0.0));

    let groups = match color_palettes::generate(&s.batch.input.text) {
        Ok((_seed, groups)) => scheme_body(theme, k, &groups),
        Err(err) => widgets::label(err, TextStyle::new(12.0, 400.0), theme.error)
            .padding(8.0)
            .wrap(),
    };

    let body = col()
        .w_full()
        .h_full()
        .gap(8.0)
        .min_h(0.0)
        .child(hint)
        .child(widgets::related_links(
            theme,
            k,
            &[
                (devtools_core::ids::COLOR, "Color Inspector"),
                (devtools_core::ids::TAILWIND_COLORS, "Tailwind Colors"),
            ],
        ))
        .child(
            row()
                .w_full()
                .gap(16.0)
                .items_start()
                .flex_wrap()
                .child(picker)
                .child(col().gap(8.0).grow(1.0).min_w(200.0).child(seed_row)),
        )
        .child(
            el().key("palette-groups")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(groups),
        );

    widgets::tool_page(theme, k, widgets::toolbar_bar([], [paste, clear]), body)
}

fn scheme_body(theme: &Theme, k: &Kit, groups: &[PaletteGroup]) -> El {
    let mut list = col().w_full().gap(14.0).padding(2.0);
    for group in groups {
        let mut chips = row()
            .key(format!("pg-{}", group.title))
            .w_full()
            .gap(10.0)
            .flex_wrap()
            .items_start();
        for color in &group.colors {
            chips = chips.child(color_chip(theme, k, color.label, &color.hex));
        }
        list = list
            .child(widgets::label(group.title, TextStyle::new(12.0, 500.0), theme.muted).w_full())
            .child(chips);
    }
    list
}

fn color_chip(theme: &Theme, k: &Kit, label: &str, hex: &str) -> El {
    let fill = rune::color::hex(hex).unwrap_or(Color::BLACK);
    let hex_owned = hex.to_string();
    let hex_copy = hex_owned.clone();
    let caption = format!("{label} {hex}");
    col()
        .key(format!("chip-{label}-{hex}"))
        .gap(4.0)
        .child(
            el().size(64.0, 64.0)
                .radius(8.0)
                .fill(fill)
                .border(1.0, theme.border)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(format!("复制 {caption}"))
                .on_press_tx({
                    let hex_copy = hex_copy.clone();
                    move |s: &mut App, tx: &mut Tx| {
                        tx.copy(hex_copy.clone());
                        s.notice = format!("已复制 {hex_copy}");
                    }
                }),
        )
        .child(
            text(label.to_string())
                .font(TextStyle::new(11.0, 500.0))
                .color(theme.muted),
        )
        .child(
            row()
                .gap(4.0)
                .center_y()
                .child(
                    text(hex_owned)
                        .font(TextStyle::new(11.0, 400.0).mono())
                        .color(theme.text),
                )
                .child(widgets::copy_icon_button(
                    k,
                    move |s: &mut App, tx: &mut Tx| {
                        tx.copy(hex_copy.clone());
                        s.notice = format!("已复制 {hex_copy}");
                    },
                )),
        )
}
