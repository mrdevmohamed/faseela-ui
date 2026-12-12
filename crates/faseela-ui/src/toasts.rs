//! Transient toast notifications: short feedback that dismisses itself.
//!
//! [`Toasts`] is the queue an application keeps next to its state. Push a
//! [`Toast`] when something happens (saved, deleted, failed to connect) and
//! call [`Toasts::show`] every frame; expired toasts disappear on their own
//! and the user can dismiss one early.
//!
//! ```rust
//! use faseela_ui::toasts::{Toast, ToastTone, Toasts};
//!
//! let mut toasts = Toasts::new();
//! toasts.push(Toast::new(ToastTone::Success, "Note saved"));
//! egui::__run_test_ui(|ui| {
//!     toasts.show(ui.ctx());
//! });
//! assert_eq!(toasts.len(), 1);
//! ```
use crate::{
    buttons::{Button, ButtonVariant, ControlSize},
    theme::{self, ThemeTokens},
    widgets::Card,
};
use egui::{Align2, Color32, Context, Id, RichText, vec2};
use std::time::Duration;

/// Semantic tone of a toast: its accent color and accessible meaning.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastTone {
    /// Neutral information.
    #[default]
    Info,
    /// A completed action.
    Success,
    /// Something needs attention but is not an error.
    Warning,
    /// A failed action.
    Error,
}

impl ToastTone {
    /// Accent color for this tone from the active tokens.
    fn color(self, tokens: ThemeTokens) -> Color32 {
        match self {
            Self::Info => tokens.secondary,
            Self::Success => tokens.success,
            Self::Warning => tokens.warning,
            Self::Error => tokens.error,
        }
    }
}

/// One toast notification.
///
/// The creation time is stamped on the first frame the toast is shown, so a
/// toast pushed between frames still gets its full lifetime.
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    tone: ToastTone,
    title: String,
    message: Option<String>,
    duration_secs: f64,
    created_at: Option<f64>,
}

impl Toast {
    /// Create a toast with a short title.
    pub fn new(tone: ToastTone, title: impl Into<String>) -> Self {
        Self {
            tone,
            title: title.into(),
            message: None,
            duration_secs: 4.0,
            created_at: None,
        }
    }

    /// Longer explanatory text under the title.
    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// How long the toast stays visible, in seconds, clamped to `1..=30`.
    pub fn duration(mut self, secs: f64) -> Self {
        if secs.is_finite() {
            self.duration_secs = secs.clamp(1.0, 30.0);
        }
        self
    }

    /// `true` once `now` is past this toast's lifetime.
    pub fn is_expired(&self, now: f64) -> bool {
        match self.created_at {
            Some(created_at) => now - created_at >= self.duration_secs,
            None => false,
        }
    }
}

/// A capped queue of toasts, newest last, oldest dropped first.
#[derive(Clone, Debug, Default)]
pub struct Toasts {
    items: Vec<Toast>,
    max_items: usize,
}

impl Toasts {
    /// Create an empty queue (at most 4 visible toasts).
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            max_items: 4,
        }
    }

    /// Push a toast, dropping the oldest when the queue is full.
    pub fn push(&mut self, toast: Toast) {
        if self.items.len() >= self.max_items {
            self.items.remove(0);
        }
        self.items.push(toast);
    }

    /// Number of toasts currently queued.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// `true` when no toast is queued.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Drop every toast whose lifetime has passed at `now`.
    pub fn prune_expired(&mut self, now: f64) {
        self.items.retain(|toast| !toast.is_expired(now));
    }

    /// Show all queued toasts in the bottom corner of the screen.
    ///
    /// Stamps unshown toasts with the current time, removes expired ones,
    /// and asks for a repaint when the next toast expires so it disappears
    /// without the user interacting.
    pub fn show(&mut self, ctx: &Context) {
        theme::install_fonts(ctx);
        let now = ctx.input(|input| input.time);
        for toast in &mut self.items {
            if toast.created_at.is_none() {
                toast.created_at = Some(now);
            }
        }
        self.prune_expired(now);
        if self.items.is_empty() {
            return;
        }
        let next_expiry = self
            .items
            .iter()
            .filter_map(|toast| toast.created_at.map(|at| at + toast.duration_secs))
            .fold(f64::INFINITY, f64::min);
        if next_expiry.is_finite() {
            ctx.request_repaint_after(Duration::from_secs_f64((next_expiry - now).max(0.0)));
        }

        let tokens = theme::active_tokens(ctx);
        let mut dismissed: Option<usize> = None;
        egui::Area::new(Id::unique("faseela-toasts"))
            .anchor(Align2::RIGHT_BOTTOM, vec2(-12.0, -12.0))
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    for (index, toast) in self.items.iter().enumerate() {
                        ui.add_space(8.0);
                        Card::new().show(ui, |ui| {
                            ui.set_min_width(280.0);
                            ui.set_max_width(340.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("●")
                                        .size(10.0)
                                        .color(toast.tone.color(tokens)),
                                );
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&toast.title)
                                            .strong()
                                            .family(theme::semibold_family())
                                            .color(tokens.text),
                                    );
                                    if let Some(message) = &toast.message {
                                        ui.label(
                                            RichText::new(message)
                                                .size(12.0)
                                                .color(tokens.muted_text),
                                        );
                                    }
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::TOP),
                                    |ui| {
                                        if Button::new("×")
                                            .variant(ButtonVariant::Ghost)
                                            .size(ControlSize::Small)
                                            .id(Id::unique("faseela-toast-dismiss").with(index))
                                            .show(ui)
                                            .clicked()
                                        {
                                            dismissed = Some(index);
                                        }
                                    },
                                );
                            });
                        });
                    }
                });
            });
        if let Some(index) = dismissed {
            self.items.remove(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_expires_after_its_duration() {
        let toast = Toast::new(ToastTone::Info, "Saved").duration(4.0);
        assert!(!toast.is_expired(0.0));
        let mut shown = toast;
        shown.created_at = Some(10.0);
        assert!(!shown.is_expired(13.9));
        assert!(shown.is_expired(14.0));
    }

    #[test]
    fn queue_caps_at_four_and_drops_the_oldest() {
        let mut toasts = Toasts::new();
        for i in 0..6 {
            toasts.push(Toast::new(ToastTone::Info, format!("Toast {i}")));
        }
        assert_eq!(toasts.len(), 4);
        assert_eq!(toasts.items[0].title, "Toast 2");
    }

    #[test]
    fn prune_expired_removes_only_expired_toasts() {
        let mut toasts = Toasts::new();
        let mut old = Toast::new(ToastTone::Info, "Old");
        old.created_at = Some(0.0);
        let mut fresh = Toast::new(ToastTone::Success, "Fresh");
        fresh.created_at = Some(9.0);
        toasts.push(old);
        toasts.push(fresh);
        toasts.prune_expired(10.0);
        assert_eq!(toasts.len(), 1);
        assert_eq!(toasts.items[0].title, "Fresh");
    }

    #[test]
    fn duration_is_clamped() {
        assert_eq!(
            Toast::new(ToastTone::Info, "T").duration(0.0).duration_secs,
            1.0
        );
        assert_eq!(
            Toast::new(ToastTone::Info, "T")
                .duration(99.0)
                .duration_secs,
            30.0
        );
    }
}
