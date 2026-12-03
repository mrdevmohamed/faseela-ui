//! Faseela Notes: a small real application built only from faseela-ui's
//! public APIs.
//!
//! It exercises the pieces an application needs beyond single widgets: the
//! [`Shell`] frame with theme/direction settings, [`Dialog`] confirmation,
//! [`Toasts`] feedback, [`Router`] navigation between the note list and the
//! open note, a [`CommandBus`] so view code dispatches commands instead of
//! mutating state, a [`Store`] holding notes and settings, an [`AppState`]
//! holding the live statistics the [`StatsExtension`] shows, a [`DockState`]
//! splitting the note list and the editor into resizable panels, and an
//! [`ExtensionRegistry`] the application loads that extension into. A
//! [`Lifecycle`] tracks the application's phase and its unsaved changes,
//! and the window close goes through it. Notes are
//! stored with a hand-rolled tab-separated encoding (see
//! [`encode_notes`]/[`decode_notes`]); there is no database and no new
//! dependency.
use eframe::egui::{self, Id, Key, KeyboardShortcut, Modifiers, RichText, Ui};
use faseela_ui::{
    app::{AppSettings, Shell, ShellSection, ShellState},
    buttons::{Button, ButtonVariant, ControlSize},
    commands::CommandBus,
    context::AppContext,
    dialogs::Dialog,
    direction,
    dock::{DockSide, DockState},
    extensions::{Extension, ExtensionRegistry},
    forms::{SearchField, TextField},
    icons::Icon,
    lifecycle::{CloseDecision, Lifecycle, LifecyclePhase},
    menus::{Menu, MenuBar, MenuEntry, MenuItem},
    palette::{CommandPalette, PaletteItem},
    router::Router,
    shortcuts::ShortcutRegistry,
    state::AppState,
    store::Store,
    theme,
    toasts::{Toast, ToastTone, Toasts},
    widgets::{Card, EmptyState, SectionHeader},
};

const STORAGE_KEY: &str = "faseela-notes-v2";

/// One note: application-owned data, not library state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub title: String,
    pub body: String,
}

/// The note editor: which note is open and its unsaved draft.
#[derive(Clone, Debug, Default)]
struct Editor {
    selected: Option<usize>,
    title: String,
    body: String,
}

impl Editor {
    fn select(&mut self, index: usize, notes: &[Note]) {
        if let Some(note) = notes.get(index) {
            self.selected = Some(index);
            self.title = note.title.clone();
            self.body = note.body.clone();
        }
    }
}

/// Application commands, dispatched from view code and handled once per
/// frame in `NotesApp::ui` after the shell draws.
#[derive(Clone, Debug, PartialEq, Eq)]
enum NoteCommand {
    /// Open the note at this index (select it and push its route).
    Open(usize),
    /// Create a new note and open it.
    New,
    /// Apply the editor draft to the open note.
    Save,
    /// Ask for confirmation before deleting the open note.
    Delete,
    /// Go back to the previous route, or to the list when there is none.
    Back,
    /// Open the command palette when it is closed, close it when open.
    TogglePalette,
    /// Show the about toast.
    ShowAbout,
}

pub struct NotesApp {
    shell: ShellState,
    router: Router,
    commands: CommandBus<NoteCommand>,
    store: Store,
    state: AppState,
    dock: DockState,
    lifecycle: Lifecycle,
    palette: CommandPalette,
    show_palette: bool,
    shortcuts: ShortcutRegistry<NoteCommand>,
    extensions: ExtensionRegistry<NoteCommand>,
    notes: Vec<Note>,
    editor: Editor,
    search: String,
    show_delete: bool,
    show_close_confirm: bool,
    dirty: bool,
    toasts: Toasts,
}

/// Live statistics, kept in the shared [`AppState`] for the
/// [`StatsExtension`] to read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Stats {
    notes: usize,
    words: usize,
    chars: usize,
}

/// An example extension: a Statistics section that reads its numbers from
/// the shared state, which the application keeps up to date.
struct StatsExtension;

impl Extension<NoteCommand> for StatsExtension {
    fn id(&self) -> &str {
        "stats"
    }

    fn name(&self) -> &str {
        "Statistics"
    }

    fn sections(&self) -> Vec<ShellSection<'static>> {
        vec![ShellSection::new("Stats").id("stats").icon(Icon::Chart)]
    }

    fn render(&mut self, ui: &mut Ui, ctx: &mut AppContext<'_, NoteCommand>) {
        let stats = ctx.state.get::<Stats>().unwrap_or_default();
        Card::new().show(ui, |ui| {
            SectionHeader::new("Statistics")
                .caption("An example extension: it reads its numbers from the shared state.")
                .show(ui);
            ui.add_space(8.0);
            ui.label(format!(
                "{} note{} · {} words · {} characters",
                stats.notes,
                if stats.notes == 1 { "" } else { "s" },
                stats.words,
                stats.chars
            ));
            ui.add_space(8.0);
            ui.label(format!("Current route: {}", ctx.router.current().path()));
            ui.label(format!("State version: {}", ctx.state.version()));
        });
    }
}

/// Recompute the statistics the [`StatsExtension`] reads from the state.
fn update_stats(state: &mut AppState, notes: &[Note]) {
    let words: usize = notes
        .iter()
        .map(|note| note.title.split_whitespace().count() + note.body.split_whitespace().count())
        .sum();
    let chars: usize = notes
        .iter()
        .map(|note| note.title.chars().count() + note.body.chars().count())
        .sum();
    state.set(Stats {
        notes: notes.len(),
        words,
        chars,
    });
}

/// The notes app's keyboard shortcuts: save, new note, and the palette.
fn default_shortcuts() -> ShortcutRegistry<NoteCommand> {
    let mut shortcuts = ShortcutRegistry::new();
    shortcuts.bind(
        KeyboardShortcut::new(Modifiers::COMMAND, Key::S),
        NoteCommand::Save,
    );
    shortcuts.bind(
        KeyboardShortcut::new(Modifiers::COMMAND, Key::N),
        NoteCommand::New,
    );
    shortcuts.bind(
        KeyboardShortcut::new(Modifiers::COMMAND, Key::K),
        NoteCommand::TogglePalette,
    );
    shortcuts
}

/// The notes app's menu bar, rebuilt every frame so the Delete item
/// follows the selection.
fn notes_menu_bar(has_selection: bool) -> MenuBar {
    MenuBar::new(vec![
        Menu::new(
            "File",
            vec![
                MenuEntry::Item(
                    MenuItem::new("new", "New note")
                        .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::N)),
                ),
                MenuEntry::Item(
                    MenuItem::new("save", "Save note")
                        .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::S)),
                ),
                MenuEntry::Separator,
                MenuEntry::Item(MenuItem::new("delete", "Delete note").enabled(has_selection)),
            ],
        ),
        Menu::new(
            "View",
            vec![
                MenuEntry::Item(MenuItem::new("back", "All notes")),
                MenuEntry::Item(
                    MenuItem::new("palette", "Command palette")
                        .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::K)),
                ),
            ],
        ),
        Menu::new(
            "Help",
            vec![MenuEntry::Item(MenuItem::new(
                "about",
                "About Faseela Notes",
            ))],
        ),
    ])
}

/// The default dock: the note list on the left, the editor on the right.
fn default_dock() -> DockState {
    let mut dock = DockState::new("list");
    dock.split(
        "list",
        "editor",
        faseela_ui::layout::SplitAxis::Horizontal,
        0.35,
        DockSide::Second,
    );
    dock
}

impl Default for NotesApp {
    fn default() -> Self {
        let notes = vec![
            Note {
                title: "مرحباً بك في فسيلة".to_owned(),
                body: "هذا تطبيق ملاحظات صغير مبني بالكامل على مكتبة faseela-ui: الشريط الجانبي، والثيم، والحوارات، والتنبيهات. جرّب تغيير الثيم من أسفل الشريط الجانبي، أو بدّل الاتجاه إلى RTL.".to_owned(),
            },
            Note {
                title: "Getting started".to_owned(),
                body: "Built entirely with faseela-ui public APIs: Shell, Dialog, Toasts, forms, and theme. Edit this note, save it, and it persists in app storage. Delete asks for confirmation first.".to_owned(),
            },
        ];
        let mut editor = Editor::default();
        editor.select(0, &notes);
        // The route mirrors the selection: the first note is open.
        let mut router = Router::new("/");
        if !notes.is_empty() {
            router.push("/notes/0");
        }
        let mut commands = CommandBus::new();
        let mut toasts = Toasts::new();
        let mut store = Store::new();
        let mut state = AppState::new();
        update_stats(&mut state, &notes);
        let mut extensions = ExtensionRegistry::new();
        extensions.register(StatsExtension);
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
            dock: default_dock(),
            lifecycle: Lifecycle::new(),
            palette: CommandPalette::new(palette_items(&notes)),
            show_palette: false,
            shortcuts: default_shortcuts(),
            extensions,
            notes,
            editor,
            search: String::new(),
            show_delete: false,
            show_close_confirm: false,
            dirty: false,
            toasts,
        }
    }
}

impl NotesApp {
    /// Load saved state from `eframe` storage, falling back to the starter
    /// notes when nothing was saved yet. The store holds the notes blob
    /// under `notes`, the theme/direction settings under `settings`, and
    /// the dock layout under `dock`.
    pub fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        let mut store = storage
            .and_then(|storage| storage.get_string(STORAGE_KEY))
            .map(|saved| Store::decode(&saved))
            .unwrap_or_default();
        let dock = store
            .get("dock")
            .map(DockState::decode)
            .filter(|dock| dock.contains("list") && dock.contains("editor"))
            .unwrap_or_else(default_dock);
        let notes = store
            .get("notes")
            .map(decode_notes)
            .filter(|notes| !notes.is_empty());
        let Some(notes) = notes else {
            return Self::default();
        };
        let mut shell = ShellState::default();
        if let Some(encoded) = store.get("settings") {
            shell.settings = AppSettings::decode(encoded);
        }
        let mut state = AppState::new();
        update_stats(&mut state, &notes);
        let mut router = Router::new("/");
        if !notes.is_empty() {
            router.push("/notes/0");
        }
        let mut commands = CommandBus::new();
        let mut toasts = Toasts::new();
        let mut extensions = ExtensionRegistry::new();
        extensions.register(StatsExtension);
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
        let mut app = Self {
            shell,
            router,
            commands,
            store,
            state,
            dock,
            lifecycle: Lifecycle::new(),
            palette: CommandPalette::new(palette_items(&notes)),
            show_palette: false,
            shortcuts: default_shortcuts(),
            extensions,
            notes,
            editor: Editor::default(),
            search: String::new(),
            show_delete: false,
            show_close_confirm: false,
            dirty: false,
            toasts,
        };
        app.editor.select(0, &app.notes);
        app
    }

    fn sections(&self) -> Vec<ShellSection<'static>> {
        let mut sections = vec![
            ShellSection::new("Notes").id("notes").icon(Icon::Pencil),
            ShellSection::new("About").id("about").icon(Icon::Info),
        ];
        sections.extend(self.extensions.sections());
        sections
    }
}

impl eframe::App for NotesApp {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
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
        let menu_bar = notes_menu_bar(self.editor.selected.is_some());
        if let Some(id) = menu_bar.show(ui) {
            match id.as_str() {
                "new" => self.commands.dispatch(NoteCommand::New),
                "save" => self.commands.dispatch(NoteCommand::Save),
                "delete" => self.commands.dispatch(NoteCommand::Delete),
                "back" => self.commands.dispatch(NoteCommand::Back),
                "palette" => self.commands.dispatch(NoteCommand::TogglePalette),
                "about" => self.commands.dispatch(NoteCommand::ShowAbout),
                _ => {}
            }
        }
        // The palette lists the current notes; rebuild it only when it
        // changed, so the user's query and selection survive across frames.
        let items = palette_items(&self.notes);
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
        // Persist the whole store as one string when notes changed, when
        // the shell settings (theme/direction) changed, or when the dock
        // layout changed (for example after dragging a divider).
        let settings_encoded = self.shell.settings.encode();
        let dock_encoded = self.dock.encode();
        if self.dirty
            || self.store.get("settings") != Some(settings_encoded.as_str())
            || self.store.get("dock") != Some(dock_encoded.as_str())
        {
            self.store.set("notes", encode_notes(&self.notes));
            self.store.set("settings", settings_encoded);
            self.store.set("dock", dock_encoded);
            update_stats(&mut self.state, &self.notes);
            if let Some(storage) = frame.storage_mut() {
                storage.set_string(STORAGE_KEY, self.store.encode());
            }
            self.dirty = false;
        }
        // The lifecycle mirrors the app's dirty flag, so a close request
        // knows whether there is anything unsaved.
        if self.dirty {
            self.lifecycle.mark_dirty();
        } else {
            self.lifecycle.mark_clean();
        }

        let sections = Self::sections(self);
        let Self {
            shell,
            router,
            commands,
            store,
            state,
            dock,
            lifecycle,
            palette,
            show_palette,
            shortcuts: _,
            extensions,
            notes,
            editor,
            search,
            show_delete,
            show_close_confirm,
            dirty,
            toasts,
        } = self;
        Shell::new("Faseela Notes", &sections)
            .subtitle("faseela-ui 0.18")
            .show(ui, shell, |ui, selected| match selected {
                0 => notes_section(
                    ui,
                    NotesView {
                        router: &mut *router,
                        commands: &mut *commands,
                        dock: &mut *dock,
                        palette: &mut *palette,
                        show_palette: &mut *show_palette,
                        notes: &mut *notes,
                        editor: &mut *editor,
                        search: &mut *search,
                    },
                ),
                1 => about_section(ui, notes.len(), lifecycle.phase()),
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
                    .strip_prefix("open:")
                    .and_then(|index| index.parse::<usize>().ok())
                {
                    commands.dispatch(NoteCommand::Open(index));
                } else {
                    match id.as_str() {
                        "new" => commands.dispatch(NoteCommand::New),
                        "save" => commands.dispatch(NoteCommand::Save),
                        "delete" => commands.dispatch(NoteCommand::Delete),
                        "back" => commands.dispatch(NoteCommand::Back),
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
                NoteCommand::Open(index) => {
                    editor.select(index, notes);
                    router.push(format!("/notes/{index}"));
                }
                NoteCommand::New => {
                    notes.push(Note {
                        title: "Untitled note".to_owned(),
                        body: String::new(),
                    });
                    let index = notes.len() - 1;
                    editor.select(index, notes);
                    router.push(format!("/notes/{index}"));
                    *dirty = true;
                }
                NoteCommand::Save => {
                    if let Some(index) = editor.selected
                        && let Some(note) = notes.get_mut(index)
                    {
                        note.title = if editor.title.trim().is_empty() {
                            "Untitled note".to_owned()
                        } else {
                            editor.title.clone()
                        };
                        note.body = editor.body.clone();
                        *dirty = true;
                        toasts.push(Toast::new(ToastTone::Success, "Note saved"));
                    }
                }
                NoteCommand::Delete => *show_delete = true,
                NoteCommand::Back => {
                    if !router.back() {
                        router.push("/");
                    }
                }
                NoteCommand::TogglePalette => {
                    *show_palette = !*show_palette;
                    if *show_palette {
                        palette.clear_query();
                    }
                }
                NoteCommand::ShowAbout => {
                    toasts.push(Toast::new(
                        ToastTone::Info,
                        "Faseela Notes 0.10 — built with faseela-ui",
                    ));
                }
            }
        }

        if *show_delete {
            let Some(index) = editor.selected else {
                *show_delete = false;
                return;
            };
            let title = notes
                .get(index)
                .map(|note| note.title.clone())
                .unwrap_or_default();
            let response =
                Dialog::new("Delete note")
                    .primary_label("Delete")
                    .show(ui.ctx(), |ui| {
                        ui.label(format!("Delete “{title}”? This cannot be undone."));
                    });
            if response.confirmed {
                notes.remove(index);
                editor.selected = None;
                editor.title.clear();
                editor.body.clear();
                router.replace("/");
                *dirty = true;
                *show_delete = false;
                toasts.push(Toast::new(ToastTone::Warning, "Note deleted"));
            } else if response.dismissed {
                *show_delete = false;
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
        self.store.set("notes", encode_notes(&self.notes));
        self.store.set("settings", self.shell.settings.encode());
        self.store.set("dock", self.dock.encode());
        update_stats(&mut self.state, &self.notes);
        storage.set_string(STORAGE_KEY, self.store.encode());
    }
}

/// The mutable view state `notes_section` needs, grouped so the section
/// function takes one state argument instead of eight.
struct NotesView<'a> {
    router: &'a mut Router,
    commands: &'a mut CommandBus<NoteCommand>,
    dock: &'a mut DockState,
    palette: &'a mut CommandPalette,
    show_palette: &'a mut bool,
    notes: &'a mut Vec<Note>,
    editor: &'a mut Editor,
    search: &'a mut String,
}

/// The palette's items: the note commands, then one "Open" entry per
/// note. The item order is the palette's tie-break order.
fn palette_items(notes: &[Note]) -> Vec<PaletteItem> {
    let mut items = vec![
        PaletteItem::new("new", "New note")
            .subtitle("Create a blank note")
            .keywords(["create", "add"]),
        PaletteItem::new("save", "Save note")
            .subtitle("Apply the editor draft")
            .keywords(["apply"]),
        PaletteItem::new("back", "All notes")
            .subtitle("Back to the list")
            .keywords(["list"]),
        PaletteItem::new("delete", "Delete note")
            .subtitle("Delete the open note")
            .keywords(["remove"]),
    ];
    for (index, note) in notes.iter().enumerate() {
        items.push(
            PaletteItem::new(format!("open:{index}"), format!("Open “{}”", note.title))
                .subtitle("Jump to this note")
                .keywords(["go to", "jump"]),
        );
    }
    items
}

fn notes_section(ui: &mut Ui, view: NotesView<'_>) {
    let NotesView {
        router,
        commands,
        dock,
        palette,
        show_palette,
        notes,
        editor,
        search,
    } = view;
    // The route is the source of truth for which note is open: `/` is the
    // bare list, `/notes/{index}` opens that note. Going back (or landing on
    // a stale index after a deletion) closes the editor.
    let open_index = router
        .current()
        .matches("/notes/:index")
        .and_then(|captures| captures["index"].parse::<usize>().ok())
        .filter(|index| notes.get(*index).is_some());
    match open_index {
        Some(index) if editor.selected != Some(index) => editor.select(index, notes),
        None if editor.selected.is_some() => {
            editor.selected = None;
            editor.title.clear();
            editor.body.clear();
            if router.current().matches("/notes/:index").is_some() {
                router.replace("/");
            }
        }
        _ => {}
    }

    ui.horizontal(|ui| {
        SearchField::new(search)
            .label("Filter notes")
            .hint("Try “faseela”")
            .id(Id::unique("notes-search"))
            .show(ui);
        if Button::new("New note")
            .variant(ButtonVariant::Primary)
            .size(ControlSize::Small)
            .icon_vector(Icon::Plus)
            .id(Id::unique("notes-new"))
            .show(ui)
            .clicked()
        {
            commands.dispatch(NoteCommand::New);
        }
        if Button::new("Commands ⌘K")
            .variant(ButtonVariant::Outline)
            .size(ControlSize::Small)
            .icon_vector(Icon::Search)
            .id(Id::unique("notes-palette"))
            .show(ui)
            .clicked()
        {
            palette.clear_query();
            *show_palette = true;
        }
    });
    ui.add_space(8.0);

    let query = search.to_lowercase();
    let visible: Vec<usize> = notes
        .iter()
        .enumerate()
        .filter(|(_, note)| {
            query.is_empty()
                || note.title.to_lowercase().contains(&query)
                || note.body.to_lowercase().contains(&query)
        })
        .map(|(index, _)| index)
        .collect();

    if visible.is_empty() {
        EmptyState::new("No notes match")
            .description("Try a different search, or create a new note.")
            .show(ui);
        return;
    }

    // The list and the editor are dock panels: the divider between them
    // drags, and the layout persists in the store.
    dock.show(ui, |ui, panel| match panel {
        "list" => {
            egui::ScrollArea::vertical()
                .id_salt("notes-list")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for index in &visible {
                        let index = *index;
                        let Some(note) = notes.get(index) else {
                            continue;
                        };
                        let selected = editor.selected == Some(index);
                        if Button::new(if note.title.is_empty() {
                            "Untitled note"
                        } else {
                            &note.title
                        })
                        .variant(if selected {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Ghost
                        })
                        .selected(selected)
                        .size(ControlSize::Small)
                        .full_width()
                        .id(Id::unique("notes-item").with(index))
                        .show(ui)
                        .clicked()
                        {
                            commands.dispatch(NoteCommand::Open(index));
                        }
                        ui.add_space(2.0);
                    }
                });
        }
        "editor" => {
            if editor.selected.is_none() {
                EmptyState::new("Select a note")
                    .description("Pick a note from the list to read or edit it.")
                    .show(ui);
                return;
            }
            Card::new().show(ui, |ui| {
                if Button::new("All notes")
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .icon_vector(Icon::ChevronLeft)
                    .id(Id::unique("notes-back"))
                    .show(ui)
                    .clicked()
                {
                    commands.dispatch(NoteCommand::Back);
                }
                TextField::new(&mut editor.title)
                    .label("Title")
                    .hint("Note title")
                    .id(Id::unique("notes-title"))
                    .show(ui);
                ui.add_space(8.0);
                ui.label(RichText::new("Body").size(12.0));
                let body_response = egui::TextEdit::multiline(&mut editor.body)
                    .desired_rows(12)
                    .desired_width(ui.available_width())
                    .show(ui);
                let _ = body_response;
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if Button::new("Save")
                        .variant(ButtonVariant::Primary)
                        .size(ControlSize::Small)
                        .icon_vector(Icon::Check)
                        .id(Id::unique("notes-save"))
                        .show(ui)
                        .clicked()
                    {
                        commands.dispatch(NoteCommand::Save);
                    }
                    if Button::new("Delete")
                        .variant(ButtonVariant::Destructive)
                        .size(ControlSize::Small)
                        .icon_vector(Icon::Trash)
                        .id(Id::unique("notes-delete"))
                        .show(ui)
                        .clicked()
                    {
                        commands.dispatch(NoteCommand::Delete);
                    }
                });
            });
        }
        _ => {}
    });
}

fn about_section(ui: &mut Ui, note_count: usize, phase: LifecyclePhase) {
    let tokens = theme::active_tokens(ui.ctx());
    Card::new().show(ui, |ui| {
        SectionHeader::new("About Faseela Notes")
            .caption("A demo application, not a demo gallery.")
            .show(ui);
        ui.add_space(8.0);
        ui.label(format!(
            "You have {note_count} note{}. Notes persist in app storage between runs.",
            if note_count == 1 { "" } else { "s" }
        ));
        ui.add_space(8.0);
        ui.label(format!("Lifecycle phase: {phase:?}"));
        ui.add_space(8.0);
        ui.label("Shortcuts: Ctrl+S saves, Ctrl+N makes a new note, Ctrl+K (Cmd+K on macOS) opens the command palette.");
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!(
                "Built with faseela-ui 0.18 — Shell, Dialog, Toasts, Router, CommandBus, \
                Store, extensions, docking, lifecycle, command palette, shortcuts, menus, forms, and theme. \
                Active preset: {}. Direction: {}.",
                theme::active_preset(ui.ctx()).label(),
                if direction::is_rtl(ui) { "RTL" } else { "LTR" }
            ))
            .color(tokens.muted_text),
        );
    });
}

/// Encode notes as tab-separated lines with backslash escapes.
///
/// One note per line: `escaped title<TAB>escaped body`. Backslash, tab, and
/// newline inside a value are escaped so a note can contain all three.
pub fn encode_notes(notes: &[Note]) -> String {
    notes
        .iter()
        .map(|note| format!("{}\t{}", escape(&note.title), escape(&note.body)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Decode notes produced by [`encode_notes`]; malformed lines are skipped.
pub fn decode_notes(encoded: &str) -> Vec<Note> {
    encoded
        .lines()
        .filter_map(|line| {
            let (title, body) = line.split_once('\t')?;
            Some(Note {
                title: unescape(title),
                body: unescape(body),
            })
        })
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

    #[test]
    fn notes_codec_round_trips_tricky_values() {
        let notes = vec![
            Note {
                title: "Tab\tand\nnewline\\backslash".to_owned(),
                body: "فسيلة — مرحباً\nSecond line".to_owned(),
            },
            Note {
                title: String::new(),
                body: String::new(),
            },
        ];
        assert_eq!(decode_notes(&encode_notes(&notes)), notes);
    }

    #[test]
    fn notes_codec_skips_malformed_lines() {
        let decoded = decode_notes("no-tab-here\nTitle\tBody\n");
        assert_eq!(
            decoded,
            vec![Note {
                title: "Title".to_owned(),
                body: "Body".to_owned(),
            }]
        );
        assert!(decode_notes("").is_empty());
    }

    #[test]
    fn editor_select_loads_the_note_draft() {
        let notes = vec![Note {
            title: "A".to_owned(),
            body: "B".to_owned(),
        }];
        let mut editor = Editor::default();
        editor.select(0, &notes);
        assert_eq!(editor.selected, Some(0));
        assert_eq!(editor.title, "A");
        assert_eq!(editor.body, "B");
        editor.select(99, &notes);
        assert_eq!(editor.selected, Some(0));
    }
}
