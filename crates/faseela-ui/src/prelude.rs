//! The most commonly used Faseela UI types, for `use faseela_ui::prelude::*;`.
//!
//! Importing the prelude does not change behavior; every item is also
//! available at its full module path.
pub use crate::{
    app::{AppSettings, Shell, ShellSection, ShellState},
    buttons::{Button, ButtonVariant, ControlSize, IconButton},
    commands::CommandBus,
    context::AppContext,
    dialogs::{Dialog, DialogResponse},
    direction::Direction,
    dock::{DockSide, DockState},
    extensions::{Extension, ExtensionRegistry},
    forms::{Checkbox, RadioGroup, SearchField, Select, Switch, TextField},
    icons::Icon,
    lifecycle::{CloseDecision, Lifecycle, LifecyclePhase},
    menus::{Menu, MenuBar, MenuEntry, MenuItem},
    navigation::{Breadcrumb, ButtonGroup, SegmentedControl},
    palette::{CommandPalette, PaletteItem},
    router::{Route, Router},
    shortcuts::{Shortcut, ShortcutRegistry, format_shortcut, parse_shortcut},
    state::AppState,
    store::Store,
    theme::{ThemePreset, ThemeTokens},
    toasts::{Toast, ToastTone, Toasts},
    widgets::{Badge, BadgeTone, Card, EmptyState, ProgressBar, SectionHeader, StatusIndicator},
};
