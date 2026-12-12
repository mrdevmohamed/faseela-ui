//! Built-in Faseela palettes; official brand colors remain stable.
use super::ThemeTokens;
use egui::Color32;

/// Official Faseela identity palette (dark foundation).
///
/// Lapis blue and gold from the Faseela brand kit (`BRAND.md` in the distro):
/// lapis `#0F196C`, lapis deep `#0A1248`, cream `#F4EBD3`, gold `#EBC156`.
/// These constants are the brand identity and stay stable. The built-in
/// presets deliberately do not use them: UI colors follow macOS instead
/// (white window and system greys in light, dark greys in dark, macOS blue
/// accent), and the brand identity lives in the logo and wallpaper.
/// Applications that want the branded look can build a custom preset from
/// these constants.
pub mod palette {
    use egui::Color32;

    /// Deep brand background (lapis deep).
    pub const BACKGROUND: Color32 = Color32::from_rgb(0x0A, 0x12, 0x48);
    /// Brand primary gold.
    pub const PRIMARY: Color32 = Color32::from_rgb(0xEB, 0xC1, 0x56);
    /// Light brand gold, used as a secondary highlight and focus color.
    pub const PRIMARY_LIGHT: Color32 = Color32::from_rgb(0xF5, 0xD4, 0x88);
    /// Brand accent gold.
    pub const ACCENT: Color32 = Color32::from_rgb(0xEB, 0xC1, 0x56);
    /// Light brand surface (cream).
    pub const SURFACE: Color32 = Color32::from_rgb(0xF4, 0xEB, 0xD3);
}

/// Built-in appearance presets exposed by the shared UI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemePreset {
    /// The default preset: macOS-style dark greys with a blue accent.
    #[default]
    FaseelaDark,
    Midnight,
    Forest,
    Light,
}

impl ThemePreset {
    /// All presets in the order shown by the showcase.
    pub const ALL: [Self; 4] = [Self::FaseelaDark, Self::Midnight, Self::Forest, Self::Light];

    /// Stable, human-readable name.
    pub const fn label(self) -> &'static str {
        match self {
            Self::FaseelaDark => "Faseela Dark",
            Self::Midnight => "Midnight",
            Self::Forest => "Forest",
            Self::Light => "Light",
        }
    }

    /// Preset for a stable index (unknown indices fall back to the default preset).
    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::FaseelaDark,
            1 => Self::Midnight,
            2 => Self::Forest,
            3 => Self::Light,
            _ => Self::FaseelaDark,
        }
    }

    /// Stable index of this preset, inverse of [`Self::from_index`].
    pub const fn index(self) -> usize {
        match self {
            Self::FaseelaDark => 0,
            Self::Midnight => 1,
            Self::Forest => 2,
            Self::Light => 3,
        }
    }

    /// Next preset in [`Self::ALL`] order, wrapping around.
    ///
    /// Useful for a one-button theme cycler in an application shell.
    pub const fn next(self) -> Self {
        let next = self.index() + 1;
        if next >= Self::ALL.len() {
            Self::ALL[0]
        } else {
            Self::from_index(next)
        }
    }

    /// Secondary text color with sufficient contrast for this preset.
    ///
    /// Equivalent to [`ThemeTokens::muted_text`] for the same preset.
    pub const fn muted_text(self) -> Color32 {
        self.tokens().muted_text
    }

    /// Complete semantic token set for this preset.
    ///
    /// Colors follow macOS: the accent is macOS blue, dark surfaces are the
    /// macOS dark greys, and the light preset is a white window over
    /// `systemGray6` surfaces. A few literal macOS values are adjusted
    /// minimally so every text-bearing token keeps WCAG AA contrast:
    /// macOS blue `#007AFF` / `#0A84FF` under white text is only about
    /// 4:1 / 3.6:1, so the fills use Apple's button blue `#0071E3` in
    /// light and a deepened `#0A6FF8` in dark; link text uses `#0066CC`
    /// in light and `#409CFF` in dark; secondary-label greys are darkened
    /// (light) or composited (dark) to stay readable; and the status
    /// colors are the accessible end of their macOS families.
    pub const fn tokens(self) -> ThemeTokens {
        match self {
            Self::FaseelaDark => ThemeTokens {
                // macOS dark: `#1E1E1E` window, raised surfaces up to
                // systemGray5 `#2C2C2E`, white primary text, secondary
                // label grey, and the blue accent deepened just enough
                // for white text on it to reach AA.
                background: Color32::from_rgb(0x1E, 0x1E, 0x1E),
                surface: Color32::from_rgb(0x24, 0x24, 0x26),
                elevated_surface: Color32::from_rgb(0x2C, 0x2C, 0x2E),
                primary: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                secondary: Color32::from_rgb(0x40, 0x9C, 0xFF),
                accent: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                text: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                muted_text: Color32::from_rgb(0x99, 0x99, 0x9F),
                border: Color32::from_rgb(0x38, 0x38, 0x3A),
                control_border: Color32::from_rgb(0x7C, 0x7C, 0x80),
                selection: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                hover: Color32::from_rgb(0x2E, 0x2E, 0x30),
                active: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                disabled: Color32::from_rgb(0x24, 0x24, 0x26),
                disabled_text: Color32::from_rgb(0x8E, 0x8E, 0x93),
                focus: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                error: Color32::from_rgb(0xFF, 0x69, 0x61),
                warning: Color32::from_rgb(0xFF, 0x9F, 0x0A),
                success: Color32::from_rgb(0x30, 0xD1, 0x58),
                on_primary: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                on_secondary: Color32::from_rgb(0x0B, 0x15, 0x20),
                on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                on_success: Color32::from_rgb(0x0E, 0x1A, 0x12),
                on_warning: Color32::from_rgb(0x24, 0x1A, 0x05),
                on_error: Color32::from_rgb(0x2A, 0x0E, 0x11),
            },
            Self::Midnight => ThemeTokens {
                // The macOS dark greys with a barely-there cool cast,
                // for people who prefer a slightly blue-grey dark. The
                // accent stays macOS blue.
                background: Color32::from_rgb(0x1C, 0x1F, 0x24),
                surface: Color32::from_rgb(0x23, 0x27, 0x2E),
                elevated_surface: Color32::from_rgb(0x28, 0x2C, 0x34),
                primary: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                secondary: Color32::from_rgb(0x40, 0x9C, 0xFF),
                accent: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                text: Color32::from_rgb(0xF2, 0xF5, 0xF9),
                muted_text: Color32::from_rgb(0x9A, 0xA3, 0xB0),
                border: Color32::from_rgb(0x36, 0x3B, 0x44),
                control_border: Color32::from_rgb(0x7E, 0x87, 0x94),
                selection: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                hover: Color32::from_rgb(0x2A, 0x2F, 0x38),
                active: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                disabled: Color32::from_rgb(0x23, 0x27, 0x2E),
                disabled_text: Color32::from_rgb(0x8E, 0x97, 0xA3),
                focus: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                error: Color32::from_rgb(0xFF, 0x69, 0x61),
                warning: Color32::from_rgb(0xFF, 0x9F, 0x0A),
                success: Color32::from_rgb(0x30, 0xD1, 0x58),
                on_primary: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                on_secondary: Color32::from_rgb(0x0B, 0x15, 0x20),
                on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                on_success: Color32::from_rgb(0x0E, 0x1A, 0x12),
                on_warning: Color32::from_rgb(0x24, 0x1A, 0x05),
                on_error: Color32::from_rgb(0x2A, 0x0E, 0x11),
            },
            Self::Forest => ThemeTokens {
                // The macOS dark greys with a barely-there green cast;
                // the tint stays in the surfaces, not the accent.
                background: Color32::from_rgb(0x1C, 0x21, 0x1D),
                surface: Color32::from_rgb(0x23, 0x29, 0x24),
                elevated_surface: Color32::from_rgb(0x27, 0x2E, 0x28),
                primary: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                secondary: Color32::from_rgb(0x40, 0x9C, 0xFF),
                accent: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                text: Color32::from_rgb(0xF2, 0xF7, 0xF3),
                muted_text: Color32::from_rgb(0x9D, 0xAB, 0x9F),
                border: Color32::from_rgb(0x37, 0x41, 0x39),
                control_border: Color32::from_rgb(0x7F, 0x8D, 0x83),
                selection: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                hover: Color32::from_rgb(0x2B, 0x33, 0x2C),
                active: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                disabled: Color32::from_rgb(0x23, 0x29, 0x24),
                disabled_text: Color32::from_rgb(0x8E, 0x9A, 0x90),
                focus: Color32::from_rgb(0x0A, 0x6F, 0xF8),
                error: Color32::from_rgb(0xFF, 0x69, 0x61),
                warning: Color32::from_rgb(0xFF, 0x9F, 0x0A),
                success: Color32::from_rgb(0x30, 0xD1, 0x58),
                on_primary: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                on_secondary: Color32::from_rgb(0x0B, 0x15, 0x20),
                on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                on_success: Color32::from_rgb(0x0E, 0x1A, 0x12),
                on_warning: Color32::from_rgb(0x24, 0x1A, 0x05),
                on_error: Color32::from_rgb(0x2A, 0x0E, 0x11),
            },
            Self::Light => ThemeTokens {
                // macOS light: white window, systemGray6 `#F2F2F7`
                // surfaces, `#1D1D1F` primary text, and Apple's button
                // blue `#0071E3` so white text on the accent reaches AA.
                background: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                surface: Color32::from_rgb(0xF2, 0xF2, 0xF7),
                elevated_surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                primary: Color32::from_rgb(0x00, 0x71, 0xE3),
                secondary: Color32::from_rgb(0x00, 0x66, 0xCC),
                accent: Color32::from_rgb(0x00, 0x71, 0xE3),
                text: Color32::from_rgb(0x1D, 0x1D, 0x1F),
                muted_text: Color32::from_rgb(0x6E, 0x6E, 0x73),
                border: Color32::from_rgb(0xD1, 0xD1, 0xD6),
                control_border: Color32::from_rgb(0x86, 0x86, 0x8B),
                selection: Color32::from_rgb(0x00, 0x71, 0xE3),
                hover: Color32::from_rgb(0xE9, 0xE9, 0xEE),
                active: Color32::from_rgb(0x00, 0x71, 0xE3),
                disabled: Color32::from_rgb(0xF2, 0xF2, 0xF7),
                disabled_text: Color32::from_rgb(0x86, 0x86, 0x8B),
                focus: Color32::from_rgb(0x00, 0x71, 0xE3),
                error: Color32::from_rgb(0xD7, 0x00, 0x15),
                warning: Color32::from_rgb(0xB2, 0x50, 0x00),
                success: Color32::from_rgb(0x1F, 0x7A, 0x33),
                on_primary: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                on_secondary: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                on_success: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                on_warning: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                on_error: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            },
        }
    }
}
