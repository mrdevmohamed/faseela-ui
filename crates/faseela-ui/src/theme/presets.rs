//! Built-in Faseela palettes; official brand colors remain stable.
use super::ThemeTokens;
use egui::Color32;

/// Official Faseela identity palette (dark foundation).
///
/// Lapis blue and gold from the Faseela brand kit (`BRAND.md` in the distro):
/// lapis `#0F196C`, lapis deep `#0A1248`, cream `#F4EBD3`, gold `#EBC156`.
/// These constants are the brand identity and stay stable. The built-in
/// presets deliberately do not use them: UI colors stay comfortable and
/// neutral (white-based light, black/grey dark, one muted slate accent),
/// and the brand identity lives in the logo and wallpaper instead.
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
    /// The default preset: comfortable black/grey dark.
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
    pub const fn tokens(self) -> ThemeTokens {
        match self {
            Self::FaseelaDark => ThemeTokens {
                // Comfortable black/grey: near-black page, grey surfaces,
                // off-white text, and one muted slate accent kept quiet
                // enough for all-day use. No brand-color fills.
                background: Color32::from_rgb(0x11, 0x12, 0x14),
                surface: Color32::from_rgb(0x1B, 0x1D, 0x20),
                elevated_surface: Color32::from_rgb(0x24, 0x27, 0x2B),
                primary: Color32::from_rgb(0x9D, 0xB8, 0xD2),
                secondary: Color32::from_rgb(0xB9, 0xC9, 0xDA),
                accent: Color32::from_rgb(0x9D, 0xB8, 0xD2),
                text: Color32::from_rgb(0xF2, 0xF3, 0xF5),
                muted_text: Color32::from_rgb(0xA7, 0xAD, 0xB5),
                border: Color32::from_rgb(0x2E, 0x32, 0x38),
                control_border: Color32::from_rgb(0x7C, 0x84, 0x8E),
                selection: Color32::from_rgb(0x9D, 0xB8, 0xD2),
                hover: Color32::from_rgb(0x26, 0x2A, 0x2F),
                active: Color32::from_rgb(0x9D, 0xB8, 0xD2),
                disabled: Color32::from_rgb(0x20, 0x23, 0x27),
                disabled_text: Color32::from_rgb(0x8B, 0x92, 0x9B),
                focus: Color32::from_rgb(0x9D, 0xB8, 0xD2),
                error: Color32::from_rgb(0xF0, 0x93, 0x9B),
                warning: Color32::from_rgb(0xE3, 0xB3, 0x41),
                success: Color32::from_rgb(0x7F, 0xB9, 0x8A),
                on_primary: Color32::from_rgb(0x14, 0x17, 0x1A),
                on_secondary: Color32::from_rgb(0x14, 0x17, 0x1A),
                on_accent: Color32::from_rgb(0x14, 0x17, 0x1A),
                on_success: Color32::from_rgb(0x0E, 0x1A, 0x12),
                on_warning: Color32::from_rgb(0x24, 0x1A, 0x05),
                on_error: Color32::from_rgb(0x2A, 0x0E, 0x11),
            },
            Self::Midnight => ThemeTokens {
                // The same comfortable greys with a barely-there cool
                // cast, for people who prefer a slightly blue-grey dark.
                background: Color32::from_rgb(0x10, 0x14, 0x18),
                surface: Color32::from_rgb(0x18, 0x1D, 0x23),
                elevated_surface: Color32::from_rgb(0x21, 0x28, 0x30),
                primary: Color32::from_rgb(0xA8, 0xBD, 0xD1),
                secondary: Color32::from_rgb(0xC2, 0xD2, 0xE0),
                accent: Color32::from_rgb(0xA8, 0xBD, 0xD1),
                text: Color32::from_rgb(0xED, 0xF1, 0xF5),
                muted_text: Color32::from_rgb(0xA3, 0xAE, 0xB9),
                border: Color32::from_rgb(0x2B, 0x33, 0x3D),
                control_border: Color32::from_rgb(0x7E, 0x8B, 0x98),
                selection: Color32::from_rgb(0xA8, 0xBD, 0xD1),
                hover: Color32::from_rgb(0x23, 0x2B, 0x34),
                active: Color32::from_rgb(0xA8, 0xBD, 0xD1),
                disabled: Color32::from_rgb(0x1D, 0x23, 0x2A),
                disabled_text: Color32::from_rgb(0x8A, 0x96, 0xA2),
                focus: Color32::from_rgb(0xA8, 0xBD, 0xD1),
                error: Color32::from_rgb(0xF0, 0x93, 0x9B),
                warning: Color32::from_rgb(0xE3, 0xB3, 0x41),
                success: Color32::from_rgb(0x7F, 0xB9, 0x8A),
                on_primary: Color32::from_rgb(0x10, 0x15, 0x1B),
                on_secondary: Color32::from_rgb(0x10, 0x15, 0x1B),
                on_accent: Color32::from_rgb(0x10, 0x15, 0x1B),
                on_success: Color32::from_rgb(0x0E, 0x1A, 0x12),
                on_warning: Color32::from_rgb(0x24, 0x1A, 0x05),
                on_error: Color32::from_rgb(0x2A, 0x0E, 0x11),
            },
            Self::Forest => ThemeTokens {
                // The same comfortable greys with a barely-there green
                // cast; the tint stays in the surfaces, not the accent.
                background: Color32::from_rgb(0x11, 0x15, 0x12),
                surface: Color32::from_rgb(0x1A, 0x20, 0x1C),
                elevated_surface: Color32::from_rgb(0x24, 0x2B, 0x26),
                primary: Color32::from_rgb(0xA9, 0xC4, 0xB2),
                secondary: Color32::from_rgb(0xC4, 0xD8, 0xCB),
                accent: Color32::from_rgb(0xA9, 0xC4, 0xB2),
                text: Color32::from_rgb(0xEF, 0xF3, 0xF0),
                muted_text: Color32::from_rgb(0xA6, 0xB2, 0xA9),
                border: Color32::from_rgb(0x2E, 0x38, 0x31),
                control_border: Color32::from_rgb(0x7F, 0x8D, 0x83),
                selection: Color32::from_rgb(0xA9, 0xC4, 0xB2),
                hover: Color32::from_rgb(0x26, 0x2E, 0x28),
                active: Color32::from_rgb(0xA9, 0xC4, 0xB2),
                disabled: Color32::from_rgb(0x20, 0x26, 0x1F),
                disabled_text: Color32::from_rgb(0x8C, 0x97, 0x8E),
                focus: Color32::from_rgb(0xA9, 0xC4, 0xB2),
                error: Color32::from_rgb(0xF0, 0x93, 0x9B),
                warning: Color32::from_rgb(0xE3, 0xB3, 0x41),
                success: Color32::from_rgb(0x86, 0xBE, 0x96),
                on_primary: Color32::from_rgb(0x10, 0x16, 0x0F),
                on_secondary: Color32::from_rgb(0x10, 0x16, 0x0F),
                on_accent: Color32::from_rgb(0x10, 0x16, 0x0F),
                on_success: Color32::from_rgb(0x0E, 0x1A, 0x12),
                on_warning: Color32::from_rgb(0x24, 0x1A, 0x05),
                on_error: Color32::from_rgb(0x2A, 0x0E, 0x11),
            },
            Self::Light => ThemeTokens {
                // White-based: a white page, very light grey cards,
                // near-black text, and the muted slate accent deepened
                // so white text on it stays readable.
                background: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                surface: Color32::from_rgb(0xF7, 0xF7, 0xF8),
                elevated_surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                primary: Color32::from_rgb(0x3D, 0x5A, 0x73),
                secondary: Color32::from_rgb(0x33, 0x50, 0x6A),
                accent: Color32::from_rgb(0x3D, 0x5A, 0x73),
                text: Color32::from_rgb(0x1B, 0x1D, 0x20),
                muted_text: Color32::from_rgb(0x59, 0x5F, 0x66),
                border: Color32::from_rgb(0xE2, 0xE4, 0xE7),
                control_border: Color32::from_rgb(0x7C, 0x84, 0x8E),
                selection: Color32::from_rgb(0x3D, 0x5A, 0x73),
                hover: Color32::from_rgb(0xEE, 0xF0, 0xF2),
                active: Color32::from_rgb(0x3D, 0x5A, 0x73),
                disabled: Color32::from_rgb(0xF0, 0xF1, 0xF2),
                disabled_text: Color32::from_rgb(0x76, 0x7D, 0x85),
                focus: Color32::from_rgb(0x3D, 0x5A, 0x73),
                error: Color32::from_rgb(0xB3, 0x26, 0x1E),
                warning: Color32::from_rgb(0x8A, 0x5A, 0x00),
                success: Color32::from_rgb(0x27, 0x67, 0x49),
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
