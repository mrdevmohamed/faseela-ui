//! Shared UI foundations for native and WebAssembly Faseela applications.
//!
//! Application-specific state and business logic should remain outside this crate.
//! Widgets expose focused APIs and use egui primitives so applications can compose them.

#![forbid(unsafe_code)]

pub mod app;
pub mod buttons;
pub mod commands;
pub mod context;
pub mod dialogs;
pub mod direction;
pub mod dock;
pub mod extensions;
pub mod forms;
pub mod icons;
pub mod layout;
pub mod lifecycle;
pub mod menus;
pub mod navigation;
pub mod palette;
pub mod prelude;
pub mod router;
pub mod shortcuts;
pub mod state;
pub mod store;
pub mod tabs;
pub mod text;
pub mod theme;
pub mod toasts;
pub mod widgets;

pub use egui;
