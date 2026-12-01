//! Surfaces rise: `bg` < `sidebar` ≈ page chrome < `panel` < `elevated`.
//!
//! Personality (Refactoring UI): **developer tools = casual + reserved**.
//! Cool neutrals, one muted blue accent, dense but ordered chrome.

use rune::Color;
use rune_kit::{Kit, PaletteSeed};

/// Hex strings for the reserved palette (same values as the former GPUI theme).
pub struct Theme {
    pub bg: Color,
    pub sidebar: Color,
    pub panel: Color,
    pub elevated: Color,
    pub border: Color,
    pub border_subtle: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub accent: Color,
    pub accent_muted: Color,
    #[allow(dead_code)]
    pub accent_fg: Color,
    pub success: Color,
    pub success_bg: Color,
    pub warning: Color,
    pub warning_bg: Color,
    pub error: Color,
    pub error_bg: Color,
    pub selected: Color,
    #[allow(dead_code)]
    pub is_dark: bool,
}

fn hx(s: &str) -> Color {
    rune::color::hex(s).unwrap_or(Color::BLACK)
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            bg: hx("#0f1218"),
            sidebar: hx("#13171f"),
            panel: hx("#1a1f29"),
            elevated: hx("#222834"),
            border: hx("#2c3442"),
            border_subtle: hx("#232936"),
            text: hx("#e8edf5"),
            muted: hx("#8b95a8"),
            faint: hx("#5c6678"),
            accent: hx("#6b93e8"),
            accent_muted: hx("#2a3a5a"),
            accent_fg: hx("#0c1018"),
            success: hx("#6fbf8f"),
            success_bg: hx("#16241c"),
            warning: hx("#d4b06a"),
            warning_bg: hx("#241e14"),
            error: hx("#e09090"),
            error_bg: hx("#261818"),
            selected: hx("#1e2a40"),
            is_dark: true,
        }
    }

    pub fn light() -> Self {
        Self {
            bg: hx("#eef1f6"),
            sidebar: hx("#e4e8f0"),
            panel: hx("#ffffff"),
            elevated: hx("#f7f8fb"),
            border: hx("#c8d0dc"),
            border_subtle: hx("#dce1ea"),
            text: hx("#151a22"),
            muted: hx("#5c6678"),
            faint: hx("#8b95a8"),
            accent: hx("#3568d4"),
            accent_muted: hx("#c5d4f0"),
            accent_fg: hx("#ffffff"),
            success: hx("#157a3c"),
            success_bg: hx("#e3f6ea"),
            warning: hx("#9a6b10"),
            warning_bg: hx("#fbf0d4"),
            error: hx("#b42318"),
            error_bg: hx("#fce8e6"),
            selected: hx("#dce8fa"),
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
    k.radius.sm = 4.0;
    k.radius.md = 6.0;
    k.radius.lg = 8.0;
    (theme, k)
}
