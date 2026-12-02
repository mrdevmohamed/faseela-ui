//! The shared handle an application and its extensions work through.
//!
//! An [`AppContext`] is a borrowed view over the pieces the application
//! owns: the [`Router`], the [`CommandBus`], the [`Toasts`], the
//! [`Store`], and the [`AppState`]. The application builds one wherever an
//! extension needs it — when
//! loading extensions, handling a command, or rendering an extension
//! section — instead of passing four separate arguments. The application
//! keeps owning the pieces; the context only borrows them for the call.

use crate::{commands::CommandBus, router::Router, state::AppState, store::Store, toasts::Toasts};

/// A borrowed view over the shared application pieces.
///
/// Construct it from the application's owned pieces:
///
/// ```rust
/// use faseela_ui::{
///     commands::CommandBus, context::AppContext, router::Router, state::AppState,
///     store::Store, toasts::Toasts,
/// };
///
/// let mut router = Router::new("/");
/// let mut commands: CommandBus<String> = CommandBus::new();
/// let mut toasts = Toasts::new();
/// let mut store = Store::new();
/// let mut state = AppState::new();
/// let mut ctx = AppContext::new(
///     &mut router,
///     &mut commands,
///     &mut toasts,
///     &mut store,
///     &mut state,
/// );
/// ctx.toasts.push(faseela_ui::toasts::Toast::new(
///     faseela_ui::toasts::ToastTone::Info,
///     "Context ready",
/// ));
/// ```
pub struct AppContext<'a, C> {
    /// Navigation: the current route and its history.
    pub router: &'a mut Router,
    /// Commands: dispatch here, drain at the application's drain site.
    pub commands: &'a mut CommandBus<C>,
    /// Feedback: push a toast to report a result.
    pub toasts: &'a mut Toasts,
    /// Shared data: typed key/value storage, also how extensions and the
    /// application share data.
    pub store: &'a mut Store,
    /// Shared state: live typed values, one per type, with a version
    /// counter for change detection.
    pub state: &'a mut AppState,
}

impl<'a, C> AppContext<'a, C> {
    /// Bundle the application's owned pieces into one handle.
    pub fn new(
        router: &'a mut Router,
        commands: &'a mut CommandBus<C>,
        toasts: &'a mut Toasts,
        store: &'a mut Store,
        state: &'a mut AppState,
    ) -> Self {
        Self {
            router,
            commands,
            toasts,
            store,
            state,
        }
    }
}
