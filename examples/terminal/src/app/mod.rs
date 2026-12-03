//! Faseela Terminal: a small terminal-style application built only from
//! faseela-ui's public APIs.
//!
//! It is a simulated terminal, not a PTY: the commands are interpreted by
//! the app itself ([`interpret`]), so it runs identically natively and in
//! the browser. It exercises the same pieces as the notes and tasks
//! examples — the [`Shell`] frame with theme/direction settings,
//! [`Dialog`] confirmation, [`Toasts`] feedback, [`Router`] navigation
//! between the Terminal / History views, a [`CommandBus`] so view code
//! dispatches commands instead of mutating state, a [`Store`] holding the
//! transcript and command history, an [`AppState`] holding the live
//! statistics the [`SessionExtension`] shows, and an
//! [`ExtensionRegistry`] the application loads that extension into. A
//! [`Lifecycle`] tracks the application's phase and its unsaved changes,
//! and the window close goes through it. The transcript and history are
//! stored with a hand-rolled tab-separated encoding (see
//! [`encode_transcript`] / [`decode_transcript`]); there is no database
//! and no new dependency.
use eframe::egui::{self, Id, Key, KeyboardShortcut, Modifiers, RichText, Ui};
use faseela_ui::{
    app::{AppSettings, Shell, ShellSection, ShellState},
    buttons::{Button, ButtonVariant, ControlSize},
    commands::CommandBus,
    context::AppContext,
    dialogs::Dialog,
    direction,
    extensions::{Extension, ExtensionRegistry},
    forms::TextField,
    icons::Icon,
    lifecycle::{CloseDecision, Lifecycle, LifecyclePhase},
    menus::{Menu, MenuBar, MenuEntry, MenuItem},
    palette::{CommandPalette, PaletteItem},
    router::Router,
    shortcuts::ShortcutRegistry,
    state::AppState,
    store::Store,
    theme::{self, ThemePreset},
    toasts::{Toast, ToastTone, Toasts},
    widgets::{Card, EmptyState, SectionHeader},
};

const STORAGE_KEY: &str = "faseela-terminal-v1";
const INPUT_ID: &str = "terminal-input";
const MAX_TRANSCRIPT_LINES: usize = 200;
const MAX_HISTORY_ENTRIES: usize = 50;

/// What a transcript line is: an echoed command, normal output, an error,
/// or informational text (welcome, hints).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Command,
    Output,
    Error,
    Info,
}

impl LineKind {
    fn code(self) -> &'static str {
        match self {
            Self::Command => "c",
            Self::Output => "o",
            Self::Error => "e",
            Self::Info => "i",
        }
    }

    fn from_code(code: &str) -> Self {
        match code {
            "c" => Self::Command,
            "e" => Self::Error,
            "i" => Self::Info,
            _ => Self::Output,
        }
    }
}

/// One line of the transcript: application-owned data, not library state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub kind: LineKind,
}

impl Line {
    fn new(text: impl Into<String>, kind: LineKind) -> Self {
        Self {
            text: text.into(),
            kind,
        }
    }
}

/// A side effect [`interpret`] asks the application to perform. The
/// interpreter itself stays pure: it only describes the effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermAction {
    /// Empty the transcript.
    Clear,
    /// Apply this theme preset.
    SetTheme(ThemePreset),
}

/// The commands the terminal understands. `help` prints this table.
const COMMANDS: &[(&str, &str)] = &[
    ("help", "List the commands"),
    ("echo <text>", "Print text back"),
    ("clear", "Clear the screen"),
    ("history", "List the commands you ran"),
    (
        "theme [name]",
        "Show themes, or switch to light, dark, midnight, forest",
    ),
    ("whoami", "Print the live user name"),
    ("about", "About this terminal"),
    ("version", "Print the version"),
];

/// Interpret one input line. Returns the lines to append to the transcript
/// (the echoed command first, unless the command is `clear`) and an
/// optional action for the application to perform. Pure: no I/O, no state.
pub fn interpret(input: &str, history: &[String]) -> (Vec<Line>, Option<TermAction>) {
    let trimmed = input.trim();
    let mut words = trimmed.split_whitespace();
    let Some(command) = words.next() else {
        return (Vec::new(), None);
    };
    let args: Vec<&str> = words.collect();
    match command {
        "clear" => (Vec::new(), Some(TermAction::Clear)),
        "help" => {
            let mut lines = vec![Line::new(format!("$ {trimmed}"), LineKind::Command)];
            lines.push(Line::new("Commands:", LineKind::Info));
            for (name, description) in COMMANDS {
                lines.push(Line::new(
                    format!("  {name:<14}{description}"),
                    LineKind::Output,
                ));
            }
            (lines, None)
        }
        "echo" => (
            vec![
                Line::new(format!("$ {trimmed}"), LineKind::Command),
                Line::new(args.join(" "), LineKind::Output),
            ],
            None,
        ),
        "history" => {
            let mut lines = vec![Line::new(format!("$ {trimmed}"), LineKind::Command)];
            if history.is_empty() {
                lines.push(Line::new("No commands yet.", LineKind::Info));
            } else {
                for (index, entry) in history.iter().enumerate() {
                    lines.push(Line::new(
                        format!("  {}  {entry}", index + 1),
                        LineKind::Output,
                    ));
                }
            }
            (lines, None)
        }
        "theme" => match args.first() {
            None => {
                let mut lines = vec![Line::new(format!("$ {trimmed}"), LineKind::Command)];
                lines.push(Line::new(
                    "Themes: light, dark, midnight, forest — run `theme <name>` to switch.",
                    LineKind::Output,
                ));
                (lines, None)
            }
            Some(name) => match preset_from_name(name) {
                Some(preset) => (
                    vec![
                        Line::new(format!("$ {trimmed}"), LineKind::Command),
                        Line::new(format!("Theme: {}", preset.label()), LineKind::Output),
                    ],
                    Some(TermAction::SetTheme(preset)),
                ),
                None => (
                    vec![
                        Line::new(format!("$ {trimmed}"), LineKind::Command),
                        Line::new(
                            format!("Unknown theme: {name} — try light, dark, midnight, forest."),
                            LineKind::Error,
                        ),
                    ],
                    None,
                ),
            },
        },
        "whoami" => (
            vec![
                Line::new(format!("$ {trimmed}"), LineKind::Command),
                Line::new("faseela", LineKind::Output),
            ],
            None,
        ),
        "about" => (
            vec![
                Line::new(format!("$ {trimmed}"), LineKind::Command),
                Line::new(
                    "Faseela Terminal — a demo terminal built with faseela-ui.",
                    LineKind::Output,
                ),
                Line::new(
                    "It interprets its own commands, so it runs the same natively and in the browser.",
                    LineKind::Output,
                ),
            ],
            None,
        ),
        "version" => (
            vec![
                Line::new(format!("$ {trimmed}"), LineKind::Command),
                Line::new("Faseela Terminal 0.18 (faseela-ui 0.18)", LineKind::Output),
            ],
            None,
        ),
        _ => (
            vec![
                Line::new(format!("$ {trimmed}"), LineKind::Command),
                Line::new(
                    format!("command not found: {command} — try 'help'."),
                    LineKind::Error,
                ),
            ],
            None,
        ),
    }
}

/// Match a theme name typed at the prompt: `light`, `dark`, `midnight`,
/// `forest` (case-insensitive, `dark` means the Faseela dark preset).
fn preset_from_name(name: &str) -> Option<ThemePreset> {
    match name.to_lowercase().as_str() {
        "light" => Some(ThemePreset::Light),
        "dark" | "faseela-dark" | "faseela dark" => Some(ThemePreset::FaseelaDark),
        "midnight" => Some(ThemePreset::Midnight),
        "forest" => Some(ThemePreset::Forest),
        _ => None,
    }
}

/// Step through the command history with the arrow keys. `index` is the
/// entry currently shown, or `None` when the input holds fresh text.
/// Up moves to an older entry (the last one first); Down moves to a newer
/// one, and past the newest returns to fresh text.
pub fn history_step(history: &[String], index: &mut Option<usize>, up: bool) -> Option<String> {
    if history.is_empty() {
        return None;
    }
    let next = match (*index, up) {
        (None, true) => Some(history.len() - 1),
        (Some(0), true) => Some(0),
        (Some(i), true) => Some(i - 1),
        (None, false) => None,
        (Some(i), false) => {
            if i + 1 >= history.len() {
                None
            } else {
                Some(i + 1)
            }
        }
    };
    *index = next;
    next.map(|i| history[i].clone())
}

/// Which view the router shows. The route is the source of truth:
/// `/terminal`, `/history`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum TermView {
    #[default]
    Terminal,
    History,
}

impl TermView {
    fn path(self) -> &'static str {
        match self {
            Self::Terminal => "/terminal",
            Self::History => "/history",
        }
    }

    /// The shell section index that shows this view.
    fn section_index(self) -> usize {
        match self {
            Self::Terminal => 0,
            Self::History => 1,
        }
    }

    fn from_path(path: &str) -> Self {
        match path {
            "/history" => Self::History,
            _ => Self::Terminal,
        }
    }
}

/// Application commands, dispatched from view code and handled once per
/// frame in `TerminalApp::ui` after the shell draws.
#[derive(Clone, Debug, PartialEq, Eq)]
enum TermCommand {
    /// Run the command currently typed in the input line.
    Execute,
    /// Run the history entry at this index again.
    RunHistory(usize),
    /// Clear the transcript.
    Clear,
    /// Show this view.
    GoTo(TermView),
    /// Open the command palette when it is closed, close it when open.
    TogglePalette,
    /// Show the about toast.
    ShowAbout,
}

pub struct TerminalApp {
    shell: ShellState,
    router: Router,
    commands: CommandBus<TermCommand>,
    store: Store,
    state: AppState,
    lifecycle: Lifecycle,
    palette: CommandPalette,
    show_palette: bool,
    shortcuts: ShortcutRegistry<TermCommand>,
    extensions: ExtensionRegistry<TermCommand>,
    transcript: Vec<Line>,
    input: String,
    history: Vec<String>,
    history_index: Option<usize>,
    show_close_confirm: bool,
    dirty: bool,
    toasts: Toasts,
}

/// Live statistics, kept in the shared [`AppState`] for the
/// [`SessionExtension`] to read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct SessionStats {
    commands_run: usize,
    lines: usize,
    history: usize,
}

/// An example extension: a Session section that reads its numbers from the
/// shared state, which the application keeps up to date.
struct SessionExtension;

impl Extension<TermCommand> for SessionExtension {
    fn id(&self) -> &str {
        "session"
    }

    fn name(&self) -> &str {
        "Session"
    }

    fn sections(&self) -> Vec<ShellSection<'static>> {
        vec![ShellSection::new("Session").id("session").icon(Icon::Chart)]
    }

    fn render(&mut self, ui: &mut Ui, ctx: &mut AppContext<'_, TermCommand>) {
        let stats = ctx.state.get::<SessionStats>().unwrap_or_default();
        Card::new().show(ui, |ui| {
            SectionHeader::new("Session")
                .caption("An example extension: it reads its numbers from the shared state.")
                .show(ui);
            ui.add_space(8.0);
            ui.label(format!(
                "{} command{} run",
                stats.commands_run,
                if stats.commands_run == 1 { "" } else { "s" }
            ));
            ui.add_space(4.0);
            ui.label(format!(
                "{} line{} in the transcript",
                stats.lines,
                if stats.lines == 1 { "" } else { "s" }
            ));
            ui.add_space(4.0);
            ui.label(format!(
                "{} entr{} in history",
                stats.history,
                if stats.history == 1 { "y" } else { "ies" }
            ));
            ui.add_space(8.0);
            ui.label(format!("Current route: {}", ctx.router.current().path()));
            ui.label(format!("State version: {}", ctx.state.version()));
        });
    }
}

/// Recompute the statistics the [`SessionExtension`] reads from the state.
fn update_stats(
    state: &mut AppState,
    transcript: &[Line],
    history: &[String],
    commands_run: usize,
) {
    state.set(SessionStats {
        commands_run,
        lines: transcript.len(),
        history: history.len(),
    });
}

/// The terminal app's keyboard shortcuts: clear the screen, and the palette.
fn default_shortcuts() -> ShortcutRegistry<TermCommand> {
    let mut shortcuts = ShortcutRegistry::new();
    shortcuts.bind(
        KeyboardShortcut::new(Modifiers::COMMAND, Key::L),
        TermCommand::Clear,
    );
    shortcuts.bind(
        KeyboardShortcut::new(Modifiers::COMMAND, Key::K),
        TermCommand::TogglePalette,
    );
    shortcuts
}

/// The terminal app's menu bar, rebuilt every frame.
fn terminal_menu_bar() -> MenuBar {
    MenuBar::new(vec![
        Menu::new(
            "File",
            vec![
                MenuEntry::Item(
                    MenuItem::new("clear", "Clear screen")
                        .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::L)),
                ),
                MenuEntry::Separator,
                MenuEntry::Item(
                    MenuItem::new("palette", "Command palette")
                        .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::K)),
                ),
            ],
        ),
        Menu::new(
            "View",
            vec![
                MenuEntry::Item(MenuItem::new("terminal", "Terminal")),
                MenuEntry::Item(MenuItem::new("history", "History")),
            ],
        ),
        Menu::new(
            "Help",
            vec![MenuEntry::Item(MenuItem::new(
                "about",
                "About Faseela Terminal",
            ))],
        ),
    ])
}

/// The transcript a fresh install opens with: a welcome, a worked `help`,
/// and a worked `echo`, so the first screen already looks like a session.
fn starter_transcript() -> Vec<Line> {
    let mut lines = vec![
        Line::new(
            "Faseela Terminal 0.18 — built with faseela-ui",
            LineKind::Info,
        ),
        Line::new(
            "Type help to see the commands. Ctrl+L clears the screen.",
            LineKind::Info,
        ),
    ];
    let (mut help_lines, _) = interpret("help", &[]);
    lines.append(&mut help_lines);
    let (mut echo_lines, _) = interpret("echo hello faseela", &[]);
    lines.append(&mut echo_lines);
    lines
}

impl Default for TerminalApp {
    fn default() -> Self {
        let transcript = starter_transcript();
        let mut store = Store::new();
        let mut state = AppState::new();
        update_stats(&mut state, &transcript, &[], 0);
        let mut router = Router::new("/terminal");
        let mut commands = CommandBus::new();
        let mut toasts = Toasts::new();
        let mut extensions = ExtensionRegistry::new();
        extensions.register(SessionExtension);
        {
            let mut ctx = AppContext::new(
                &mut router,
                &mut commands,
                &mut toasts,
                &mut store,
                &mut state,
            );
            extensions.load_all(&mut ctx);
        }
        Self {
            shell: ShellState::default(),
            router,
            commands,
            store,
            state,
            lifecycle: Lifecycle::new(),
            palette: CommandPalette::new(palette_items(&[])),
            show_palette: false,
            shortcuts: default_shortcuts(),
            extensions,
            transcript,
            input: String::new(),
            history: Vec::new(),
            history_index: None,
            show_close_confirm: false,
            dirty: false,
            toasts,
        }
    }
}

impl TerminalApp {
    /// Load saved state from `eframe` storage, falling back to the starter
    /// transcript when nothing was saved yet. The store holds the
    /// transcript under `transcript`, the history under `history`, and the
    /// theme/direction settings under `settings`.
    pub fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        let mut store = storage
            .and_then(|storage| storage.get_string(STORAGE_KEY))
            .map(|saved| Store::decode(&saved))
            .unwrap_or_default();
        let transcript = store
            .get("transcript")
            .map(decode_transcript)
            .filter(|lines| !lines.is_empty());
        let Some(transcript) = transcript else {
            return Self::default();
        };
        let history = store.get("history").map(decode_history).unwrap_or_default();
        let mut shell = ShellState::default();
        if let Some(encoded) = store.get("settings") {
            shell.settings = AppSettings::decode(encoded);
        }
        let mut state = AppState::new();
        update_stats(&mut state, &transcript, &history, history.len());
        let mut router = Router::new("/terminal");
        let mut commands = CommandBus::new();
        let mut toasts = Toasts::new();
        let mut extensions = ExtensionRegistry::new();
        extensions.register(SessionExtension);
        {
            let mut ctx = AppContext::new(
                &mut router,
                &mut commands,
                &mut toasts,
                &mut store,
                &mut state,
            );
            extensions.load_all(&mut ctx);
        }
        Self {
            shell,
            router,
            commands,
            store,
            state,
            lifecycle: Lifecycle::new(),
            palette: CommandPalette::new(palette_items(&history)),
            show_palette: false,
            shortcuts: default_shortcuts(),
            extensions,
            transcript,
            input: String::new(),
            history,
            history_index: None,
            show_close_confirm: false,
            dirty: false,
            toasts,
        }
    }

    fn sections(&self) -> Vec<ShellSection<'static>> {
        let mut sections = vec![
            ShellSection::new("Terminal")
                .id("terminal")
                .icon(Icon::Terminal),
            ShellSection::new("History")
                .id("history")
                .icon(Icon::History),
            ShellSection::new("About").id("about").icon(Icon::Info),
        ];
        sections.extend(self.extensions.sections());
        sections
    }

    /// Persist the transcript, history, and settings into `eframe` storage.
    fn persist(&mut self, frame: &mut eframe::Frame) {
        self.store
            .set("transcript", encode_transcript(&self.transcript));
        self.store.set("history", encode_history(&self.history));
        self.store.set("settings", self.shell.settings.encode());
        update_stats(
            &mut self.state,
            &self.transcript,
            &self.history,
            self.history.len(),
        );
        if let Some(storage) = frame.storage_mut() {
            storage.set_string(STORAGE_KEY, self.store.encode());
        }
        self.dirty = false;
    }
}

impl eframe::App for TerminalApp {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        // Shortcuts are polled once per frame and dispatched as commands,
        // so they go through the same drain loop as every other action.
        if let Some(command) = self.shortcuts.poll(ui.ctx()) {
            self.commands.dispatch(command);
        }
        // The menu bar renders at the top of the window, before the
        // shell, so the shell lays out below it. A click in the bar
        // dispatches the item's command like any other action.
        let menu_bar = terminal_menu_bar();
        if let Some(id) = menu_bar.show(ui) {
            match id.as_str() {
                "clear" => self.commands.dispatch(TermCommand::Clear),
                "palette" => self.commands.dispatch(TermCommand::TogglePalette),
                "terminal" => self
                    .commands
                    .dispatch(TermCommand::GoTo(TermView::Terminal)),
                "history" => self.commands.dispatch(TermCommand::GoTo(TermView::History)),
                "about" => self.commands.dispatch(TermCommand::ShowAbout),
                _ => {}
            }
        }
        // The palette lists the history; rebuild it only when it
        // changed, so the user's query and selection survive across frames.
        let items = palette_items(&self.history);
        if self.palette.items() != items.as_slice() {
            self.palette.set_items(items);
        }
        // The first frame moves the lifecycle from Starting to Running.
        self.lifecycle.start();
        // The window close goes through the lifecycle: a clean app closes
        // at once, a dirty one cancels the close and asks first. Once the
        // phase is Closed, later close requests are left alone so the
        // `ViewportCommand::Close` the dialog sends is not cancelled.
        if ui.ctx().input(|i| i.viewport().close_requested())
            && self.lifecycle.phase() != LifecyclePhase::Closed
        {
            match self.lifecycle.request_close() {
                CloseDecision::Close => {}
                CloseDecision::Confirm => {
                    self.show_close_confirm = true;
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
                CloseDecision::Ignore => {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }
        }
        // Persist the whole store as one string when the transcript or
        // history changed or when the shell settings (theme/direction)
        // changed.
        let settings_encoded = self.shell.settings.encode();
        if self.dirty || self.store.get("settings") != Some(settings_encoded.as_str()) {
            self.persist(frame);
        }
        // The lifecycle mirrors the app's dirty flag, so a close request
        // knows whether there is anything unsaved.
        if self.dirty {
            self.lifecycle.mark_dirty();
        } else {
            self.lifecycle.mark_clean();
        }

        let sections = Self::sections(self);
        // The shell selection and the router are the same navigation seen
        // from two sides: the section buttons change the selection, the
        // menu changes the route. Sync the route from the selection here
        // so the two never drift apart (About has no route, so the route
        // is left alone while it is selected).
        let selected_view = match self.shell.selected {
            1 => TermView::History,
            _ => TermView::Terminal,
        };
        if TermView::from_path(self.router.current().path()) != selected_view {
            self.router.push(selected_view.path());
        }
        let Self {
            shell,
            router,
            commands,
            store,
            state,
            lifecycle,
            palette,
            show_palette,
            shortcuts: _,
            extensions,
            transcript,
            input,
            history,
            history_index,
            show_close_confirm,
            dirty,
            toasts,
        } = self;
        Shell::new("Faseela Terminal", &sections)
            .subtitle("faseela-ui 0.18")
            .show(ui, shell, |ui, selected| match selected {
                0 => terminal_section(
                    ui,
                    TerminalView {
                        commands: &mut *commands,
                        transcript: &mut *transcript,
                        input: &mut *input,
                        history: &*history,
                        history_index: &mut *history_index,
                    },
                ),
                1 => history_section(ui, commands, history),
                2 => about_section(ui, history.len(), lifecycle.phase()),
                _ => {
                    let Some(section) = sections.get(selected) else {
                        return;
                    };
                    let id = section.id;
                    let mut ctx = AppContext::new(
                        &mut *router,
                        &mut *commands,
                        &mut *toasts,
                        &mut *store,
                        &mut *state,
                    );
                    extensions.render(id, ui, &mut ctx);
                }
            });

        // Handle commands drained from view code, in dispatch order.
        // The command palette runs its selected id as a command, so it is
        // rendered (and dispatched) before the drain loop.
        if *show_palette {
            let response = palette.show(ui.ctx());
            if let Some(id) = response.selected {
                *show_palette = false;
                if let Some(index) = id
                    .strip_prefix("run:")
                    .and_then(|index| index.parse::<usize>().ok())
                {
                    commands.dispatch(TermCommand::RunHistory(index));
                } else {
                    match id.as_str() {
                        "help" => {
                            *input = "help".to_owned();
                            commands.dispatch(TermCommand::Execute);
                        }
                        "clear" => commands.dispatch(TermCommand::Clear),
                        "history" => {
                            *input = "history".to_owned();
                            commands.dispatch(TermCommand::Execute);
                        }
                        "theme" => {
                            *input = "theme".to_owned();
                            commands.dispatch(TermCommand::Execute);
                        }
                        "about" => commands.dispatch(TermCommand::ShowAbout),
                        _ => {}
                    }
                }
            }
            if response.dismissed {
                *show_palette = false;
            }
        }

        // Extensions get the first chance at each command.
        for command in commands.drain() {
            let mut ctx = AppContext::new(
                &mut *router,
                &mut *commands,
                &mut *toasts,
                &mut *store,
                &mut *state,
            );
            if extensions.handle_command(&command, &mut ctx) {
                continue;
            }
            match command {
                TermCommand::Execute => {
                    // `self` is partially moved by the destructure above,
                    // so execution is inlined here (same pattern as the
                    // notes and tasks apps).
                    let ctx = ui.ctx().clone();
                    let (input_text, history_snapshot) = (input.trim().to_owned(), history.clone());
                    input.clear();
                    *history_index = None;
                    if input_text.is_empty() {
                        continue;
                    }
                    let (mut lines, action) = interpret(&input_text, &history_snapshot);
                    history.push(input_text);
                    if history.len() > MAX_HISTORY_ENTRIES {
                        let excess = history.len() - MAX_HISTORY_ENTRIES;
                        history.drain(..excess);
                    }
                    match action {
                        Some(TermAction::Clear) => transcript.clear(),
                        Some(TermAction::SetTheme(preset)) => {
                            shell.settings.theme = preset;
                            theme::apply_preset(&ctx, preset);
                            transcript.append(&mut lines);
                        }
                        None => transcript.append(&mut lines),
                    }
                    if transcript.len() > MAX_TRANSCRIPT_LINES {
                        let excess = transcript.len() - MAX_TRANSCRIPT_LINES;
                        transcript.drain(..excess);
                    }
                    *dirty = true;
                    ctx.memory_mut(|memory| memory.request_focus(Id::unique(INPUT_ID)));
                }
                TermCommand::RunHistory(index) => {
                    if let Some(entry) = history.get(index).cloned() {
                        *input = entry;
                        commands.dispatch(TermCommand::Execute);
                    }
                }
                TermCommand::Clear => {
                    transcript.clear();
                    *dirty = true;
                    toasts.push(Toast::new(ToastTone::Info, "Screen cleared"));
                }
                TermCommand::GoTo(view) => {
                    router.push(view.path());
                    shell.select(view.section_index(), sections.len());
                }
                TermCommand::TogglePalette => {
                    *show_palette = !*show_palette;
                    if *show_palette {
                        palette.clear_query();
                    }
                }
                TermCommand::ShowAbout => {
                    toasts.push(Toast::new(
                        ToastTone::Info,
                        "Faseela Terminal 0.18 — built with faseela-ui",
                    ));
                }
            }
        }

        if *show_close_confirm {
            let response = Dialog::new("Unsaved changes")
                .primary_label("Save and quit")
                .show(ui.ctx(), |ui| {
                    ui.label("You have unsaved changes. Save them and quit?");
                });
            if response.confirmed {
                *show_close_confirm = false;
                lifecycle.confirm_close();
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            } else if response.dismissed {
                *show_close_confirm = false;
                lifecycle.cancel_close();
            }
        }

        toasts.show(ui.ctx());
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.store
            .set("transcript", encode_transcript(&self.transcript));
        self.store.set("history", encode_history(&self.history));
        self.store.set("settings", self.shell.settings.encode());
        update_stats(
            &mut self.state,
            &self.transcript,
            &self.history,
            self.history.len(),
        );
        storage.set_string(STORAGE_KEY, self.store.encode());
    }
}

/// The mutable view state `terminal_section` needs, grouped so the section
/// function takes one state argument instead of five.
struct TerminalView<'a> {
    commands: &'a mut CommandBus<TermCommand>,
    transcript: &'a mut Vec<Line>,
    input: &'a mut String,
    history: &'a [String],
    history_index: &'a mut Option<usize>,
}

/// The palette's items: the terminal commands, then one "Run" entry per
/// history entry. The item order is the palette's tie-break order.
fn palette_items(history: &[String]) -> Vec<PaletteItem> {
    let mut items = vec![
        PaletteItem::new("help", "Run help")
            .subtitle("List the commands")
            .keywords(["list", "commands"]),
        PaletteItem::new("clear", "Clear screen")
            .subtitle("Empty the transcript")
            .keywords(["erase"]),
        PaletteItem::new("history", "Run history")
            .subtitle("List the commands you ran")
            .keywords(["list"]),
        PaletteItem::new("theme", "Run theme")
            .subtitle("Show the available themes")
            .keywords(["appearance", "color"]),
        PaletteItem::new("about", "About Faseela Terminal")
            .subtitle("Show the about message")
            .keywords(["version", "info"]),
    ];
    for (index, entry) in history.iter().enumerate() {
        items.push(
            PaletteItem::new(format!("run:{index}"), format!("Run “{entry}”"))
                .subtitle("Run this command again")
                .keywords(["repeat", "history"]),
        );
    }
    items
}

/// Paint one transcript line: commands in the secondary color, errors in
/// the error color, info in the muted color, output in the text color.
/// Monospace, like a terminal.
fn transcript_line(ui: &mut Ui, line: &Line) {
    let tokens = theme::active_tokens(ui.ctx());
    let color = match line.kind {
        LineKind::Command => tokens.secondary,
        LineKind::Output => tokens.text,
        LineKind::Error => tokens.error,
        LineKind::Info => tokens.muted_text,
    };
    ui.label(RichText::new(&line.text).monospace().color(color));
}

fn terminal_section(ui: &mut Ui, view: TerminalView<'_>) {
    let TerminalView {
        commands,
        transcript,
        input,
        history,
        history_index,
    } = view;

    // The transcript: a scrolling log that sticks to the bottom as new
    // lines arrive. It reserves room for the input row below it: the
    // label above the field plus the field itself plus the gap, about
    // 80 points. Reserving less pushes the field below the window.
    let transcript_height = (ui.available_height() - 80.0).max(80.0);
    egui::ScrollArea::vertical()
        .id_salt("terminal-transcript")
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .max_height(transcript_height)
        .show(ui, |ui| {
            for line in transcript.iter() {
                transcript_line(ui, line);
            }
        });
    ui.add_space(8.0);

    // The input line: a `$` prompt, the field, and a Run button. Enter
    // runs the command; Up/Down step through the history while the field
    // has focus. The field takes an explicit width so the Run button
    // still fits on the same row: a TextField without a width takes all
    // available width and pushes it out of view.
    ui.horizontal(|ui| {
        let tokens = theme::active_tokens(ui.ctx());
        ui.label(
            RichText::new("$")
                .monospace()
                .strong()
                .color(tokens.secondary),
        );
        let field_width = (ui.available_width() - 90.0).max(100.0);
        let response = TextField::new(input)
            .label("Command")
            .hint("Type a command — try help")
            .width(field_width)
            .id(Id::unique(INPUT_ID))
            .show(ui);
        if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            commands.dispatch(TermCommand::Execute);
        }
        if ui.memory(|memory| memory.has_focus(Id::unique(INPUT_ID))) {
            if ui.input(|i| i.key_pressed(Key::ArrowUp))
                && let Some(entry) = history_step(history, history_index, true)
            {
                *input = entry;
            }
            if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                *input = history_step(history, history_index, false).unwrap_or_default();
            }
        }
        if Button::new("Run")
            .variant(ButtonVariant::Primary)
            .size(ControlSize::Small)
            .icon_vector(Icon::Play)
            .id(Id::unique("terminal-run"))
            .show(ui)
            .clicked()
        {
            commands.dispatch(TermCommand::Execute);
        }
    });
}

fn history_section(ui: &mut Ui, commands: &mut CommandBus<TermCommand>, history: &[String]) {
    if history.is_empty() {
        EmptyState::new("No commands yet")
            .description("Run a command in the Terminal view and it shows up here.")
            .show(ui);
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("terminal-history")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (index, entry) in history.iter().enumerate().rev() {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{:>3}", index + 1))
                            .monospace()
                            .color(theme::active_tokens(ui.ctx()).muted_text),
                    );
                    if Button::new(entry.clone())
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Small)
                        .full_width()
                        .id(Id::unique("terminal-history-run").with(index))
                        .show(ui)
                        .clicked()
                    {
                        commands.dispatch(TermCommand::RunHistory(index));
                    }
                });
            }
        });
}

fn about_section(ui: &mut Ui, history_len: usize, phase: LifecyclePhase) {
    let tokens = theme::active_tokens(ui.ctx());
    Card::new().show(ui, |ui| {
        SectionHeader::new("About Faseela Terminal")
            .caption("A demo application, not a demo gallery.")
            .show(ui);
        ui.add_space(8.0);
        ui.label(format!(
            "You have run {history_len} command{}. The transcript and history persist in app storage between runs.",
            if history_len == 1 { "" } else { "s" }
        ));
        ui.add_space(8.0);
        ui.label(format!("Lifecycle phase: {phase:?}"));
        ui.add_space(8.0);
        ui.label("Shortcuts: Ctrl+L clears the screen, Ctrl+K (Cmd+K on macOS) opens the command palette. Up/Down in the input line step through the command history.");
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!(
                "Built with faseela-ui 0.18 — Shell, Dialog, Toasts, Router, CommandBus, \
                Store, extensions, lifecycle, command palette, shortcuts, menus, forms, and theme. \
                Active preset: {}. Direction: {}.",
                theme::active_preset(ui.ctx()).label(),
                if direction::is_rtl(ui) { "RTL" } else { "LTR" }
            ))
            .color(tokens.muted_text),
        );
    });
}

/// Encode the transcript as tab-separated lines with backslash escapes.
///
/// One line per transcript line: `kind<TAB>escaped text`, where kind is
/// `c` command, `o` output, `e` error, `i` info. Backslash, tab, and
/// newline inside a line are escaped so a line can contain all three.
pub fn encode_transcript(lines: &[Line]) -> String {
    lines
        .iter()
        .map(|line| format!("{}\t{}", line.kind.code(), escape(&line.text)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Decode a transcript produced by [`encode_transcript`]; malformed lines
/// are skipped.
pub fn decode_transcript(encoded: &str) -> Vec<Line> {
    encoded
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(2, '\t');
            let kind = LineKind::from_code(parts.next()?);
            let text = unescape(parts.next()?);
            Some(Line { text, kind })
        })
        .collect()
}

/// Encode the history: one escaped command per line.
pub fn encode_history(history: &[String]) -> String {
    history
        .iter()
        .map(|entry| escape(entry))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Decode history produced by [`encode_history`]; empty lines are skipped.
pub fn decode_history(encoded: &str) -> Vec<String> {
    encoded
        .lines()
        .filter(|line| !line.is_empty())
        .map(unescape)
        .collect()
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output_texts(lines: &[Line]) -> Vec<&str> {
        lines.iter().map(|line| line.text.as_str()).collect()
    }

    #[test]
    fn interpret_help_lists_every_command() {
        let (lines, action) = interpret("help", &[]);
        assert_eq!(action, None);
        let texts = output_texts(&lines);
        assert_eq!(texts[0], "$ help");
        assert_eq!(lines[0].kind, LineKind::Command);
        for (name, _) in COMMANDS {
            assert!(
                texts.iter().any(|text| text.contains(name)),
                "help output is missing {name}"
            );
        }
    }

    #[test]
    fn interpret_echo_and_unknown_command() {
        let (lines, action) = interpret("echo hello faseela", &[]);
        assert_eq!(action, None);
        assert_eq!(
            output_texts(&lines),
            vec!["$ echo hello faseela", "hello faseela"]
        );
        assert_eq!(lines[1].kind, LineKind::Output);

        let (lines, action) = interpret("bogus", &[]);
        assert_eq!(action, None);
        assert_eq!(lines[1].kind, LineKind::Error);
        assert!(lines[1].text.contains("bogus"));
    }

    #[test]
    fn interpret_clear_and_theme_actions() {
        let (_, action) = interpret("clear", &[]);
        assert_eq!(action, Some(TermAction::Clear));

        let (lines, action) = interpret("theme light", &[]);
        assert_eq!(action, Some(TermAction::SetTheme(ThemePreset::Light)));
        assert!(lines[1].text.contains("Light"));

        let (lines, action) = interpret("theme bogus", &[]);
        assert_eq!(action, None);
        assert_eq!(lines[1].kind, LineKind::Error);

        let (lines, action) = interpret("theme", &[]);
        assert_eq!(action, None);
        assert!(lines[1].text.contains("light"));
    }

    #[test]
    fn history_navigation_steps_through_entries() {
        let history = vec!["one".to_owned(), "two".to_owned(), "three".to_owned()];
        let mut index = None;
        assert_eq!(
            history_step(&history, &mut index, true),
            Some("three".to_owned())
        );
        assert_eq!(
            history_step(&history, &mut index, true),
            Some("two".to_owned())
        );
        assert_eq!(
            history_step(&history, &mut index, true),
            Some("one".to_owned())
        );
        // Up at the oldest entry stays there.
        assert_eq!(
            history_step(&history, &mut index, true),
            Some("one".to_owned())
        );
        assert_eq!(
            history_step(&history, &mut index, false),
            Some("two".to_owned())
        );
        assert_eq!(
            history_step(&history, &mut index, false),
            Some("three".to_owned())
        );
        // Down past the newest returns to fresh text.
        assert_eq!(history_step(&history, &mut index, false), None);
        assert_eq!(index, None);
    }

    #[test]
    fn transcript_codec_round_trips_tricky_values() {
        let lines = vec![
            Line::new("Tab\tand\nnewline\\backslash", LineKind::Command),
            Line::new(String::new(), LineKind::Output),
            Line::new("oops", LineKind::Error),
        ];
        assert_eq!(decode_transcript(&encode_transcript(&lines)), lines);
        assert!(decode_transcript("").is_empty());
        // A line without a tab is malformed and skipped.
        assert_eq!(decode_transcript("no-tab-here\n"), Vec::<Line>::new());
    }

    #[test]
    fn history_codec_round_trips() {
        let history = vec!["echo a\tb".to_owned(), "theme light".to_owned()];
        assert_eq!(decode_history(&encode_history(&history)), history);
    }
}
