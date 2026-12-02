//! The most commonly used Faseela UI types, for `use faseela_ui::prelude::*;`.
//!
//! Importing the prelude does not change behavior; every item is also
//! available at its full module path.
pub use crate::{
    app::{AppSettings, Shell, ShellSection, ShellState},
    buttons::{Button, ButtonVariant, ControlSize, IconButton},
    dialogs::{Dialog, DialogResponse},
    direction::Direction,
    forms::{Checkbox, RadioGroup, SearchField, Select, Switch, TextField},
    navigation::{Breadcrumb, ButtonGroup, SegmentedControl},
    router::{Route, Router},
    theme::{ThemePreset, ThemeTokens},
    toasts::{Toast, ToastTone, Toasts},
    widgets::{Badge, BadgeTone, Card, EmptyState, ProgressBar, SectionHeader, StatusIndicator},
};
