# Building an application with Faseela UI

The library owns presentation; the application owns routes, commands, form
values, selection, and persistence. This guide shows the frame that connects
the two: `app::Shell`, `app::AppSettings`, `router::Router`,
`commands::CommandBus`, `store::Store`, `state::AppState`,
`dock::DockState`, `lifecycle::Lifecycle`, `palette::CommandPalette`,
`shortcuts::ShortcutRegistry`, `menus::MenuBar`,
`context::AppContext`, `extensions::ExtensionRegistry`, `dialogs::Dialog`,
and `toasts::Toasts`. The complete working example is `examples/notes`.

## The shell

`Shell` is the responsive frame: a desktop sidebar at 680 logical points and
above, a mobile header with a section disclosure below that breakpoint.

```rust
use faseela_ui::app::{Shell, ShellSection, ShellState};

let sections = [
    ShellSection::new("Notes").id("notes").icon("✎"),
    ShellSection::new("About").id("about").icon("ℹ"),
];
let mut shell = ShellState::default();

// Inside `eframe::App::ui`:
Shell::new("My notes", &sections)
    .subtitle("faseela-ui 0.9")
    .show(ui, &mut shell, |ui, selected| {
        match selected {
            0 => { /* notes content */ }
            _ => { /* about content */ }
        }
    });
```

- Sections are caller-owned data; the shell only tracks which one is
  selected (`ShellState::selected`) and scrolls content to the top on a
  section change.
- The sidebar footer holds the theme selector and the RTL switch, both wired
  to `ShellState::settings`. The shell applies those settings every frame, so
  a change takes effect immediately.
- `ShellSection::id` is a stable id independent of the (possibly translated)
  label; use it when section order or labels can change.

## Settings and persistence

`AppSettings` is two fields: `theme: ThemePreset` and `rtl: bool`.

```rust
use faseela_ui::app::AppSettings;

let settings = AppSettings::default();
let encoded = settings.encode(); // "theme=0;direction=ltr"
let restored = AppSettings::decode(&encoded);
```

Persist the encoded string wherever the application keeps its own settings
(`eframe` storage, a config file). `decode` ignores unknown fields and bad
values, so settings written by a newer version still load. `ThemePreset::next`
cycles presets for a one-button theme switcher, and `index`/`from_index`
convert between a preset and the stable integer stored in settings.

## Routing

A `Router` is a history stack over `Route`s. Push a route when the user
opens something, go back when they dismiss it, and read the current route
every frame to decide what to show.

```rust
use faseela_ui::router::{Route, Router};

let mut router = Router::new("/");
router.push("/notes/3");
assert_eq!(router.current().path(), "/notes/3");
assert!(router.back());
assert_eq!(router.current().path(), "/");

// Parameters live in the segments: `:id` captures "3".
let captures = Route::new("/notes/3").matches("/notes/:id").unwrap();
assert_eq!(captures["id"], "3");
```

- Routes are normalized on construction: `"notes/"`, `"//notes//"`, and
  `"/notes"` are the same route; the root is `/`.
- Pushing a route drops any forward history, the way a browser does after
  navigating from a backed-up page. `back()` and `forward()` report whether
  they moved; `can_go_back()` / `can_go_forward()` drive button state.
- `replace()` swaps the current route without growing the history — use it
  when a route stops pointing at anything real (a deleted note, a bad
  deep link) and the list is the right fallback.
- `Route::first_segment()` picks a shell section from the current route,
  and `starts_with("/notes")` tests whether a route is inside a section.

There is deliberately no query string, no route guard, and no deep linking
to storage. The router owns navigation only; what a route means, and what
state it needs, stays with the application. The notes example shows the
pattern: the open note is the route `/notes/{index}`, the editor's back
button is `router.back()`, and a route whose index no longer exists falls
back to `/`.

## Commands

A `CommandBus` is a first-in, first-out queue of the application's commands.
View code dispatches commands instead of mutating state directly; the
application drains the queue once per frame and handles each command in
order. The command type is the application's own, usually an enum.

```rust
use faseela_ui::commands::CommandBus;

#[derive(Debug)]
enum AppCommand {
    Save,
    Delete(usize),
}

let mut bus = CommandBus::new();
bus.dispatch(AppCommand::Save);
bus.dispatch(AppCommand::Delete(3));

// Once per frame, in the application (not in the view code):
for command in bus.drain() {
    match command {
        AppCommand::Save => { /* apply the draft */ }
        AppCommand::Delete(index) => { /* ask for confirmation */ }
    }
}
```

- There is no subscriber list, no prioritization, and no undo history: a
  queue plus one drain site is the whole mechanism.
- Commands dispatched during a frame are handled at the end of that frame,
  so a button click takes effect one frame after it is drawn —
  imperceptible, and it keeps every state change in one place.
- The notes example wires all five of its actions through the bus
  (`Open`, `New`, `Save`, `Delete`, `Back`); the showcase's feedback
  section has a small command-bus card that logs the last five handled
  commands.

## Store

A `Store` is typed key/value storage with a plain-text encoding — the
application's shared blackboard. It holds strings, booleans, and integers,
and encodes the whole store as sorted `key=value` lines for persistence.

```rust
use faseela_ui::store::Store;

let mut store = Store::new();
store.set("theme", "dark");
store.set_bool("compact", true);
store.set_i64("open-note", 3);

let saved = store.encode();
let restored = Store::decode(&saved);
assert_eq!(restored, store);
```

- The application persists `encode()` output wherever it keeps its own
  data and restores it with `decode()`. `decode` skips malformed lines, so
  older or hand-edited data still loads.
- The notes example keeps one store for everything: the notes blob under
  `notes`, the theme/direction settings under `settings`, and the dock
  layout under `dock`. One `encode()` call persists the whole lot.
- Extensions read and write the same store, so it is also how the
  application and its extensions share data.

## App state

An `AppState` is app-wide shared state: one typed value per type, with a
version counter that bumps on every successful mutation.

```rust
use faseela_ui::state::AppState;

#[derive(Clone, Debug, PartialEq)]
struct Selection {
    open_note: usize,
}

let mut state = AppState::new();
state.set(Selection { open_note: 3 });
assert_eq!(state.get(), Some(Selection { open_note: 3 }));
assert!(state.changed_since(0));
```

- `set` stores a value as its type, replacing any previous one of the same
  type; `get` clones it back, `get_ref` borrows it, `update` mutates it in
  place, `take` / `remove` drop it. Different types never collide.
- `version()` is the change signal: remember a version, and
  `changed_since(that)` tells whether anything mutated since. There is no
  subscription list — the version counter is the whole mechanism, and
  anything that needs to react reads the state when it renders.
- The state is global to the application, not a process global: the
  application owns one instance and shares it with views and extensions
  through the `AppContext`. The notes example keeps its live statistics
  (`Stats`: note/word/character counts) in the state, and its Statistics
  extension reads them from there; the showcase's navigation section has
  an app-state card with a shared counter and the live version number.
- It complements the `Store`: the store is persisted string data, the
  state is live typed values.

## Docking

A `DockState` is the layout of an application's panels: a split tree whose
leaves hold tabbed panels. Splits divide a leaf into two children along an
axis at a ratio; closing a panel prunes splits left with an empty leaf.

```rust
use faseela_ui::{dock::{DockSide, DockState}, layout::SplitAxis};

let mut dock = DockState::new("editor");
dock.split("editor", "terminal", SplitAxis::Vertical, 0.7, DockSide::Second);
assert_eq!(dock.panels(), vec!["editor", "terminal"]);

// Every frame, in the section that owns the dock:
dock.show(ui, |ui, panel| match panel {
    "editor" => { /* editor content */ }
    "terminal" => { /* terminal content */ }
    _ => {}
});
```

- `split` adds a panel beside an existing one (`DockSide::First` /
  `DockSide::Second`, ratio clamped to 0.05–0.95); `close` removes one;
  `move_to` groups a panel into another leaf as a new tab; `select`
  switches the active tab of a leaf. Splits and moves are explicit calls —
  there is no drag-to-dock and no floating windows.
- `show` renders the whole dock in the available space: leaves with more
  than one panel draw a tab strip, splits draw a draggable divider (the
  library's resize handle, keyboard-accessible). The render closure is
  called with the selected panel of each leaf.
- `encode()` / `decode()` persist the layout as one deterministic string —
  keep it in the store under a `dock` key, as the notes example does for
  its list/editor split. Malformed input decodes to an empty dock, so a
  bad saved layout falls back to the application's default.
- Panel ids are application-chosen strings. They must be non-empty and
  must not contain `(`, `)`, `,`, or `:` — those characters structure the
  encoded layout, and methods given an invalid id report `false` and do
  nothing. The showcase's layout section has a docking card with split,
  close, and reset buttons and the live layout string.

## Lifecycle

A `Lifecycle` is the application's phase plus its unsaved-changes flag:
`Starting`, `Running`, `Closing`, `Closed`.

```rust
use faseela_ui::lifecycle::{CloseDecision, Lifecycle};

let mut lifecycle = Lifecycle::new();
lifecycle.start(); // Starting -> Running

lifecycle.mark_dirty();
assert_eq!(lifecycle.request_close(), CloseDecision::Confirm);
// ... the application asks the user ...
assert!(lifecycle.confirm_close()); // Closing -> Closed
```

- `start()` moves `Starting` to `Running` (only the first call does).
  `mark_dirty()` / `mark_clean()` track unsaved changes;
  `request_close()` answers what a close request should do: `Close` when
  clean (or during startup), `Confirm` when dirty — moving to `Closing` —
  and `Ignore` when already closed. While `Closing`, `confirm_close()`
  finishes shutdown and `cancel_close()` goes back to `Running`.
- The library never closes a window itself: it only decides. In an
  `eframe` application, check `ctx.input(|i| i.viewport().close_requested())`
  each frame and route it through `request_close()`; send
  `ViewportCommand::CancelClose` when the answer is `Confirm` or `Ignore`,
  show a confirmation dialog, and on confirm send
  `ViewportCommand::Close` (eframe's `save()` persists on shutdown).
  Do not re-intercept the close once the phase is `Closed`, or the
  `CancelClose` would cancel the close the dialog just sent.
- The notes example wires it end to end: the lifecycle mirrors the app's
  dirty flag, the window close goes through it, and a dirty close shows a
  "Save and quit" dialog. The showcase's navigation section has a
  lifecycle card that drives the state machine through every transition
  (it never closes the showcase window).
- There is deliberately no background work, no crash recovery, and no
  update mechanism here: lifecycle is the phase and the close decision,
  nothing more.

## Command palette

A `CommandPalette` is a searchable list of the application's commands,
opened with Ctrl+K (Cmd+K on macOS) and driven with the keyboard:

```rust
use faseela_ui::palette::{CommandPalette, PaletteItem};

let mut palette = CommandPalette::new(vec![
    PaletteItem::new("save", "Save note")
        .subtitle("Apply the editor draft")
        .keywords(["apply"]),
    PaletteItem::new("new", "New note").keywords(["create", "add"]),
]);
palette.set_query("sav");
assert_eq!(palette.matches().len(), 1);
```

- A `PaletteItem` has an id the application matches on, a title, an
  optional subtitle, and keywords that match without being shown. Items
  are matched with a dependency-free fuzzy score (case-insensitive
  subsequence; earlier first matches, fewer gaps, and longer consecutive
  runs score higher; ties keep item order). `fuzzy_score` is public, so
  applications can reuse it for their own lists.
- The application owns the `open` boolean and calls `palette.show(ctx)`
  while it is true. `show` renders a centered window with the query field
  focused, Up/Down to move the selection (wrapping), Enter to run the
  selected item, Escape to dismiss, and click to run a row. It returns a
  `PaletteResponse` with the selected id (`selected`) or `dismissed`.
- The palette runs nothing itself: selecting an item returns its id, and
  the application decides what that id means — usually dispatching a
  command on its `CommandBus`. It keeps no history and no recent-items
  list: the item order the application gives is the order results appear
  in (after the fuzzy score).
- The notes example wires it end to end: Ctrl+K (or the "Commands ⌘K"
  button) opens a palette of the note commands plus one "Open" entry per
  note, and the selected id dispatches a `NoteCommand`. The showcase's
  feedback section has a palette card that runs real showcase actions
  (go to a section, toggle theme or direction, open the demo dialog).
- Rows are single-interaction widgets: the row's space is reserved with
  `allocate_space` and the click is registered once with `interact`. (An
  earlier version allocated the row with `allocate_exact_size` first,
  which registers a second widget on the same rect — the click never
  reached the row. The palette's click test also rests the pointer on the
  row for a frame before pressing, because the window's hit test is
  computed from the previous pass.)

## Keyboard shortcuts

A `ShortcutRegistry` binds keyboard shortcuts to commands on the
application's `CommandBus`, and the application polls it once per frame:

```rust
use egui::{Key, KeyboardShortcut, Modifiers};
use faseela_ui::commands::CommandBus;
use faseela_ui::shortcuts::ShortcutRegistry;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppCommand { Save, New }

let mut shortcuts = ShortcutRegistry::new();
shortcuts.bind(
    KeyboardShortcut::new(Modifiers::COMMAND, Key::S),
    AppCommand::Save,
);
shortcuts.bind(
    KeyboardShortcut::new(Modifiers::COMMAND, Key::N),
    AppCommand::New,
);
// Once per frame, in `App::ui`:
// if let Some(command) = shortcuts.poll(ctx) {
//     commands.dispatch(command);
// }
```

- A shortcut is egui's own `KeyboardShortcut` (a set of modifiers plus one
  logical key) — the library does not invent a second type. `COMMAND` is
  the logical command key (Ctrl on Windows and Linux, Cmd on macOS); bind
  it for shortcuts that should feel native everywhere, and the physical
  `CTRL` only when the shortcut really means the Ctrl key.
- `poll` returns the first binding whose shortcut was pressed, and the
  match consumes the key event, so the same press is never reported twice
  and never reaches a text field as input. Bindings are checked in the
  order they were added, and the most specific binding must come first:
  egui matches logically, so extra Shift and Alt are ignored, and a pressed
  `Ctrl+Shift+S` would otherwise match a plain `Ctrl+S` binding before a
  `Ctrl+Shift+S` one.
- Shortcuts that would interfere with editing text (plain keys, or
  Alt/Shift with an arrow or Home/End) are skipped while a widget has
  keyboard focus — that is egui's `conflicts_with_text_editing` rule, and
  `poll` applies it for the application. `Ctrl+S` does not conflict, so it
  fires even while the editor has focus.
- `parse_shortcut("Ctrl+S")` parses shortcut text (case-insensitive,
  `+`-joined; `Ctrl` and `Cmd` both mean the logical command key; the key
  is a letter, a digit, an F-key, or a named key like `Enter` or
  `ArrowLeft`), and `format_shortcut` formats one back for the current
  platform — the two round-trip, so menus and settings can show and store
  shortcuts as text. `bind` replaces an earlier binding for the same
  shortcut and returns the command it replaced; `shortcut_for` finds the
  shortcut for a command, so a menu can show it next to the command's
  label.
- The notes example binds Ctrl+S (save), Ctrl+N (new note), and Ctrl+K
  (toggle the palette, a `NoteCommand` like any other) and polls the
  registry at the top of `ui()`; the showcase binds Ctrl+S and Ctrl+K the
  same way and lists its bindings in a feedback card.

## Menus

A `MenuBar` is the application's menus described as data, rendered on
top of egui's own menu bar. A menu holds entries — a clickable
`MenuItem`, a separator, or a submenu — and `show` returns the id of
the item clicked this frame, if any. The application decides what the
id means, usually dispatching a command on its `CommandBus`:

```rust
use egui::{Key, KeyboardShortcut, Modifiers};
use faseela_ui::menus::{Menu, MenuBar, MenuEntry, MenuItem};

let bar = MenuBar::new(vec![Menu::new(
    "File",
    vec![
        MenuEntry::Item(
            MenuItem::new("new", "New note")
                .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::N)),
        ),
        MenuEntry::Separator,
        MenuEntry::Item(MenuItem::new("delete", "Delete note").enabled(false)),
    ],
)]);
// Once per frame, in `App::ui`, before the shell:
// if let Some(id) = bar.show(ui) { commands.dispatch(command_for(&id)); }
```

- The bar keeps no state of its own — egui owns which menu is open — so
  the application rebuilds its `MenuBar` every frame from its current
  state. That is also how an item's `enabled` flag follows the
  selection: the notes example disables Delete when no note is selected.
- An item's shortcut, when set, is shown next to its label (inline, not
  right-aligned — egui's menu buttons take a single text), formatted
  with `shortcuts::format_shortcut`, so the shortcut shown in the menu
  is the same one the `ShortcutRegistry` binds. A checked item
  (`MenuItem::checked`) shows a check mark before its label; a disabled
  item is shown greyed out and never reports a click.
- Clicking an item closes the menu it was in — the whole chain, when the
  item is inside a submenu. Submenus open on hover, the way egui's own
  menus do.
- The bar belongs at the top of `App::ui`, rendered before the shell:
  no panel is needed, because the shell is plain layout inside the
  application's Ui, not an egui panel — the bar takes a strip at the top
  and the shell flows below it. A menu bar rendered after the shell
  would sit below the content instead:

```rust
// Once per frame, in `App::ui`, before the shell:
if let Some(id) = bar.show(ui) {
    commands.dispatch(command_for(&id));
}
```

- The notes example renders a File / View / Help bar this way: File has
  New (Ctrl+N), Save (Ctrl+S), and Delete (disabled without a selection);
  View has All notes and Command palette (Ctrl+K); Help has About, which
  shows a toast. Every item dispatches a `NoteCommand` through the same
  drain loop as every other action. The showcase renders a Demo / View
  bar the same way — its View items jump to sections — and lists its
  menus in a feedback card, built from the same `demo_menus()` helper,
  so the card and the bar never drift apart.

## Extensions

An `Extension` is a small unit of application behavior: it can add sidebar
sections, handle commands the application drains, render its own content,
and run setup/teardown. The application owns an `ExtensionRegistry`,
registers extensions into it, and hands them an `AppContext` — one borrowed
handle over the shared pieces (router, command bus, toasts, store, state).

```rust
use faseela_ui::{
    app::ShellSection,
    context::AppContext,
    extensions::{Extension, ExtensionRegistry},
};

struct Hello;
impl Extension<String> for Hello {
    fn id(&self) -> &str { "hello" }
    fn name(&self) -> &str { "Hello" }
    fn sections(&self) -> Vec<ShellSection<'static>> {
        vec![ShellSection::new("Hello").id("hello")]
    }
}

let mut registry = ExtensionRegistry::new();
registry.register(Hello);
```

- Every trait method has a default that does nothing; an extension only
  implements what it needs. `on_load` / `on_unload` run at load and unload,
  `on_command` returns `true` when the extension handled a drained
  command (the registry offers commands in registration order and stops at
  the first handler), and `render` draws the content of a section the
  extension contributed.
- The registry aggregates sections (`registry.sections()`), runs lifecycle
  (`load_all` / `unload_all`), offers commands (`handle_command`), and
  renders by section id (`render`).
- Extensions never touch application state directly. They read and write
  the shared store, dispatch commands, navigate, and report with toasts —
  everything through the context they are handed. That is the whole
  contract: an extension is a trait implementation plus a registration,
  nothing else to wire.
- The notes example ships a `StatsExtension`: a Statistics section that
  reads note/word/character counts from the shared state, which the
  application keeps up to date. Register before `load_all` so the extension receives
  `on_load`.

## Confirming with a dialog

A `Dialog` is a centered window that returns what the user did this frame.
The application owns the boolean that decides whether the dialog is shown.

```rust
use faseela_ui::dialogs::Dialog;

let mut show_delete = false;
// ...
if show_delete {
    let response = Dialog::new("Delete note")
        .primary_label("Delete")
        .show(ui.ctx(), |ui| {
            ui.label("This cannot be undone.");
        });
    if response.confirmed {
        // Delete the note.
    }
    if response.closed() {
        show_delete = false;
    }
}
```

Escape dismisses the dialog. For a plain-text confirmation there is also
`dialogs::confirm_dialog(ctx, title, message, confirm_label)`. A dialog does
not block input to the rest of the UI by itself; the application decides
whether to keep drawing the background while one is open.

## Reporting with toasts

`Toasts` is a capped queue (at most four visible). Push a toast when
something happens and call `show` every frame.

```rust
use faseela_ui::toasts::{Toast, ToastTone, Toasts};

let mut toasts = Toasts::new();
toasts.push(
    Toast::new(ToastTone::Success, "Note saved")
        .message("Stored in app storage.")
        .duration(4.0),
);
// Every frame:
toasts.show(ui.ctx());
```

Toasts stamp their creation time on the first frame they are shown, expire
after their duration, ask for a repaint when the next one expires, and can be
dismissed early. Tones are `Info`, `Success`, `Warning`, and `Error`.

## What the library still does not own

The application frame is now complete: shell, settings, routing, commands,
store, state, docking, extensions, dialogs, toasts, lifecycle, command
palette, keyboard shortcuts, and menus. What stays deliberately outside is
everything below and beside the frame: the window itself and the event loop
(`eframe` owns those), the storage backend (`AppSettings::encode` and
`Store::encode` are strings, not a backend), and process-level concerns —
background work, crash recovery, and updates. Applications keep those
decisions; the notes example shows one minimal way to wire the frame with
`eframe` storage.
