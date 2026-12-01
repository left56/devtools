use devtools_tools::color_tool;
use rune::{El, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text};
use rune_kit::{ColorPicker, Hsv, Kit};

use crate::app::App;
use crate::theme::Theme;
use crate::widgets::{self, StatusKind};

const DEFAULT_HEX: &str = "#6B93E8";

pub struct ColorState {
    pub hsv: Hsv,
    pub hex: TextEdit,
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
            }
            Err(err) => self.error = Some(err),
        }
    }

    pub fn set_hsv(&mut self, hsv: Hsv) {
        self.hsv = hsv;
        ColorPicker::sync_hex(&mut self.hex, hsv);
        self.refresh();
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
        .label("色盘")
        .size(280.0, 160.0)
        .swatches(swatches)
        .on_change(|s: &mut App, hsv, _tx| s.color.set_hsv(hsv))
        .hex_field(&s.color.hex, |s: &mut App| &mut s.color.hex)
        .build(k);

    let preview = el()
        .key("color-preview")
        .size(120.0, 120.0)
        .radius(k.radius.lg)
        .fill(s.color.hsv.to_color())
        .border(1.0, theme.border)
        .role("img")
        .label(format!("预览 {}", s.color.hsv.hex()));

    let mut values = col().key("color-rows").w_full().gap(6.0);
    for (i, (label, value)) in s.color.rows.iter().enumerate() {
        if *label == "预览" {
            continue;
        }
        let copy_value = value.clone();
        values = values.child(
            row()
                .key(format!("row-{i}"))
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(*label)
                        .font(TextStyle::new(12.0, 400.0))
                        .color(theme.muted)
                        .w(64.0),
                )
                .child(
                    text(value.clone())
                        .font(TextStyle::new(13.0, 400.0).mono())
                        .color(theme.text)
                        .grow(1.0),
                )
                .child(widgets::secondary_button(
                    k,
                    "复制",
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

    widgets::pane(
        theme,
        k,
        col()
            .w_full()
            .h_full()
            .gap(16.0)
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .center_y()
                    .child(
                        text("Color Inspector")
                            .font(TextStyle::new(18.0, 600.0))
                            .color(theme.text),
                    )
                    .child(status)
                    .child(el().grow(1.0))
                    .child(widgets::secondary_button(
                        k,
                        "粘贴",
                        widgets::clipboard_into(widgets::PasteTarget::Color),
                    )),
            )
            .child(
                text("拖动色盘或输入 #hex / rgb() / hsl()，右侧同步预览与各格式。")
                    .font(TextStyle::new(12.0, 400.0))
                    .color(theme.muted),
            )
            .child(
                row().w_full().gap(20.0).child(picker).child(
                    col().gap(8.0).child(preview).child(
                        text(s.color.hsv.hex())
                            .font(TextStyle::new(14.0, 600.0))
                            .color(theme.text),
                    ),
                ),
            )
            .child(
                col()
                    .key("values-scroll")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .child(values),
            ),
    )
}
