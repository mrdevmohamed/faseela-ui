//! Application-wide appearance settings: theme preset and reading direction.
//!
//! [`AppSettings`] is the small piece of state every Faseela application needs
//! before it can draw its first frame. It owns no persistence: the application
//! stores the encoded form (see [`AppSettings::encode`]) wherever it keeps its
//! own settings — `eframe` storage, a config file, or anywhere else — and
//! restores it with [`AppSettings::decode`]. The encoding is a plain
//! `theme=<index>;direction=ltr|rtl` string, so it stays readable in a config
//! file and forward-compatible with unknown future fields.
use crate::{
    direction::{self, Direction},
    theme::{self, ThemePreset},
};
use egui::Context;

/// Theme preset plus reading direction for one application.
///
/// ```rust
/// use faseela_ui::app::AppSettings;
/// use faseela_ui::theme::ThemePreset;
///
/// let mut settings = AppSettings::default();
/// assert_eq!(settings.theme, ThemePreset::FaseelaDark);
/// assert!(!settings.rtl);
///
/// settings.cycle_theme();
/// assert_eq!(settings.theme, ThemePreset::Midnight);
///
/// let encoded = settings.encode();
/// assert_eq!(AppSettings::decode(&encoded), settings);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AppSettings {
    /// Active theme preset.
    pub theme: ThemePreset,
    /// `true` for a right-to-left interface.
    pub rtl: bool,
}

impl AppSettings {
    /// Apply the theme and direction to an egui context.
    ///
    /// Cheap and idempotent; call it every frame from the application shell
    /// so a settings change takes effect on the next frame.
    pub fn apply(self, ctx: &Context) {
        theme::apply_preset(ctx, self.theme);
        direction::apply(
            ctx,
            if self.rtl {
                Direction::Rtl
            } else {
                Direction::Ltr
            },
        );
    }

    /// Advance to the next preset in [`ThemePreset::ALL`] order, wrapping around.
    pub fn cycle_theme(&mut self) {
        self.theme = self.theme.next();
    }

    /// Flip the reading direction.
    pub fn toggle_direction(&mut self) {
        self.rtl = !self.rtl;
    }

    /// Encode the settings as a short human-readable string.
    pub fn encode(self) -> String {
        format!(
            "theme={};direction={}",
            self.theme.index(),
            if self.rtl { "rtl" } else { "ltr" }
        )
    }

    /// Decode settings produced by [`Self::encode`].
    ///
    /// Unknown fields and malformed values are ignored, so settings written
    /// by a newer version of the application still load: the caller gets the
    /// defaults for anything it cannot understand.
    pub fn decode(encoded: &str) -> Self {
        let mut settings = Self::default();
        for part in encoded.split(';') {
            let Some((key, value)) = part.split_once('=') else {
                continue;
            };
            match (key.trim(), value.trim()) {
                ("theme", value) => {
                    if let Ok(index) = value.parse::<usize>() {
                        settings.theme = ThemePreset::from_index(index);
                    }
                }
                ("direction", "rtl") => settings.rtl = true,
                ("direction", "ltr") => settings.rtl = false,
                _ => {}
            }
        }
        settings
    }
}
