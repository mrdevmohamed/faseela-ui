//! Modal-style dialogs: confirmation and message windows.
//!
//! A [`Dialog`] paints a centered [`egui::Window`] above the application and
//! returns what the user chose this frame. Dialogs keep no state of their
//! own: the application owns the `show_dialog` boolean and calls `show` while
//! it is true, closing it when the response says so.
//!
//! ```rust
//! use faseela_ui::dialogs::Dialog;
//!
//! egui::__run_test_ui(|ui| {
//!     let _response = Dialog::new("Delete note")
//!         .primary_label("Delete")
//!         .show(ui.ctx(), |ui| {
//!             ui.label("This cannot be undone.");
//!         });
//! });
//! ```
use crate::{
    buttons::{Button, ButtonVariant, ControlSize},
    direction,
};
use egui::{Context, Id, Key, RichText, Ui};

/// What the user did with a dialog this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DialogResponse {
    /// The primary button was clicked.
    pub confirmed: bool,
    /// The secondary button was clicked, or Escape was pressed.
    pub dismissed: bool,
}

impl DialogResponse {
    /// `true` when the dialog was closed by either button or Escape.
    pub fn closed(self) -> bool {
        self.confirmed || self.dismissed
    }
}

/// A centered dialog with a primary and an optional secondary action.
pub struct Dialog<'a> {
    title: &'a str,
    primary_label: &'a str,
    secondary_label: Option<&'a str>,
    width: f32,
}

impl<'a> Dialog<'a> {
    /// Create a dialog with the default `"Confirm"` / `"Cancel"` actions.
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            primary_label: "Confirm",
            secondary_label: Some("Cancel"),
            width: 360.0,
        }
    }

    /// Label of the primary (confirming) button.
    pub fn primary_label(mut self, label: &'a str) -> Self {
        self.primary_label = label;
        self
    }

    /// Label of the secondary (dismissing) button.
    pub fn secondary_label(mut self, label: &'a str) -> Self {
        self.secondary_label = Some(label);
        self
    }

    /// Show only the primary button.
    pub fn no_secondary(mut self) -> Self {
        self.secondary_label = None;
        self
    }

    /// Request a dialog width in logical points, clamped to `200..=640`.
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() {
            self.width = width.clamp(200.0, 640.0);
        }
        self
    }

    /// Show the dialog and return what the user did this frame.
    ///
    /// Escape dismisses the dialog. The dialog is a centered window above
    /// the application; it does not block input to the rest of the UI by
    /// itself — the application decides whether to keep drawing the
    /// background while a dialog is open.
    pub fn show(self, ctx: &Context, body: impl FnOnce(&mut Ui)) -> DialogResponse {
        let mut response = DialogResponse::default();
        let title = self.title;
        let primary_label = self.primary_label;
        let secondary_label = self.secondary_label;
        egui::Window::new(title)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .default_width(self.width)
            .show(ctx, |ui| {
                body(ui);
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);
                ui.with_layout(direction::trailing(ui), |ui| {
                    if Button::new(primary_label)
                        .variant(ButtonVariant::Primary)
                        .size(ControlSize::Small)
                        .id(Id::unique("faseela-dialog-primary"))
                        .show(ui)
                        .clicked()
                    {
                        response.confirmed = true;
                    }
                    if let Some(label) = secondary_label
                        && Button::new(label)
                            .variant(ButtonVariant::Ghost)
                            .size(ControlSize::Small)
                            .id(Id::unique("faseela-dialog-secondary"))
                            .show(ui)
                            .clicked()
                    {
                        response.dismissed = true;
                    }
                });
                if ui.ctx().input(|input| input.key_pressed(Key::Escape)) {
                    response.dismissed = true;
                }
            });
        response
    }
}

/// Show a one-shot confirmation dialog with a text message.
///
/// Shorthand for `Dialog::new(title).primary_label(confirm_label)` with a
/// plain-text body. Returns the same [`DialogResponse`].
pub fn confirm_dialog(
    ctx: &Context,
    title: &str,
    message: &str,
    confirm_label: &str,
) -> DialogResponse {
    Dialog::new(title)
        .primary_label(confirm_label)
        .show(ctx, |ui| {
            ui.label(RichText::new(message).size(13.0));
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Modifiers, Pos2, RawInput, Rect, vec2};

    fn frame(ctx: &Context, events: Vec<Event>, add: impl FnMut(&mut Ui)) -> egui::FullOutput {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 600.0))),
                focused: true,
                events,
                ..Default::default()
            },
            add,
        );
        output.textures_delta.clear();
        output
    }

    #[test]
    fn escape_dismisses_the_dialog() {
        let ctx = Context::default();
        let mut dismissed = false;
        frame(
            &ctx,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            |ui| {
                let response = Dialog::new("Delete note").show(ui.ctx(), |ui| {
                    ui.label("This cannot be undone.");
                });
                dismissed = response.dismissed;
            },
        );
        assert!(dismissed);
    }

    #[test]
    fn dialog_renders_without_action_by_default() {
        let ctx = Context::default();
        let mut response = DialogResponse::default();
        frame(&ctx, vec![], |ui| {
            response = confirm_dialog(ui.ctx(), "Quit?", "Unsaved changes will be lost.", "Quit");
        });
        assert!(!response.closed());
    }

    #[test]
    fn dialog_width_is_clamped() {
        assert_eq!(Dialog::new("T").width(10.0).width, 200.0);
        assert_eq!(Dialog::new("T").width(900.0).width, 640.0);
        assert_eq!(Dialog::new("T").width(320.0).width, 320.0);
    }
}
