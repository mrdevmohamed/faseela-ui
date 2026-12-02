//! Built-in Faseela palettes; official brand colors remain stable.
use super::ThemeTokens;
use egui::Color32;

/// Official Faseela identity palette (dark foundation).
///
/// Lapis blue and gold from the Faseela brand kit (`BRAND.md` in the distro):
/// lapis `#0F196C`, lapis deep `#0A1248`, cream `#F4EBD3`, gold `#EBC156`.
/// These constants are the brand identity and stay stable; the presets below
/// use them as accents and actions, not as full-surface fills. Every preset
/// builds on a desaturated near-neutral base tinted with its hue, so the
/// brand colors stay visible where they matter (selected rows, primary
/// actions, focus) instead of flooding the whole window.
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
        Self::from_index(self.index() + 1)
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
                // Near-black navy with a lapis tint. The brand lapis and gold
                // appear as actions and selection, not as the window itself:
                // a saturated lapis background makes every surface the same
                // flat blue and cream text vibrates against it.
                background: Color32::from_rgb(0x0C, 0x10, 0x1F),
                surface: Color32::from_rgb(0x13, 0x18, 0x29),
                elevated_surface: Color32::from_rgb(0x1C, 0x23, 0x38),
                primary: palette::PRIMARY,
                secondary: palette::PRIMARY_LIGHT,
                accent: palette::ACCENT,
                text: Color32::from_rgb(0xED, 0xF0, 0xF8),
                muted_text: Color32::from_rgb(0xA2, 0xAB, 0xC9),
                border: Color32::from_rgb(0x26, 0x2D, 0x47),
                control_border: Color32::from_rgb(0x6B, 0x75, 0x99),
                selection: palette::PRIMARY,
                hover: Color32::from_rgb(0x1F, 0x27, 0x42),
                active: palette::PRIMARY,
                disabled: Color32::from_rgb(0x1A, 0x20, 0x36),
                disabled_text: Color32::from_rgb(0x6E, 0x76, 0x94),
                focus: palette::PRIMARY_LIGHT,
                error: Color32::from_rgb(0xFF, 0x8A, 0x97),
                warning: palette::ACCENT,
                success: Color32::from_rgb(0x63, 0xC9, 0x94),
                // Lapis deep on brand gold: 10.31:1 on the official primary gold.
                on_primary: Color32::from_rgb(0x0A, 0x12, 0x48),
                on_secondary: Color32::from_rgb(0x0A, 0x12, 0x48),
                on_accent: Color32::from_rgb(0x0A, 0x12, 0x48),
                on_success: Color32::from_rgb(0x06, 0x17, 0x0E),
                on_warning: Color32::from_rgb(0x0A, 0x12, 0x48),
                on_error: Color32::from_rgb(0x26, 0x09, 0x0C),
            },
            Self::Midnight => ThemeTokens {
                background: Color32::from_rgb(0x0E, 0x12, 0x1F),
                surface: Color32::from_rgb(0x16, 0x1B, 0x2C),
                elevated_surface: Color32::from_rgb(0x20, 0x26, 0x37),
                primary: Color32::from_rgb(0x68, 0x75, 0xD9),
                secondary: Color32::from_rgb(0xC0, 0xC7, 0xFF),
                accent: Color32::from_rgb(0xE7, 0xB9, 0x6A),
                text: Color32::from_rgb(0xEA, 0xED, 0xFF),
                muted_text: Color32::from_rgb(0xA9, 0xB2, 0xD0),
                border: Color32::from_rgb(0x33, 0x3A, 0x52),
                control_border: Color32::from_rgb(0x74, 0x7F, 0xA8),
                selection: Color32::from_rgb(0x68, 0x75, 0xD9),
                hover: Color32::from_rgb(0x2A, 0x30, 0x49),
                active: Color32::from_rgb(0x68, 0x75, 0xD9),
                disabled: Color32::from_rgb(0x2A, 0x30, 0x49),
                disabled_text: Color32::from_rgb(0x8E, 0x98, 0xB8),
                focus: Color32::from_rgb(0xC0, 0xC7, 0xFF),
                error: Color32::from_rgb(0xFF, 0x8A, 0x97),
                warning: Color32::from_rgb(0xE7, 0xB9, 0x6A),
                success: Color32::from_rgb(0x63, 0xC9, 0x94),
                on_primary: Color32::from_rgb(0x0A, 0x0D, 0x18),
                on_secondary: Color32::from_rgb(0x10, 0x14, 0x26),
                on_accent: Color32::from_rgb(0x1D, 0x20, 0x30),
                on_success: Color32::from_rgb(0x06, 0x17, 0x0E),
                on_warning: Color32::from_rgb(0x1D, 0x20, 0x30),
                on_error: Color32::from_rgb(0x26, 0x09, 0x0C),
            },
            Self::Forest => ThemeTokens {
                // Same rule as the dark preset: a desaturated green-black
                // base, with the green kept for actions and selection.
                background: Color32::from_rgb(0x0C, 0x18, 0x11),
                surface: Color32::from_rgb(0x12, 0x20, 0x19),
                elevated_surface: Color32::from_rgb(0x1B, 0x2F, 0x23),
                // Slightly lifted from #3D8B62 so indicators reach 3:1 on elevated surfaces.
                primary: Color32::from_rgb(0x46, 0x99, 0x6C),
                secondary: Color32::from_rgb(0xB6, 0xE3, 0xC3),
                accent: Color32::from_rgb(0xE6, 0xC4, 0x6A),
                text: Color32::from_rgb(0xE9, 0xF2, 0xEB),
                muted_text: Color32::from_rgb(0xAE, 0xC9, 0xB6),
                border: Color32::from_rgb(0x2A, 0x42, 0x34),
                control_border: Color32::from_rgb(0x6E, 0x9A, 0x7E),
                selection: Color32::from_rgb(0x46, 0x99, 0x6C),
                hover: Color32::from_rgb(0x24, 0x3D, 0x2D),
                active: Color32::from_rgb(0x46, 0x99, 0x6C),
                disabled: Color32::from_rgb(0x22, 0x38, 0x2A),
                disabled_text: Color32::from_rgb(0x91, 0xAC, 0x9B),
                focus: Color32::from_rgb(0xB6, 0xE3, 0xC3),
                error: Color32::from_rgb(0xF3, 0x8B, 0x8B),
                warning: Color32::from_rgb(0xE6, 0xC4, 0x6A),
                success: Color32::from_rgb(0x5A, 0xAE, 0x7E),
                on_primary: Color32::from_rgb(0x06, 0x12, 0x0E),
                on_secondary: Color32::from_rgb(0x10, 0x24, 0x1C),
                on_accent: Color32::from_rgb(0x1D, 0x2B, 0x23),
                on_success: Color32::from_rgb(0x06, 0x12, 0x0E),
                on_warning: Color32::from_rgb(0x1D, 0x2B, 0x23),
                on_error: Color32::from_rgb(0x26, 0x09, 0x0C),
            },
            Self::Light => ThemeTokens {
                // Barely warm off-white, not a saturated cream page: the
                // cream survives as a whisper (elevated surfaces, selected
                // text on lapis) instead of dyeing the whole window beige.
                background: Color32::from_rgb(0xFA, 0xF8, 0xF1),
                surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                elevated_surface: Color32::from_rgb(0xF0, 0xEB, 0xDD),
                primary: Color32::from_rgb(0x0F, 0x19, 0x6C),
                // Gold deep, kept dark enough for 4.5:1 secondary text on cream.
                secondary: Color32::from_rgb(0x8F, 0x5C, 0x00),
                // Darkened from #EBC156 so dark ink text reaches 4.5:1 on the fill.
                accent: Color32::from_rgb(0xD9, 0xA2, 0x1B),
                text: Color32::from_rgb(0x14, 0x1A, 0x33),
                muted_text: Color32::from_rgb(0x4C, 0x4E, 0x6E),
                border: Color32::from_rgb(0xDD, 0xD5, 0xC2),
                control_border: Color32::from_rgb(0x6B, 0x6F, 0x8A),
                selection: Color32::from_rgb(0x0F, 0x19, 0x6C),
                hover: Color32::from_rgb(0xED, 0xE7, 0xD6),
                active: Color32::from_rgb(0x0F, 0x19, 0x6C),
                disabled: Color32::from_rgb(0xE7, 0xE1, 0xCC),
                disabled_text: Color32::from_rgb(0x6B, 0x6A, 0x5E),
                focus: Color32::from_rgb(0x0F, 0x19, 0x6C),
                error: Color32::from_rgb(0xB0, 0x00, 0x20),
                warning: Color32::from_rgb(0x8F, 0x5C, 0x00),
                // Darkened from #237A50 so status text stays above 4.5:1 on cream.
                success: Color32::from_rgb(0x1F, 0x6B, 0x45),
                on_primary: Color32::from_rgb(0xF4, 0xEB, 0xD3),
                on_secondary: Color32::WHITE,
                on_accent: Color32::from_rgb(0x0A, 0x12, 0x48),
                on_success: Color32::WHITE,
                on_warning: Color32::WHITE,
                on_error: Color32::WHITE,
            },
        }
    }
}
