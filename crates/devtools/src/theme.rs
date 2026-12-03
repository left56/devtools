//! Surfaces stay to two or three layers: app background, raised sidebar/card, inset editor well.

use rune::Color;
use rune_kit::{Kit, PaletteSeed};

/// Hex strings for the reserved charcoal (not pure black) palette.
#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: Color,
    pub sidebar: Color,
    #[allow(dead_code)]
    pub panel: Color,
    pub well: Color,
    pub border: Color,
    pub border_subtle: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub accent: Color,
    #[allow(dead_code)]
    pub accent_muted: Color,
    #[allow(dead_code)]
    pub accent_fg: Color,
    #[allow(dead_code)]
    pub success: Color,
    #[allow(dead_code)]
    pub success_bg: Color,
    pub warning: Color,
    #[allow(dead_code)]
    pub warning_bg: Color,
    pub error: Color,
    #[allow(dead_code)]
    pub error_bg: Color,
    pub selected: Color,
    pub syn_key: Color,
    pub syn_string: Color,
    pub syn_number: Color,
    pub syn_bool: Color,
    pub syn_punct: Color,
    #[allow(dead_code)]
    pub is_dark: bool,
}

fn hx(s: &str) -> Color {
    rune::color::hex(s).unwrap_or(Color::BLACK)
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            bg: hx("#111318"),
            sidebar: hx("#181a21"),
            panel: hx("#1c1e26"),
            well: hx("#0e1014"),
            border: hx("#2a2d36"),
            border_subtle: hx("#22242c"),
            text: hx("#e6e8ee"),
            muted: hx("#8b90a0"),
            faint: hx("#5c6170"),
            accent: hx("#6b93e8"),
            accent_muted: hx("#2a3348"),
            accent_fg: hx("#0c1018"),
            success: hx("#6fbf8f"),
            success_bg: hx("#16241c"),
            warning: hx("#d4b06a"),
            warning_bg: hx("#241e14"),
            error: hx("#e09090"),
            error_bg: hx("#261818"),
            selected: hx("#24262e"),
            syn_key: hx("#9aa3b5"),
            syn_string: hx("#8fbf7a"),
            syn_number: hx("#e0b36a"),
            syn_bool: hx("#c3a6ff"),
            syn_punct: hx("#6a7080"),
            is_dark: true,
        }
    }

    pub fn light() -> Self {
        Self {
            bg: hx("#f2f3f6"),
            sidebar: hx("#eaecf1"),
            panel: hx("#ffffff"),
            well: hx("#f6f7f9"),
            border: hx("#d4d7e0"),
            border_subtle: hx("#e3e5eb"),
            text: hx("#16181d"),
            muted: hx("#5c6170"),
            faint: hx("#8b90a0"),
            accent: hx("#3568d4"),
            accent_muted: hx("#c5d4f0"),
            accent_fg: hx("#ffffff"),
            success: hx("#157a3c"),
            success_bg: hx("#e3f6ea"),
            warning: hx("#9a6b10"),
            warning_bg: hx("#fbf0d4"),
            error: hx("#b42318"),
            error_bg: hx("#fce8e6"),
            selected: hx("#e4e6ec"),
            syn_key: hx("#5c6170"),
            syn_string: hx("#157a3c"),
            syn_number: hx("#9a6b10"),
            syn_bool: hx("#5b3cc4"),
            syn_punct: hx("#8b90a0"),
            is_dark: false,
        }
    }

    pub fn pick(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }

    /// `DEVTOOLS_FORCE_THEME=light|dark` overrides system appearance.
    /// Scene overrides (for `--snap`) are applied by the app before this is called.
    pub fn force_from_env() -> Option<bool> {
        match std::env::var("DEVTOOLS_FORCE_THEME").ok().as_deref() {
            Some("light") => Some(false),
            Some("dark") => Some(true),
            _ => None,
        }
    }
}

/// Semantic kit derived from the reserved palette, with compact radii.
pub fn kit(dark: bool) -> (Theme, Kit) {
    let theme = Theme::pick(dark);
    let mut k = Kit::from_palette(PaletteSeed {
        bg: theme.bg,
        fg: theme.text,
        accent: theme.accent,
    });
    k.radius.sm = 6.0;
    k.radius.md = 7.0;
    k.radius.lg = 8.0;
    (theme, k)
}
