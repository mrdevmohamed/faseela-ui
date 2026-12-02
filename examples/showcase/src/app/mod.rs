//! Application-owned state and frame orchestration.
mod demos;
mod helpers;
mod navigation;
mod shell;

use eframe::egui::{self, Key, Modifiers, Ui};
use faseela_ui::{
    commands::CommandBus,
    dialogs::Dialog,
    direction::{self, Direction},
    dock::DockState,
    layout::SplitSize,
    lifecycle::Lifecycle,
    menus::{Menu, MenuBar, MenuEntry, MenuItem},
    palette::{CommandPalette, PaletteItem},
    router::Router,
    shortcuts::ShortcutRegistry,
    state::AppState,
    theme::{self, ThemePreset},
    toasts::{Toast, ToastTone, Toasts},
};

/// Demo commands for the command-bus card: dispatched from the buttons,
/// drained once per frame in [`Showcase::show`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DemoCommand {
    Ping,
    Save,
    Delete,
    TogglePalette,
    GoToSection(usize),
}

/// Demo shared state for the app-state card: a counter any part of the app
/// can read or write through `AppState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DemoCounter(pub u32);
use navigation::SECTIONS;
use shell::MOBILE_BREAKPOINT;

pub(crate) struct Showcase {
    rtl: bool,
    selected_section: usize,
    selected_theme: ThemePreset,
    applied_theme: Option<ThemePreset>,
    mobile_nav_open: bool,
    scroll_to_top: bool,
    last_action: String,

    // Form-owned values. The library only reads and proposes changes to these.
    name: String,
    email: String,
    search: String,
    arabic_input: String,
    notifications: bool,
    compact_mode: bool,
    density: usize,
    plan: usize,

    // Component-specific caller-owned state.
    action_selected: bool,
    bookmarked: bool,
    nav_segment: usize,
    nav_group: usize,
    nav_tab: usize,
    breadcrumb_last: Option<usize>,
    split_axis: usize,
    split_size: Option<SplitSize>,
    dock: DockState,
    last_command: Option<usize>,
    progress: f32,
    show_loading: bool,
    keyboard_review: bool,
    toasts: Toasts,
    show_demo_dialog: bool,
    router: Router,
    commands: CommandBus<DemoCommand>,
    command_log: Vec<String>,
    state: AppState,
    lifecycle: Lifecycle,
    lifecycle_note: String,
    palette: CommandPalette,
    show_palette: bool,
    shortcuts: ShortcutRegistry<DemoCommand>,
}

impl Default for Showcase {
    fn default() -> Self {
        Self {
            rtl: false,
            selected_section: 0,
            selected_theme: std::env::var("FASEELA_THEME")
                .ok()
                .and_then(|value| {
                    value
                        .parse::<usize>()
                        .ok()
                        .map(ThemePreset::from_index)
                        .or_else(|| match value.to_lowercase().as_str() {
                            "midnight" => Some(ThemePreset::Midnight),
                            "forest" => Some(ThemePreset::Forest),
                            "light" => Some(ThemePreset::Light),
                            _ => None,
                        })
                })
                .unwrap_or(ThemePreset::FaseelaDark),
            applied_theme: None,
            mobile_nav_open: false,
            scroll_to_top: false,
            last_action: "Ready — every control below changes real application state.".to_owned(),
            name: String::new(),
            email: String::new(),
            search: String::new(),
            arabic_input: "فسيلة".to_owned(),
            notifications: false,
            compact_mode: false,
            density: 1,
            plan: 1,
            action_selected: false,
            bookmarked: false,
            nav_segment: 0,
            nav_group: 1,
            nav_tab: 0,
            breadcrumb_last: None,
            split_axis: 0,
            split_size: None,
            dock: demos::layout::demo_dock(),
            last_command: None,
            progress: 0.45,
            show_loading: true,
            keyboard_review: false,
            toasts: Toasts::new(),
            show_demo_dialog: false,
            router: Router::new("/"),
            commands: CommandBus::new(),
            command_log: Vec::new(),
            state: AppState::new(),
            lifecycle: Lifecycle::new(),
            lifecycle_note: "Not started yet.".to_owned(),
            palette: CommandPalette::new(vec![
                PaletteItem::new("section:overview", "Go to Overview")
                    .subtitle("Show the overview section")
                    .keywords(["home"]),
                PaletteItem::new("section:navigation", "Go to Navigation")
                    .subtitle("Show the navigation section")
                    .keywords(["router", "state"]),
                PaletteItem::new("section:feedback", "Go to Feedback")
                    .subtitle("Show the feedback section")
                    .keywords(["toasts", "dialogs"]),
                PaletteItem::new("theme", "Toggle theme")
                    .subtitle("Cycle to the next theme preset")
                    .keywords(["dark", "light", "color"]),
                PaletteItem::new("direction", "Toggle direction")
                    .subtitle("Switch left-to-right and right-to-left")
                    .keywords(["rtl", "arabic"]),
                PaletteItem::new("dialog", "Show demo dialog")
                    .subtitle("Open the shared Dialog component")
                    .keywords(["modal", "confirm"]),
            ]),
            show_palette: false,
            shortcuts: {
                let mut shortcuts = ShortcutRegistry::new();
                shortcuts.bind(
                    egui::KeyboardShortcut::new(Modifiers::COMMAND, Key::S),
                    DemoCommand::Save,
                );
                shortcuts.bind(
                    egui::KeyboardShortcut::new(Modifiers::COMMAND, Key::K),
                    DemoCommand::TogglePalette,
                );
                shortcuts
            },
        }
    }
}

impl eframe::App for Showcase {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

impl Showcase {
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        self.sync_theme(ui);

        // Shortcuts are polled once per frame and dispatched as commands,
        // so they go through the same drain loop as every other action.
        if let Some(command) = self.shortcuts.poll(ui.ctx()) {
            self.commands.dispatch(command);
        }
        // The menu bar renders at the top of the window, before the
        // shell, so the shell lays out below it. No panel is needed: the
        // shell is plain layout inside this Ui, not an egui panel, so the
        // bar takes a strip at the top and the shell flows below it. A
        // click in the bar dispatches the item's command like any other
        // action.
        if let Some(id) = Self::demo_menus().show(ui) {
            match id.as_str() {
                "ping" => self.commands.dispatch(DemoCommand::Ping),
                "save" => self.commands.dispatch(DemoCommand::Save),
                "delete" => self.commands.dispatch(DemoCommand::Delete),
                "palette" => self.commands.dispatch(DemoCommand::TogglePalette),
                "section:overview" => {
                    self.commands.dispatch(DemoCommand::GoToSection(0));
                }
                "section:navigation" => {
                    self.commands.dispatch(DemoCommand::GoToSection(4));
                }
                "section:feedback" => {
                    self.commands.dispatch(DemoCommand::GoToSection(6));
                }
                _ => {}
            }
        }

        let available = ui.available_size();
        let tokens = theme::active_tokens(ui.ctx());
        // The WebAssembly canvas is transparent; always paint the themed background.
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, tokens.background);
        direction::apply(
            ui.ctx(),
            if self.rtl {
                Direction::Rtl
            } else {
                Direction::Ltr
            },
        );
        ui.set_min_size(available);
        ui.set_max_width(available.x);

        if available.x < MOBILE_BREAKPOINT {
            self.mobile_shell(ui, available);
        } else {
            self.desktop_shell(ui, available);
        }

        if self.show_demo_dialog {
            let response =
                Dialog::new("Demo dialog")
                    .primary_label("Confirm")
                    .show(ui.ctx(), |ui| {
                        ui.label("This dialog is the shared faseela-ui Dialog component.");
                    });
            if response.confirmed {
                self.show_demo_dialog = false;
                self.last_action = "Demo dialog confirmed.".to_owned();
                self.toasts
                    .push(Toast::new(ToastTone::Success, "Dialog confirmed"));
            } else if response.dismissed {
                self.show_demo_dialog = false;
                self.last_action = "Demo dialog dismissed.".to_owned();
            }
        }
        if self.show_palette {
            let response = self.palette.show(ui.ctx());
            if let Some(id) = response.selected {
                self.show_palette = false;
                self.run_palette_command(&id);
            }
            if response.dismissed {
                self.show_palette = false;
            }
        }
        // Drain dispatched commands once per frame, in order, and keep the
        // last five in the log the command-bus card shows.
        for command in self.commands.drain() {
            self.command_log.push(format!("{command:?}"));
            if self.command_log.len() > 5 {
                self.command_log.remove(0);
            }
            if command == DemoCommand::TogglePalette {
                self.show_palette = !self.show_palette;
                if self.show_palette {
                    self.palette.clear_query();
                }
            }
            if let DemoCommand::GoToSection(index) = command {
                self.select_section(index);
            }
        }
        self.toasts.show(ui.ctx());
    }

    fn sync_theme(&mut self, ui: &mut Ui) {
        if self.applied_theme != Some(self.selected_theme) {
            theme::apply_preset(ui.ctx(), self.selected_theme);
            // Ui styles are cached when the Ui is created, before App::ui runs.
            ui.reset_style();
            self.applied_theme = Some(self.selected_theme);
            ui.ctx().request_repaint();
        }
    }

    /// The showcase's menu bar, rebuilt every frame. The feedback card
    /// lists these same menus, so the two never drift apart.
    pub(crate) fn demo_menus() -> MenuBar {
        MenuBar::new(vec![
            Menu::new(
                "Demo",
                vec![
                    MenuEntry::Item(MenuItem::new("ping", "Ping")),
                    MenuEntry::Item(MenuItem::new("save", "Save")),
                    MenuEntry::Item(MenuItem::new("delete", "Delete")),
                    MenuEntry::Separator,
                    MenuEntry::Item(MenuItem::new("palette", "Command palette")),
                ],
            ),
            Menu::new(
                "View",
                vec![
                    MenuEntry::Item(MenuItem::new("section:overview", "Go to Overview")),
                    MenuEntry::Item(MenuItem::new("section:navigation", "Go to Navigation")),
                    MenuEntry::Item(MenuItem::new("section:feedback", "Go to Feedback")),
                ],
            ),
        ])
    }

    /// Run the palette item with this id.
    fn run_palette_command(&mut self, id: &str) {
        match id {
            "section:overview" => self.selected_section = 0,
            "section:navigation" => self.selected_section = 4,
            "section:feedback" => self.selected_section = 6,
            "theme" => {
                self.selected_theme = self.selected_theme.next();
                self.last_action = format!("Theme set to {:?}.", self.selected_theme);
                return;
            }
            "direction" => {
                self.rtl = !self.rtl;
                self.last_action = format!(
                    "Direction set to {}.",
                    if self.rtl {
                        "right-to-left"
                    } else {
                        "left-to-right"
                    }
                );
                return;
            }
            "dialog" => {
                self.show_demo_dialog = true;
                self.last_action = "Demo dialog opened.".to_owned();
                return;
            }
            _ => {}
        }
        self.last_action = format!("Palette ran “{id}”.");
    }

    fn select_section(&mut self, index: usize) {
        let index = index.min(SECTIONS.len() - 1);
        if index != self.selected_section {
            self.scroll_to_top = true;
        }
        self.selected_section = index;
        self.mobile_nav_open = false;
    }
}

#[cfg(test)]
mod tests;
