//! Application lifecycle: a small state machine for startup, running,
//! and shutdown.
//!
//! A [`Lifecycle`] tracks where the application is — [`LifecyclePhase`]
//! — and whether it has unsaved changes. The application drives it: call
//! [`Lifecycle::start`] once the first frame is ready, and ask
//! [`Lifecycle::request_close`] when the window (or a quit command) asks to
//! close. The answer is a [`CloseDecision`]: close now, ask the user first
//! (unsaved changes), or ignore the request.
//!
//! ```
//! use faseela_ui::lifecycle::{CloseDecision, Lifecycle, LifecyclePhase};
//!
//! let mut lifecycle = Lifecycle::new();
//! assert_eq!(lifecycle.phase(), LifecyclePhase::Starting);
//!
//! assert!(lifecycle.start());
//! assert_eq!(lifecycle.phase(), LifecyclePhase::Running);
//!
//! // No unsaved changes: a close request is allowed straight away.
//! assert_eq!(lifecycle.request_close(), CloseDecision::Close);
//! assert_eq!(lifecycle.phase(), LifecyclePhase::Closed);
//! ```
//!
//! The library never closes a window itself: it only decides. The
//! application shows the confirmation dialog (see [`crate::dialogs`]),
//! persists its state, and then closes the window — for example with
//! `ViewportCommand::Close` in an `eframe` application. There is
//! deliberately no background work, no crash recovery, and no update
//! mechanism here: lifecycle is the phase and the close decision, nothing
//! more.

/// Where the application is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecyclePhase {
    /// Loading, before the first frame is shown.
    Starting,
    /// Normal operation.
    Running,
    /// A close was requested and is awaiting confirmation.
    Closing,
    /// The application has finished shutting down.
    Closed,
}

/// What a close request should do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseDecision {
    /// Proceed with closing now.
    Close,
    /// Ask the user first (there are unsaved changes).
    Confirm,
    /// Do not close (already closing, or already closed).
    Ignore,
}

/// The lifecycle of one application: its phase and its unsaved-changes
/// flag. The application owns one instance and drives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lifecycle {
    phase: LifecyclePhase,
    dirty: bool,
}

impl Default for Lifecycle {
    fn default() -> Self {
        Self::new()
    }
}

impl Lifecycle {
    /// A lifecycle that has not started yet, with no unsaved changes.
    pub fn new() -> Self {
        Self {
            phase: LifecyclePhase::Starting,
            dirty: false,
        }
    }

    /// The current phase.
    pub fn phase(&self) -> LifecyclePhase {
        self.phase
    }

    /// Whether the application is running normally.
    pub fn is_running(&self) -> bool {
        self.phase == LifecyclePhase::Running
    }

    /// Whether the application has unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Mark the application as having unsaved changes.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Mark the application as having no unsaved changes.
    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }

    /// Move from [`LifecyclePhase::Starting`] to [`LifecyclePhase::Running`].
    /// Returns whether the phase changed (only the first call does).
    pub fn start(&mut self) -> bool {
        if self.phase == LifecyclePhase::Starting {
            self.phase = LifecyclePhase::Running;
            true
        } else {
            false
        }
    }

    /// A close was requested (window close button, quit command).
    ///
    /// - [`LifecyclePhase::Starting`]: closes straight away — nothing is
    ///   shown yet, so there is nothing to confirm.
    /// - [`LifecyclePhase::Running`] without unsaved changes: closes.
    /// - [`LifecyclePhase::Running`] with unsaved changes: moves to
    ///   [`LifecyclePhase::Closing`] and answers [`CloseDecision::Confirm`]
    ///   — the application should ask the user, then call
    ///   [`Lifecycle::confirm_close`] or [`Lifecycle::cancel_close`].
    /// - [`LifecyclePhase::Closing`]: answers [`CloseDecision::Confirm`]
    ///   again — the dialog is already up.
    /// - [`LifecyclePhase::Closed`]: answers [`CloseDecision::Ignore`].
    pub fn request_close(&mut self) -> CloseDecision {
        match self.phase {
            LifecyclePhase::Starting => {
                self.phase = LifecyclePhase::Closed;
                CloseDecision::Close
            }
            LifecyclePhase::Running => {
                if self.dirty {
                    self.phase = LifecyclePhase::Closing;
                    CloseDecision::Confirm
                } else {
                    self.phase = LifecyclePhase::Closed;
                    CloseDecision::Close
                }
            }
            LifecyclePhase::Closing => CloseDecision::Confirm,
            LifecyclePhase::Closed => CloseDecision::Ignore,
        }
    }

    /// The user confirmed the close dialog. Moves from
    /// [`LifecyclePhase::Closing`] to [`LifecyclePhase::Closed`] and returns
    /// whether it did (only while closing).
    pub fn confirm_close(&mut self) -> bool {
        if self.phase == LifecyclePhase::Closing {
            self.phase = LifecyclePhase::Closed;
            true
        } else {
            false
        }
    }

    /// The user cancelled the close dialog. Moves from
    /// [`LifecyclePhase::Closing`] back to [`LifecyclePhase::Running`].
    /// Returns whether it did (only while closing).
    pub fn cancel_close(&mut self) -> bool {
        if self.phase == LifecyclePhase::Closing {
            self.phase = LifecyclePhase::Running;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_starts_then_runs() {
        let mut lifecycle = Lifecycle::new();
        assert_eq!(lifecycle.phase(), LifecyclePhase::Starting);
        assert!(!lifecycle.is_running());
        assert!(!lifecycle.is_dirty());

        assert!(lifecycle.start());
        assert_eq!(lifecycle.phase(), LifecyclePhase::Running);
        assert!(lifecycle.is_running());
        // Starting is a one-way door.
        assert!(!lifecycle.start());
        assert_eq!(lifecycle.phase(), LifecyclePhase::Running);
    }

    #[test]
    fn lifecycle_clean_close_goes_straight_to_closed() {
        let mut lifecycle = Lifecycle::new();
        lifecycle.start();
        assert_eq!(lifecycle.request_close(), CloseDecision::Close);
        assert_eq!(lifecycle.phase(), LifecyclePhase::Closed);
        // Further requests are ignored; confirms and cancels do nothing.
        assert_eq!(lifecycle.request_close(), CloseDecision::Ignore);
        assert!(!lifecycle.confirm_close());
        assert!(!lifecycle.cancel_close());
        assert_eq!(lifecycle.phase(), LifecyclePhase::Closed);
    }

    #[test]
    fn lifecycle_dirty_close_asks_first() {
        let mut lifecycle = Lifecycle::new();
        lifecycle.start();
        lifecycle.mark_dirty();
        assert!(lifecycle.is_dirty());

        assert_eq!(lifecycle.request_close(), CloseDecision::Confirm);
        assert_eq!(lifecycle.phase(), LifecyclePhase::Closing);
        // Asking again while the dialog is up answers Confirm again.
        assert_eq!(lifecycle.request_close(), CloseDecision::Confirm);

        // Cancelling goes back to running, still dirty.
        assert!(lifecycle.cancel_close());
        assert_eq!(lifecycle.phase(), LifecyclePhase::Running);
        assert!(lifecycle.is_dirty());

        // Saving clears the flag, and the next request closes at once.
        lifecycle.mark_clean();
        assert_eq!(lifecycle.request_close(), CloseDecision::Close);
        assert_eq!(lifecycle.phase(), LifecyclePhase::Closed);
    }

    #[test]
    fn lifecycle_confirm_close_finishes_shutdown() {
        let mut lifecycle = Lifecycle::new();
        lifecycle.start();
        lifecycle.mark_dirty();
        assert_eq!(lifecycle.request_close(), CloseDecision::Confirm);
        assert!(lifecycle.confirm_close());
        assert_eq!(lifecycle.phase(), LifecyclePhase::Closed);
        // Confirming outside Closing does nothing.
        assert!(!lifecycle.confirm_close());
    }

    #[test]
    fn lifecycle_close_during_startup_closes_at_once() {
        let mut lifecycle = Lifecycle::new();
        assert_eq!(lifecycle.request_close(), CloseDecision::Close);
        assert_eq!(lifecycle.phase(), LifecyclePhase::Closed);
    }

    #[test]
    fn lifecycle_default_is_starting_and_clean() {
        let lifecycle = Lifecycle::default();
        assert_eq!(lifecycle.phase(), LifecyclePhase::Starting);
        assert!(!lifecycle.is_dirty());
    }
}
