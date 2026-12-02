# Building an application with Faseela UI

The library owns presentation; the application owns routes, commands, form
values, selection, and persistence. This guide shows the frame that connects
the two: `app::Shell`, `app::AppSettings`, `dialogs::Dialog`, and
`toasts::Toasts`. The complete working example is `examples/notes`.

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
    .subtitle("faseela-ui 0.2")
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

There is deliberately no router, command bus, global app state, docking
model, or persistence layer. The shell is presentation: it does not know what
a section means, and `AppSettings::encode` is a string, not a storage
backend. Applications keep those decisions — the notes example shows one
minimal way to wire them with `eframe` storage.
