use devtools_tools::color_tool;
use rune::{El, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text};
use rune_kit::{ColorPicker, Hsv, Kit};

use crate::app::App;
use crate::theme::Theme;
use crate::widgets::{self, StatusKind};

const DEFAULT_HEX: &str = "#6B93E8";
const RESULT_LABELS: &[&str] = &["HEX", "hex", "RGB", "HSL", "HSV", "CMYK", "互补"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ColorFormat {
    Hex,
    Rgb,
    Hsl,
}

impl ColorFormat {
    const ALL: [Self; 3] = [Self::Hex, Self::Rgb, Self::Hsl];
    fn label(self) -> &'static str {
        match self {
            Self::Hex => "HEX",
            Self::Rgb => "RGB",
            Self::Hsl => "HSL",
        }
    }
}

pub struct ColorState {
    pub hsv: Hsv,
    pub hex: TextEdit,
    pub format: ColorFormat,
    pub rows: Vec<(&'static str, String)>,
    pub error: Option<String>,
}

impl ColorState {
    pub fn new() -> Self {
        let hsv = Hsv::from_hex(DEFAULT_HEX).unwrap_or(Hsv {
            h: 220.0,
            s: 0.6,
            v: 0.9,
        });
        let mut this = Self {
            hsv,
            hex: TextEdit::new(hsv.hex()),
            format: ColorFormat::Hex,
            rows: Vec::new(),
            error: None,
        };
        this.refresh();
        this
    }

    pub fn refresh(&mut self) {
        match color_tool::convert_all(&self.hsv.hex()) {
            Ok(rows) => {
                self.rows = rows;
                self.error = None;
                self.write_field();
            }
            Err(err) => self.error = Some(err),
        }
    }

    pub fn set_hsv(&mut self, hsv: Hsv) {
        self.hsv = hsv;
        self.refresh();
    }

    pub fn set_format(&mut self, format: ColorFormat) {
        self.format = format;
        self.write_field();
    }

    fn write_field(&mut self) {
        let value = self.field_value();
        self.hex.replace_text(value);
    }

    fn field_value(&self) -> String {
        let wanted = match self.format {
            ColorFormat::Hex => "HEX",
            ColorFormat::Rgb => "RGB",
            ColorFormat::Hsl => "HSL",
        };
        self.rows
            .iter()
            .find(|(label, _)| *label == wanted)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| self.hsv.hex())
    }

    pub fn sync_from_hex(&mut self) {
        let raw = self.hex.text.clone();
        if let Some(hsv) = Hsv::from_hex(&raw) {
            self.hsv = hsv;
            self.refresh();
        } else if let Ok(rgb) = color_tool::parse_color(&raw) {
            let hex = color_tool::to_hex(rgb);
            if let Some(hsv) = Hsv::from_hex(&hex) {
                self.set_hsv(hsv);
            }
        } else if !raw.trim().is_empty() {
            self.error = Some("无法识别该颜色".into());
        }
    }
}

pub fn view(s: &App, theme: &Theme, k: &Kit) -> El {
    let swatches = color_tool::hue_wheel(12, 0.75, 0.55)
        .into_iter()
        .filter_map(|hex| Hsv::from_hex(&hex))
        .collect::<Vec<_>>();

    let picker = ColorPicker::new(s.color.hsv)
        .size(240.0, 132.0)
        .on_change(|s: &mut App, hsv, _tx| s.color.set_hsv(hsv))
        .build(k);

    let live = el()
        .key("color-swatch")
        .size(28.0, 28.0)
        .radius(6.0)
        .fill(s.color.hsv.to_color())
        .border(1.0, theme.border)
        .role("img")
        .label(format!("预览 {}", s.color.hsv.hex()));

    let field = rune_kit::TextInput::new(&s.color.hex)
        .placeholder("#hex / rgb() / hsl()")
        .width(None)
        .on_edit(|s: &mut App| &mut s.color.hex)
        .on_change(|s: &mut App, _| s.color.sync_from_hex())
        .on_submit(|s: &mut App, _| s.color.sync_from_hex())
        .build(k);

    let format_switch = widgets::cluster(
        theme,
        k,
        ColorFormat::ALL.iter().map(|fmt| {
            let fmt = *fmt;
            widgets::chip(
                theme,
                k,
                fmt.label(),
                s.color.format == fmt,
                move |s: &mut App| s.color.set_format(fmt),
            )
        }),
    );

    let value_row = row()
        .w_full()
        .center_y()
        .gap(10.0)
        .child(live)
        .child(field.grow(1.0).min_w(0.0))
        .child(format_switch)
        .child(widgets::ghost_button_tx(
            k,
            "粘贴",
            widgets::clipboard_into(widgets::PasteTarget::Color),
        ));

    let mut swatch_row = row().key("color-presets").gap(6.0).center_y();
    for (i, hsv) in swatches.into_iter().enumerate() {
        let selected = hsv.hex().eq_ignore_ascii_case(&s.color.hsv.hex());
        swatch_row = swatch_row.child(
            el().key(format!("swatch-{i}"))
                .role("button")
                .label(hsv.hex())
                .size(18.0, 18.0)
                .radius(4.0)
                .fill(hsv.to_color())
                .border(
                    if selected { 2.0 } else { 1.0 },
                    if selected { theme.text } else { theme.border },
                )
                .cursor(rune::Cursor::Pointer)
                .on_press(move |s: &mut App| s.color.set_hsv(hsv)),
        );
    }

    let mut values = col().key("color-rows").w_full().gap(0.0);
    for (i, (label, value)) in s.color.rows.iter().enumerate() {
        if !RESULT_LABELS.contains(label) {
            continue;
        }
        let copy_value = value.clone();
        values = values.child(
            row()
                .key(format!("row-{i}"))
                .w_full()
                .h(32.0)
                .px(4.0)
                .gap(12.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border_subtle)
                .child(
                    row().w(64.0).justify_end().child(
                        text(*label)
                            .font(TextStyle::new(12.0, 500.0))
                            .color(theme.muted),
                    ),
                )
                .child(
                    text(value.clone())
                        .font(TextStyle::new(13.0, 400.0).mono())
                        .color(theme.text)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(widgets::copy_icon_button(
                    k,
                    move |s: &mut App, tx: &mut Tx| {
                        tx.copy(copy_value.clone());
                        s.notice = "已复制".into();
                    },
                )),
        );
    }

    let status = if let Some(err) = &s.color.error {
        widgets::status_pill(theme, k, err.clone(), StatusKind::Error)
    } else {
        widgets::status_pill(theme, k, "实时预览", StatusKind::Success)
    };

    let results = col()
        .key("values-scroll")
        .grow(1.0)
        .min_w(280.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(values);

    let body = col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .gap(24.0)
                .flex_wrap()
                .items_start()
                .child(col().gap(10.0).child(picker).child(swatch_row))
                .child(results),
        )
        .child(value_row);

    widgets::tool_page(
        theme,
        k,
        "Color Inspector",
        "拖动色盘或输入 #hex / rgb() / hsl()，同步预览并复制各格式。",
        status,
        row().w_full(),
        body,
    )
}
