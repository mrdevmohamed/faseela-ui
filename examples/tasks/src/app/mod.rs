//! Faseela Tasks: a small real to-do application built only from
//! faseela-ui's public APIs.
//!
//! It exercises the same pieces as the notes example — the [`Shell`] frame
//! with theme/direction settings, [`Dialog`] confirmation, [`Toasts`]
//! feedback, [`Router`] navigation between the All / Today / Done views,
//! a [`CommandBus`] so view code dispatches commands instead of mutating
//! state, a [`Store`] holding tasks and settings, an [`AppState`] holding
//! the live statistics the [`ProgressExtension`] shows, and an
//! [`ExtensionRegistry`] the application loads that extension into. A
//! [`Lifecycle`] tracks the application's phase and its unsaved changes,
//! and the window close goes through it. Tasks are stored with a
//! hand-rolled tab-separated encoding (see [`encode_tasks`] /
//! [`decode_tasks`]); there is no database and no new dependency.
use eframe::egui::{self, Id, Key, KeyboardShortcut, Modifiers, RichText, Ui};
use faseela_ui::{
    app::{AppSettings, Shell, ShellSection, ShellState},
    buttons::{Button, ButtonVariant, ControlSize},
    commands::CommandBus,
    context::AppContext,
    dialogs::Dialog,
    direction,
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

const STORAGE_KEY: &str = "faseela-tasks-v1";
const NEW_TASK_ID: &str = "tasks-new-title";

/// How urgent a task is. Cycling goes Normal → High → Low → Normal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Priority {
    #[default]
    Normal,
    High,
    Low,
}

impl Priority {
    fn next(self) -> Self {
        match self {
            Self::Normal => Self::High,
            Self::High => Self::Low,
            Self::Low => Self::Normal,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::Normal => "0",
            Self::High => "1",
            Self::Low => "2",
        }
    }

    fn from_code(code: &str) -> Self {
        match code {
            "1" => Self::High,
            "2" => Self::Low,
            _ => Self::Normal,
        }
    }
}

/// One task: application-owned data, not library state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub title: String,
    pub done: bool,
    pub priority: Priority,
    pub due_today: bool,
}

impl Task {
    fn new(title: String, due_today: bool) -> Self {
        Self {
            title,
            done: false,
            priority: Priority::Normal,
            due_today,
        }
    }
}

/// Which list the router shows. The route is the source of truth:
/// `/all`, `/today`, `/done`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum TaskFilter {
    #[default]
    All,
    Today,
    Done,
}

impl TaskFilter {
    fn path(self) -> &'static str {
        match self {
            Self::All => "/all",
            Self::Today => "/today",
            Self::Done => "/done",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Today => "Today",
            Self::Done => "Done",
        }
    }

    fn from_path(path: &str) -> Self {
        match path {
            "/today" => Self::Today,
            "/done" => Self::Done,
            _ => Self::All,
        }
    }

    /// Whether this task belongs in the filtered list.
    fn matches(self, task: &Task) -> bool {
        match self {
            Self::All => true,
            Self::Today => task.due_today && !task.done,
            Self::Done => task.done,
        }
    }
}

/// Indices of the tasks visible under the current filter and search.
fn visible_tasks(tasks: &[Task], filter: TaskFilter, query: &str) -> Vec<usize> {
    let query = query.to_lowercase();
    tasks
        .iter()
        .enumerate()
        .filter(|(_, task)| {
            filter.matches(task) && (query.is_empty() || task.title.to_lowercase().contains(&query))
        })
        .map(|(index, _)| index)
        .collect()
}

/// Application commands, dispatched from view code and handled once per
/// frame in `TasksApp::ui` after the shell draws.
#[derive(Clone, Debug, PartialEq, Eq)]
enum TaskCommand {
    /// Focus the new-task field.
    New,
    /// Add the task currently typed in the new-task field.
    Add,
    /// Toggle the done state of the task at this index.
    Toggle(usize),
    /// Delete the task at this index.
    Delete(usize),
    /// Cycle the priority of the task at this index.
    CyclePriority(usize),
    /// Toggle whether the task at this index is due today.
    ToggleToday(usize),
    /// Ask for confirmation before deleting all completed tasks.
    ClearCompleted,
    /// Show the list for this filter.
    GoTo(TaskFilter),
    /// Open the command palette when it is closed, close it when open.
    TogglePalette,
    /// Show the about toast.
    ShowAbout,
}

pub struct TasksApp {
    shell: ShellState,
    router: Router,
    commands: CommandBus<TaskCommand>,
    store: Store,
    state: AppState,
    lifecycle: Lifecycle,
    palette: CommandPalette,
    show_palette: bool,
    shortcuts: ShortcutRegistry<TaskCommand>,
    extensions: ExtensionRegistry<TaskCommand>,
    tasks: Vec<Task>,
    new_title: String,
    new_due_today: bool,
    search: String,
    show_clear: bool,
    show_close_confirm: bool,
    dirty: bool,
    toasts: Toasts,
}

/// Live statistics, kept in the shared [`AppState`] for the
/// [`ProgressExtension`] to read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct TaskStats {
    total: usize,
    done: usize,
    today: usize,
}

/// An example extension: a Progress section that reads its numbers from
/// the shared state, which the application keeps up to date.
struct ProgressExtension;

impl Extension<TaskCommand> for ProgressExtension {
    fn id(&self) -> &str {
        "progress"
    }

    fn name(&self) -> &str {
        "Progress"
    }

    fn sections(&self) -> Vec<ShellSection<'static>> {
        vec![
            ShellSection::new("Progress")
                .id("progress")
                .icon(Icon::Chart),
        ]
    }

    fn render(&mut self, ui: &mut Ui, ctx: &mut AppContext<'_, TaskCommand>) {
        let stats = ctx.state.get::<TaskStats>().unwrap_or_default();
        Card::new().show(ui, |ui| {
            SectionHeader::new("Progress")
                .caption("An example extension: it reads its numbers from the shared state.")
                .show(ui);
            ui.add_space(8.0);
            let ratio = if stats.total == 0 {
                0.0
            } else {
                stats.done as f32 / stats.total as f32
            };
            ui.add(
                egui::ProgressBar::new(ratio)
                    .text(format!("{} of {} done", stats.done, stats.total)),
            );
            ui.add_space(8.0);
            ui.label(format!(
                "{} task{} total · {} due today · {} completed",
                stats.total,
                if stats.total == 1 { "" } else { "s" },
                stats.today,
                stats.done
            ));
            ui.add_space(8.0);
            ui.label(format!("Current route: {}", ctx.router.current().path()));
            ui.label(format!("State version: {}", ctx.state.version()));
        });
    }
}

/// Recompute the statistics the [`ProgressExtension`] reads from the state.
fn update_stats(state: &mut AppState, tasks: &[Task]) {
    state.set(TaskStats {
        total: tasks.len(),
        done: tasks.iter().filter(|task| task.done).count(),
        today: tasks
            .iter()
            .filter(|task| task.due_today && !task.done)
            .count(),
    });
}

/// The tasks app's keyboard shortcuts: focus the new-task field, and the palette.
fn default_shortcuts() -> ShortcutRegistry<TaskCommand> {
    let mut shortcuts = ShortcutRegistry::new();
    shortcuts.bind(
        KeyboardShortcut::new(Modifiers::COMMAND, Key::N),
        TaskCommand::New,
    );
    shortcuts.bind(
        KeyboardShortcut::new(Modifiers::COMMAND, Key::K),
        TaskCommand::TogglePalette,
    );
    shortcuts
}

/// The tasks app's menu bar, rebuilt every frame so the Clear completed
/// item follows whether any task is done.
fn tasks_menu_bar(has_completed: bool) -> MenuBar {
    MenuBar::new(vec![
        Menu::new(
            "File",
            vec![
                MenuEntry::Item(
                    MenuItem::new("new", "New task")
                        .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::N)),
                ),
                MenuEntry::Item(MenuItem::new("clear", "Clear completed").enabled(has_completed)),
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
                MenuEntry::Item(MenuItem::new("all", "All tasks")),
                MenuEntry::Item(MenuItem::new("today", "Due today")),
                MenuEntry::Item(MenuItem::new("done", "Completed")),
            ],
        ),
        Menu::new(
            "Help",
            vec![MenuEntry::Item(MenuItem::new(
                "about",
                "About Faseela Tasks",
            ))],
        ),
    ])
}

fn starter_tasks() -> Vec<Task> {
    vec![
        Task {
            title: "جرّب تطبيق المهام".to_owned(),
            done: false,
            priority: Priority::High,
            due_today: true,
        },
        Task {
            title: "Add a task with the field above, or press Ctrl+N".to_owned(),
            done: false,
            priority: Priority::Normal,
            due_today: false,
        },
        Task {
            title: "Tick a task to mark it done".to_owned(),
            done: true,
            priority: Priority::Normal,
            due_today: false,
        },
    ]
}

impl Default for TasksApp {
    fn default() -> Self {
        let tasks = starter_tasks();
        let mut store = Store::new();
        let mut state = AppState::new();
        update_stats(&mut state, &tasks);
        let mut router = Router::new("/all");
        let mut commands = CommandBus::new();
        let mut toasts = Toasts::new();
        let mut extensions = ExtensionRegistry::new();
        extensions.register(ProgressExtension);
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
            palette: CommandPalette::new(palette_items(&tasks, TaskFilter::All, "")),
            show_palette: false,
            shortcuts: default_shortcuts(),
            extensions,
            tasks,
            new_title: String::new(),
            new_due_today: false,
            search: String::new(),
            show_clear: false,
            show_close_confirm: false,
            dirty: false,
            toasts,
        }
    }
}

impl TasksApp {
    /// Load saved state from `eframe` storage, falling back to the starter
    /// tasks when nothing was saved yet. The store holds the tasks blob
    /// under `tasks` and the theme/direction settings under `settings`.
    pub fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        let mut store = storage
            .and_then(|storage| storage.get_string(STORAGE_KEY))
            .map(|saved| Store::decode(&saved))
            .unwrap_or_default();
        let tasks = store
            .get("tasks")
            .map(decode_tasks)
            .filter(|tasks| !tasks.is_empty());
        let Some(tasks) = tasks else {
            return Self::default();
        };
        let mut shell = ShellState::default();
        if let Some(encoded) = store.get("settings") {
            shell.settings = AppSettings::decode(encoded);
        }
        let mut state = AppState::new();
        update_stats(&mut state, &tasks);
        let mut router = Router::new("/all");
        let mut commands = CommandBus::new();
        let mut toasts = Toasts::new();
        let mut extensions = ExtensionRegistry::new();
        extensions.register(ProgressExtension);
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
            palette: CommandPalette::new(palette_items(&tasks, TaskFilter::All, "")),
            show_palette: false,
            shortcuts: default_shortcuts(),
            extensions,
            tasks,
            new_title: String::new(),
            new_due_today: false,
            search: String::new(),
            show_clear: false,
            show_close_confirm: false,
            dirty: false,
            toasts,
        }
    }

    fn sections(&self) -> Vec<ShellSection<'static>> {
        let mut sections = vec![
            ShellSection::new("Tasks").id("tasks").icon(Icon::Check),
            ShellSection::new("About").id("about").icon(Icon::Info),
        ];
        sections.extend(self.extensions.sections());
        sections
    }
}

impl eframe::App for TasksApp {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        // Shortcuts are polled once per frame and dispatched as commands,
        // so they go through the same drain loop as every other action.
        if let Some(command) = self.shortcuts.poll(ui.ctx()) {
            self.commands.dispatch(command);
        }
        // The menu bar renders at the top of the window, before the
        // shell, so the shell lays out below it. A click in the bar
        // dispatches the item's command like any other action.
        let has_completed = self.tasks.iter().any(|task| task.done);
        let menu_bar = tasks_menu_bar(has_completed);
        if let Some(id) = menu_bar.show(ui) {
            match id.as_str() {
                "new" => self.commands.dispatch(TaskCommand::New),
                "clear" => self.commands.dispatch(TaskCommand::ClearCompleted),
                "palette" => self.commands.dispatch(TaskCommand::TogglePalette),
                "all" => self.commands.dispatch(TaskCommand::GoTo(TaskFilter::All)),
                "today" => self.commands.dispatch(TaskCommand::GoTo(TaskFilter::Today)),
                "done" => self.commands.dispatch(TaskCommand::GoTo(TaskFilter::Done)),
                "about" => self.commands.dispatch(TaskCommand::ShowAbout),
                _ => {}
            }
        }
        // The palette lists the current tasks; rebuild it only when it
        // changed, so the user's query and selection survive across frames.
        let filter = TaskFilter::from_path(self.router.current().path());
        let items = palette_items(&self.tasks, filter, &self.search);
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
        // Persist the whole store as one string when tasks changed or
        // when the shell settings (theme/direction) changed.
        let settings_encoded = self.shell.settings.encode();
        if self.dirty || self.store.get("settings") != Some(settings_encoded.as_str()) {
            self.store.set("tasks", encode_tasks(&self.tasks));
            self.store.set("settings", settings_encoded);
            update_stats(&mut self.state, &self.tasks);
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
            lifecycle,
            palette,
            show_palette,
            shortcuts: _,
            extensions,
            tasks,
            new_title,
            new_due_today,
            search,
            show_clear,
            show_close_confirm,
            dirty,
            toasts,
        } = self;
        Shell::new("Faseela Tasks", &sections)
            .subtitle("faseela-ui 0.18")
            .show(ui, shell, |ui, selected| match selected {
                0 => tasks_section(
                    ui,
                    TasksView {
                        router: &mut *router,
                        commands: &mut *commands,
                        tasks: &mut *tasks,
                        new_title: &mut *new_title,
                        new_due_today: &mut *new_due_today,
                        search: &mut *search,
                    },
                ),
                1 => about_section(ui, tasks.len(), lifecycle.phase()),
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
                    .strip_prefix("toggle:")
                    .and_then(|index| index.parse::<usize>().ok())
                {
                    commands.dispatch(TaskCommand::Toggle(index));
                } else {
                    match id.as_str() {
                        "new" => commands.dispatch(TaskCommand::New),
                        "clear" => commands.dispatch(TaskCommand::ClearCompleted),
                        "all" => commands.dispatch(TaskCommand::GoTo(TaskFilter::All)),
                        "today" => commands.dispatch(TaskCommand::GoTo(TaskFilter::Today)),
                        "done" => commands.dispatch(TaskCommand::GoTo(TaskFilter::Done)),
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
                TaskCommand::New => {
                    ui.ctx()
                        .memory_mut(|memory| memory.request_focus(Id::unique(NEW_TASK_ID)));
                }
                TaskCommand::Add => {
                    let title = new_title.trim().to_owned();
                    if !title.is_empty() {
                        tasks.push(Task::new(title, *new_due_today));
                        new_title.clear();
                        *new_due_today = false;
                        *dirty = true;
                    }
                }
                TaskCommand::Toggle(index) => {
                    if let Some(task) = tasks.get_mut(index) {
                        task.done = !task.done;
                        *dirty = true;
                    }
                }
                TaskCommand::Delete(index) => {
                    if index < tasks.len() {
                        tasks.remove(index);
                        *dirty = true;
                        toasts.push(Toast::new(ToastTone::Warning, "Task deleted"));
                    }
                }
                TaskCommand::CyclePriority(index) => {
                    if let Some(task) = tasks.get_mut(index) {
                        task.priority = task.priority.next();
                        *dirty = true;
                    }
                }
                TaskCommand::ToggleToday(index) => {
                    if let Some(task) = tasks.get_mut(index) {
                        task.due_today = !task.due_today;
                        *dirty = true;
                    }
                }
                TaskCommand::ClearCompleted => *show_clear = true,
                TaskCommand::GoTo(filter) => {
                    router.push(filter.path());
                }
                TaskCommand::TogglePalette => {
                    *show_palette = !*show_palette;
                    if *show_palette {
                        palette.clear_query();
                    }
                }
                TaskCommand::ShowAbout => {
                    toasts.push(Toast::new(
                        ToastTone::Info,
                        "Faseela Tasks 0.15 — built with faseela-ui",
                    ));
                }
            }
        }

        if *show_clear {
            let completed = tasks.iter().filter(|task| task.done).count();
            let response = Dialog::new("Clear completed tasks")
                .primary_label("Clear")
                .show(ui.ctx(), |ui| {
                    ui.label(format!(
                        "Delete {completed} completed task{}? This cannot be undone.",
                        if completed == 1 { "" } else { "s" }
                    ));
                });
            if response.confirmed {
                tasks.retain(|task| !task.done);
                *show_clear = false;
                *dirty = true;
                toasts.push(Toast::new(ToastTone::Warning, "Completed tasks cleared"));
            } else if response.dismissed {
                *show_clear = false;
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
        self.store.set("tasks", encode_tasks(&self.tasks));
        self.store.set("settings", self.shell.settings.encode());
        update_stats(&mut self.state, &self.tasks);
        storage.set_string(STORAGE_KEY, self.store.encode());
    }
}

/// The mutable view state `tasks_section` needs, grouped so the section
/// function takes one state argument instead of six.
struct TasksView<'a> {
    router: &'a mut Router,
    commands: &'a mut CommandBus<TaskCommand>,
    tasks: &'a mut Vec<Task>,
    new_title: &'a mut String,
    new_due_today: &'a mut bool,
    search: &'a mut String,
}

/// The palette's items: the task commands, then one "Toggle" entry per
/// visible task. The item order is the palette's tie-break order.
fn palette_items(tasks: &[Task], filter: TaskFilter, query: &str) -> Vec<PaletteItem> {
    let mut items = vec![
        PaletteItem::new("new", "New task")
            .subtitle("Focus the new-task field")
            .keywords(["create", "add"]),
        PaletteItem::new("clear", "Clear completed")
            .subtitle("Delete all completed tasks")
            .keywords(["remove", "delete"]),
        PaletteItem::new("all", "All tasks")
            .subtitle("Show every task")
            .keywords(["list"]),
        PaletteItem::new("today", "Due today")
            .subtitle("Show tasks due today")
            .keywords(["list"]),
        PaletteItem::new("done", "Completed")
            .subtitle("Show completed tasks")
            .keywords(["list"]),
    ];
    for index in visible_tasks(tasks, filter, query) {
        if let Some(task) = tasks.get(index) {
            items.push(
                PaletteItem::new(
                    format!("toggle:{index}"),
                    format!("Toggle “{}”", task.title),
                )
                .subtitle("Mark done or not done")
                .keywords(["complete", "check"]),
            );
        }
    }
    items
}

fn tasks_section(ui: &mut Ui, view: TasksView<'_>) {
    let TasksView {
        router,
        commands,
        tasks,
        new_title,
        new_due_today,
        search,
    } = view;
    let filter = TaskFilter::from_path(router.current().path());

    // New-task row: type, press Enter or Add, and the task appears.
    // The field takes an explicit width so the checkbox and the Add
    // button still fit on the same row: a TextField without a width
    // takes all available width and pushes them out of view.
    ui.horizontal(|ui| {
        let field_width = (ui.available_width() - 170.0).max(120.0);
        let response = TextField::new(new_title)
            .label("New task")
            .hint("What needs doing?")
            .width(field_width)
            .id(Id::unique(NEW_TASK_ID))
            .show(ui);
        if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            commands.dispatch(TaskCommand::Add);
        }
        ui.checkbox(new_due_today, "Due today");
        if Button::new("Add")
            .variant(ButtonVariant::Primary)
            .size(ControlSize::Small)
            .icon_vector(Icon::Plus)
            .id(Id::unique("tasks-add"))
            .show(ui)
            .clicked()
        {
            commands.dispatch(TaskCommand::Add);
        }
    });
    ui.add_space(8.0);

    // Filter tabs (the route is the source of truth) plus search.
    ui.horizontal(|ui| {
        for (tab, count) in [
            (TaskFilter::All, tasks.len()),
            (
                TaskFilter::Today,
                tasks
                    .iter()
                    .filter(|task| task.due_today && !task.done)
                    .count(),
            ),
            (
                TaskFilter::Done,
                tasks.iter().filter(|task| task.done).count(),
            ),
        ] {
            let selected = filter == tab;
            if Button::new(format!("{} ({count})", tab.label()))
                .variant(if selected {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                })
                .selected(selected)
                .size(ControlSize::Small)
                .id(Id::unique("tasks-filter").with(tab.label()))
                .show(ui)
                .clicked()
            {
                commands.dispatch(TaskCommand::GoTo(tab));
            }
        }
        SearchField::new(search)
            .label("Filter tasks")
            .hint("Try “faseela”")
            .width((ui.available_width() - 130.0).max(100.0))
            .id(Id::unique("tasks-search"))
            .show(ui);
        let has_completed = tasks.iter().any(|task| task.done);
        if Button::new("Clear completed")
            .variant(ButtonVariant::Outline)
            .size(ControlSize::Small)
            .icon_vector(Icon::Trash)
            .id(Id::unique("tasks-clear"))
            .show(ui)
            .clicked()
            && has_completed
        {
            commands.dispatch(TaskCommand::ClearCompleted);
        }
    });
    ui.add_space(8.0);

    let visible = visible_tasks(tasks, filter, search);
    if visible.is_empty() {
        let (title, description) = match filter {
            TaskFilter::All => (
                "No tasks yet",
                "Add your first task above — it persists between runs.",
            ),
            TaskFilter::Today => (
                "Nothing due today",
                "Mark a task as due today and it shows up here.",
            ),
            TaskFilter::Done => (
                "Nothing done yet",
                "Tick a task to mark it done and it shows up here.",
            ),
        };
        EmptyState::new(title).description(description).show(ui);
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("tasks-list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for index in visible {
                let Some(task) = tasks.get(index) else {
                    continue;
                };
                let done = task.done;
                let title = task.title.clone();
                let priority = task.priority;
                let due_today = task.due_today;
                // Line one: the checkbox and the title. Clicking either
                // toggles the task, which is the primary action. The
                // library Button takes plain text, so a done task reads
                // "✓ title" instead of a strikethrough.
                ui.horizontal(|ui| {
                    let mut checked = done;
                    if ui.checkbox(&mut checked, "").clicked() {
                        commands.dispatch(TaskCommand::Toggle(index));
                    }
                    let mut item = Button::new(title.clone())
                        .variant(if done {
                            ButtonVariant::Ghost
                        } else {
                            ButtonVariant::Outline
                        })
                        .size(ControlSize::Small)
                        .full_width();
                    if done {
                        item = item.icon_vector(Icon::Check);
                    }
                    if item
                        .id(Id::unique("tasks-item").with(index))
                        .show(ui)
                        .clicked()
                    {
                        commands.dispatch(TaskCommand::Toggle(index));
                    }
                });
                // Line two: priority, due-today, delete.
                ui.horizontal(|ui| {
                    let (priority_label, priority_icon) = match priority {
                        Priority::High => ("High", Icon::ChevronUp),
                        Priority::Normal => ("Normal", Icon::Minus),
                        Priority::Low => ("Low", Icon::ChevronDown),
                    };
                    if Button::new(priority_label)
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Small)
                        .icon_vector(priority_icon)
                        .id(Id::unique("tasks-priority").with(index))
                        .show(ui)
                        .clicked()
                    {
                        commands.dispatch(TaskCommand::CyclePriority(index));
                    }
                    if Button::new("Today")
                        .variant(if due_today {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Ghost
                        })
                        .selected(due_today)
                        .size(ControlSize::Small)
                        .icon_vector(Icon::Star)
                        .id(Id::unique("tasks-today").with(index))
                        .show(ui)
                        .clicked()
                    {
                        commands.dispatch(TaskCommand::ToggleToday(index));
                    }
                    if Button::new("Delete")
                        .variant(ButtonVariant::Destructive)
                        .size(ControlSize::Small)
                        .icon_vector(Icon::Trash)
                        .id(Id::unique("tasks-delete").with(index))
                        .show(ui)
                        .clicked()
                    {
                        commands.dispatch(TaskCommand::Delete(index));
                    }
                });
                ui.add_space(6.0);
            }
        });
}

fn about_section(ui: &mut Ui, task_count: usize, phase: LifecyclePhase) {
    let tokens = theme::active_tokens(ui.ctx());
    Card::new().show(ui, |ui| {
        SectionHeader::new("About Faseela Tasks")
            .caption("A demo application, not a demo gallery.")
            .show(ui);
        ui.add_space(8.0);
        ui.label(format!(
            "You have {task_count} task{}. Tasks persist in app storage between runs.",
            if task_count == 1 { "" } else { "s" }
        ));
        ui.add_space(8.0);
        ui.label(format!("Lifecycle phase: {phase:?}"));
        ui.add_space(8.0);
        ui.label("Shortcuts: Ctrl+N focuses the new-task field, Ctrl+K (Cmd+K on macOS) opens the command palette. Press Enter in the field to add the task.");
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

/// Encode tasks as tab-separated lines with backslash escapes.
///
/// One task per line: `escaped title<TAB>done<TAB>priority<TAB>due_today`.
/// `done` and `due_today` are `0` or `1`; priority is `0` Normal, `1`
/// High, `2` Low. Backslash, tab, and newline inside a title are escaped
/// so a task can contain all three.
pub fn encode_tasks(tasks: &[Task]) -> String {
    tasks
        .iter()
        .map(|task| {
            format!(
                "{}\t{}\t{}\t{}",
                escape(&task.title),
                if task.done { "1" } else { "0" },
                task.priority.code(),
                if task.due_today { "1" } else { "0" },
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Decode tasks produced by [`encode_tasks`]; malformed lines are skipped.
pub fn decode_tasks(encoded: &str) -> Vec<Task> {
    encoded
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let title = unescape(parts.next()?);
            let done = parts.next()? == "1";
            let priority = Priority::from_code(parts.next()?);
            let due_today = parts.next()? == "1";
            Some(Task {
                title,
                done,
                priority,
                due_today,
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
    fn tasks_codec_round_trips_tricky_values() {
        let tasks = vec![
            Task {
                title: "Tab\tand\nnewline\\backslash".to_owned(),
                done: true,
                priority: Priority::High,
                due_today: true,
            },
            Task {
                title: String::new(),
                done: false,
                priority: Priority::Low,
                due_today: false,
            },
        ];
        assert_eq!(decode_tasks(&encode_tasks(&tasks)), tasks);
    }

    #[test]
    fn tasks_codec_skips_malformed_lines() {
        let decoded = decode_tasks("no-tabs-here\nTitle\t1\t0\t0\n");
        assert_eq!(
            decoded,
            vec![Task {
                title: "Title".to_owned(),
                done: true,
                priority: Priority::Normal,
                due_today: false,
            }]
        );
        assert!(decode_tasks("").is_empty());
    }

    #[test]
    fn visible_tasks_follow_filter_and_search() {
        let tasks = vec![
            Task::new("Buy milk".to_owned(), true),
            Task {
                title: "Read book".to_owned(),
                done: true,
                priority: Priority::Normal,
                due_today: false,
            },
            Task::new("Call mom".to_owned(), false),
        ];
        assert_eq!(visible_tasks(&tasks, TaskFilter::All, ""), vec![0, 1, 2]);
        assert_eq!(visible_tasks(&tasks, TaskFilter::Today, ""), vec![0]);
        assert_eq!(visible_tasks(&tasks, TaskFilter::Done, ""), vec![1]);
        assert_eq!(visible_tasks(&tasks, TaskFilter::All, "milk"), vec![0]);
        assert_eq!(
            visible_tasks(&tasks, TaskFilter::All, "nope"),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn priority_cycles_normal_high_low() {
        let mut priority = Priority::Normal;
        priority = priority.next();
        assert_eq!(priority, Priority::High);
        priority = priority.next();
        assert_eq!(priority, Priority::Low);
        priority = priority.next();
        assert_eq!(priority, Priority::Normal);
    }
}
