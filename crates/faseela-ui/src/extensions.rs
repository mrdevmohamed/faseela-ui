//! Extensions (add-ons) for Faseela applications.
//!
//! An [`Extension`] is a small unit of application behavior: it can add
//! sidebar sections, handle commands the application drains, render its
//! own content, and run setup/teardown — all through the shared
//! [`AppContext`]. The application owns an [`ExtensionRegistry`], registers
//! extensions into it, and lets it aggregate sections, offer commands to
//! extensions, and render the selected extension section.
//!
//! Extensions never touch application state directly. They read and write
//! the shared [`Store`](crate::store::Store), dispatch commands on the
//! [`CommandBus`](crate::commands::CommandBus), navigate with the
//! [`Router`](crate::router::Router), and report with
//! [`Toasts`](crate::toasts::Toasts) — everything through the context they
//! are handed. That is the whole contract: an extension is a trait
//! implementation plus a registration, nothing else to wire.
//!
//! ```
//! use faseela_ui::{
//!     app::ShellSection,
//!     commands::CommandBus,
//!     context::AppContext,
//!     extensions::{Extension, ExtensionRegistry},
//!     router::Router,
//!     state::AppState,
//!     store::Store,
//!     toasts::Toasts,
//! };
//!
//! struct Hello;
//! impl Extension<String> for Hello {
//!     fn id(&self) -> &str {
//!         "hello"
//!     }
//!     fn name(&self) -> &str {
//!         "Hello"
//!     }
//!     fn sections(&self) -> Vec<ShellSection<'static>> {
//!         vec![ShellSection::new("Hello").id("hello")]
//!     }
//! }
//!
//! let mut router = Router::new("/");
//! let mut commands: CommandBus<String> = CommandBus::new();
//! let mut toasts = Toasts::new();
//! let mut store = Store::new();
//! let mut state = AppState::new();
//! let mut registry = ExtensionRegistry::new();
//! registry.register(Hello);
//! assert_eq!(registry.len(), 1);
//! assert_eq!(registry.ids(), vec!["hello"]);
//! assert_eq!(registry.sections().len(), 1);
//!
//! let mut ctx = AppContext::new(
//!     &mut router,
//!     &mut commands,
//!     &mut toasts,
//!     &mut store,
//!     &mut state,
//! );
//! registry.load_all(&mut ctx);
//! ```

use crate::{app::ShellSection, context::AppContext};
use egui::Ui;

/// One add-on for a Faseela application.
///
/// Every method has a default that does nothing, so an extension only
/// implements what it needs. `C` is the application's command type, the
/// same one its [`CommandBus`](crate::commands::CommandBus) carries.
pub trait Extension<C> {
    /// Stable id, used to select and unregister the extension. Never
    /// changes for the same extension.
    fn id(&self) -> &str;

    /// Human-readable name, shown in extension lists.
    fn name(&self) -> &str;

    /// Sidebar sections this extension adds. The application shows them
    /// after its own sections and renders the selected one through
    /// [`Extension::render`].
    fn sections(&self) -> Vec<ShellSection<'static>> {
        Vec::new()
    }

    /// Setup, run once when the application loads extensions. Use the
    /// context to seed store values, register initial state, or report
    /// readiness with a toast.
    fn on_load(&mut self, _ctx: &mut AppContext<'_, C>) {}

    /// Teardown, run when the extension is unregistered or when the
    /// application unloads all extensions.
    fn on_unload(&mut self, _ctx: &mut AppContext<'_, C>) {}

    /// Handle a command the application drained. Return `true` when the
    /// command was handled; the registry offers the command to extensions
    /// in registration order and stops at the first that handles it.
    fn on_command(&mut self, _command: &C, _ctx: &mut AppContext<'_, C>) -> bool {
        false
    }

    /// Render this extension's content for the currently selected section.
    /// The application calls this only for sections this extension
    /// contributed.
    fn render(&mut self, _ui: &mut Ui, _ctx: &mut AppContext<'_, C>) {}
}

/// The application's registered extensions, in registration order.
pub struct ExtensionRegistry<C> {
    extensions: Vec<Box<dyn Extension<C>>>,
}

impl<C> Default for ExtensionRegistry<C> {
    fn default() -> Self {
        Self {
            extensions: Vec::new(),
        }
    }
}

impl<C> ExtensionRegistry<C> {
    /// An empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add an extension. Register before [`ExtensionRegistry::load_all`]
    /// so it receives `on_load`; an extension registered later misses that
    /// call and the application should load it explicitly.
    pub fn register(&mut self, extension: impl Extension<C> + 'static) {
        self.extensions.push(Box::new(extension));
    }

    /// Remove the extension with this `id`, running its `on_unload`.
    /// Returns whether one was present.
    pub fn unregister(&mut self, id: &str, ctx: &mut AppContext<'_, C>) -> bool {
        let Some(position) = self.extensions.iter().position(|ext| ext.id() == id) else {
            return false;
        };
        let mut extension = self.extensions.remove(position);
        extension.on_unload(ctx);
        true
    }

    /// The number of registered extensions.
    pub fn len(&self) -> usize {
        self.extensions.len()
    }

    /// Whether any extension is registered.
    pub fn is_empty(&self) -> bool {
        self.extensions.is_empty()
    }

    /// The ids of the registered extensions, in registration order.
    pub fn ids(&self) -> Vec<&str> {
        self.extensions.iter().map(|ext| ext.id()).collect()
    }

    /// All sections contributed by all extensions, in registration order.
    pub fn sections(&self) -> Vec<ShellSection<'static>> {
        self.extensions
            .iter()
            .flat_map(|ext| ext.sections())
            .collect()
    }

    /// Run `on_load` on every registered extension, in order.
    pub fn load_all(&mut self, ctx: &mut AppContext<'_, C>) {
        for extension in &mut self.extensions {
            extension.on_load(&mut *ctx);
        }
    }

    /// Run `on_unload` on every registered extension, in reverse order.
    pub fn unload_all(&mut self, ctx: &mut AppContext<'_, C>) {
        for extension in self.extensions.iter_mut().rev() {
            extension.on_unload(&mut *ctx);
        }
    }

    /// Offer a drained command to extensions in registration order.
    /// Returns whether any extension handled it.
    pub fn handle_command(&mut self, command: &C, ctx: &mut AppContext<'_, C>) -> bool {
        for extension in &mut self.extensions {
            if extension.on_command(command, &mut *ctx) {
                return true;
            }
        }
        false
    }

    /// Render the extension that contributed the section with this `id`.
    /// Returns whether one was found.
    pub fn render(&mut self, id: &str, ui: &mut Ui, ctx: &mut AppContext<'_, C>) -> bool {
        for extension in &mut self.extensions {
            if extension.sections().iter().any(|section| section.id == id) {
                extension.render(ui, &mut *ctx);
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        commands::CommandBus, router::Router, state::AppState, store::Store, toasts::Toasts,
    };

    /// A test extension that records lifecycle calls in the shared store
    /// and handles one command.
    struct Recorder;

    impl Extension<String> for Recorder {
        fn id(&self) -> &str {
            "recorder"
        }

        fn name(&self) -> &str {
            "Recorder"
        }

        fn sections(&self) -> Vec<ShellSection<'static>> {
            vec![
                ShellSection::new("Recorded")
                    .id("recorded")
                    .icon(crate::icons::Icon::Pencil),
                ShellSection::new("Second").id("second"),
            ]
        }

        fn on_load(&mut self, ctx: &mut AppContext<'_, String>) {
            ctx.store.set("recorder.loaded", "yes");
        }

        fn on_unload(&mut self, ctx: &mut AppContext<'_, String>) {
            ctx.store.set("recorder.unloaded", "yes");
        }

        fn on_command(&mut self, command: &String, _ctx: &mut AppContext<'_, String>) -> bool {
            command == "record-me"
        }
    }

    struct Empty;

    impl Extension<String> for Empty {
        fn id(&self) -> &str {
            "empty"
        }

        fn name(&self) -> &str {
            "Empty"
        }
    }

    fn context<'a>(
        router: &'a mut Router,
        commands: &'a mut CommandBus<String>,
        toasts: &'a mut Toasts,
        store: &'a mut Store,
        state: &'a mut AppState,
    ) -> AppContext<'a, String> {
        AppContext::new(router, commands, toasts, store, state)
    }

    #[test]
    fn registry_starts_empty() {
        let registry: ExtensionRegistry<String> = ExtensionRegistry::new();
        assert_eq!(registry.len(), 0);
        assert!(registry.is_empty());
        assert!(registry.ids().is_empty());
        assert!(registry.sections().is_empty());
    }

    #[test]
    fn registry_aggregates_sections_and_ids() {
        let mut registry = ExtensionRegistry::new();
        registry.register(Recorder);
        registry.register(Empty);
        assert_eq!(registry.len(), 2);
        assert_eq!(registry.ids(), vec!["recorder", "empty"]);
        let sections = registry.sections();
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].id, "recorded");
        assert_eq!(sections[1].id, "second");
    }

    #[test]
    fn load_and_unload_run_lifecycle() {
        let mut router = Router::new("/");
        let mut commands = CommandBus::new();
        let mut toasts = Toasts::new();
        let mut store = Store::new();
        let mut state = AppState::new();
        let mut registry = ExtensionRegistry::new();
        registry.register(Recorder);

        let mut ctx = context(
            &mut router,
            &mut commands,
            &mut toasts,
            &mut store,
            &mut state,
        );
        registry.load_all(&mut ctx);
        assert_eq!(ctx.store.get("recorder.loaded"), Some("yes"));

        let mut ctx = context(
            &mut router,
            &mut commands,
            &mut toasts,
            &mut store,
            &mut state,
        );
        registry.unload_all(&mut ctx);
        assert_eq!(ctx.store.get("recorder.unloaded"), Some("yes"));
    }

    #[test]
    fn handle_command_stops_at_first_handler() {
        let mut router = Router::new("/");
        let mut commands = CommandBus::new();
        let mut toasts = Toasts::new();
        let mut store = Store::new();
        let mut state = AppState::new();
        let mut registry = ExtensionRegistry::new();
        registry.register(Recorder);
        registry.register(Empty);

        let mut ctx = context(
            &mut router,
            &mut commands,
            &mut toasts,
            &mut store,
            &mut state,
        );
        assert!(registry.handle_command(&"record-me".to_owned(), &mut ctx));
        assert!(!registry.handle_command(&"unknown".to_owned(), &mut ctx));
    }

    #[test]
    fn unregister_runs_on_unload_and_reports() {
        let mut router = Router::new("/");
        let mut commands = CommandBus::new();
        let mut toasts = Toasts::new();
        let mut store = Store::new();
        let mut state = AppState::new();
        let mut registry = ExtensionRegistry::new();
        registry.register(Recorder);

        let mut ctx = context(
            &mut router,
            &mut commands,
            &mut toasts,
            &mut store,
            &mut state,
        );
        assert!(registry.unregister("recorder", &mut ctx));
        assert_eq!(ctx.store.get("recorder.unloaded"), Some("yes"));
        assert_eq!(registry.len(), 0);
        assert!(!registry.unregister("recorder", &mut ctx));
    }
}
