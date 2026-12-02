//! Keyboard shortcuts: binding keys to commands.
//!
//! A shortcut is an [`egui::KeyboardShortcut`]: a set of modifiers plus one
//! logical key. The library does not invent its own shortcut type — egui
//! already has one, with formatting (`KeyboardShortcut::format`) and a
//! text-editing conflict check
//! (`KeyboardShortcut::conflicts_with_text_editing`). What this module adds
//! is the missing half: parsing a shortcut from text
//! ([`parse_shortcut`]), formatting one for the current platform
//! ([`format_shortcut`]), and a small binding table ([`ShortcutRegistry`])
//! that turns pressed shortcuts into commands on the application's
//! [`CommandBus`](crate::commands::CommandBus).
//!
//! A typical application builds one registry at startup, binds its
//! commands, and polls it once per frame:
//!
//! ```rust
//! use egui::{Key, KeyboardShortcut, Modifiers};
//! use faseela_ui::commands::CommandBus;
//! use faseela_ui::shortcuts::ShortcutRegistry;
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Eq)]
//! enum AppCommand {
//!     Save,
//!     New,
//! }
//!
//! let mut shortcuts = ShortcutRegistry::new();
//! shortcuts.bind(
//!     KeyboardShortcut::new(Modifiers::COMMAND, Key::S),
//!     AppCommand::Save,
//! );
//! shortcuts.bind(
//!     KeyboardShortcut::new(Modifiers::COMMAND, Key::N),
//!     AppCommand::New,
//! );
//! assert_eq!(
//!     shortcuts.shortcut_for(&AppCommand::Save),
//!     Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::S))
//! );
//! assert_eq!(
//!     shortcuts.command_for(&KeyboardShortcut::new(Modifiers::COMMAND, Key::S)),
//!     Some(&AppCommand::Save)
//! );
//! ```

use egui::{Context, Key, KeyboardShortcut, ModifierNames, Modifiers};

/// The shortcut type: a set of modifiers plus one logical key.
///
/// `COMMAND` is the logical command key — Ctrl on Windows and Linux, Cmd on
/// macOS. Bind `COMMAND` for shortcuts that should feel native everywhere,
/// and `CTRL` only when the shortcut really means the physical Ctrl key.
pub type Shortcut = KeyboardShortcut;

/// Format a shortcut the way the current platform shows it, e.g. `Ctrl+S`
/// on Windows and Linux, `Cmd+S` on macOS.
pub fn format_shortcut(shortcut: &KeyboardShortcut) -> String {
    shortcut.format(&ModifierNames::NAMES, cfg!(target_os = "macos"))
}

/// Parse a shortcut from text, e.g. `"Ctrl+S"`, `"Cmd+Shift+N"`, `"F5"`,
/// `"Escape"`.
///
/// The parts are joined with `+` and matched case-insensitively. `Ctrl`
/// (or `Control`) and `Cmd` (or `Command`) both mean the logical command
/// key — Ctrl on Windows and Linux, Cmd on macOS; `Alt` (or `Option`) and
/// `Shift` are the other modifiers. The key is a single letter (`A`–`Z`), a
/// digit (`0`–`9`), an F-key (`F1`–`F12`), or a named key: `Enter`, `Escape`,
/// `Tab`, `Space`, `Delete`, `Backspace`, `Home`, `End`, `PageUp`,
/// `PageDown`, `Insert`, and the arrow keys. Anything else — an empty
/// string, a trailing `+`, an unknown name, or two keys — returns `None`.
///
/// A shortcut that really means the physical Ctrl key (as opposed to the
/// logical command key) cannot be written this way; construct it with
/// [`KeyboardShortcut::new`] and [`Modifiers::CTRL`] instead.
pub fn parse_shortcut(text: &str) -> Option<KeyboardShortcut> {
    let parts: Vec<&str> = text.split('+').map(str::trim).collect();
    if parts.is_empty() || parts.iter().any(|part| part.is_empty()) {
        return None;
    }
    let mut modifiers = Modifiers::NONE;
    let mut key: Option<Key> = None;
    for part in parts {
        let lower = part.to_ascii_lowercase();
        match lower.as_str() {
            "ctrl" | "control" | "cmd" | "command" => modifiers |= Modifiers::COMMAND,
            "alt" | "option" => modifiers |= Modifiers::ALT,
            "shift" => modifiers |= Modifiers::SHIFT,
            _ => {
                if key.is_some() {
                    return None;
                }
                key = Some(parse_key(&lower)?);
            }
        }
    }
    Some(KeyboardShortcut::new(modifiers, key?))
}

/// Parse one key name (already lowercased) for [`parse_shortcut`].
fn parse_key(name: &str) -> Option<Key> {
    if name.len() == 1 {
        let ch = name.as_bytes()[0];
        if ch.is_ascii_lowercase() {
            return Key::from_name(&name.to_ascii_uppercase());
        }
        if ch.is_ascii_digit() {
            return Key::from_name(name);
        }
        return None;
    }
    match name {
        "enter" | "return" => Some(Key::Enter),
        "escape" | "esc" => Some(Key::Escape),
        "tab" => Some(Key::Tab),
        "space" => Some(Key::Space),
        "delete" | "del" => Some(Key::Delete),
        "backspace" => Some(Key::Backspace),
        "home" => Some(Key::Home),
        "end" => Some(Key::End),
        "pageup" | "pgup" => Some(Key::PageUp),
        "pagedown" | "pgdn" => Some(Key::PageDown),
        "insert" | "ins" => Some(Key::Insert),
        "up" | "arrowup" => Some(Key::ArrowUp),
        "down" | "arrowdown" => Some(Key::ArrowDown),
        "left" | "arrowleft" => Some(Key::ArrowLeft),
        "right" | "arrowright" => Some(Key::ArrowRight),
        _ => Key::from_name(&name.to_ascii_uppercase()),
    }
}

/// A binding table from shortcuts to commands.
///
/// Bindings are kept in the order they were added, and [`poll`](Self::poll)
/// returns the first binding whose shortcut was pressed — so bind the most
/// specific shortcut first: egui matches logically, meaning extra Shift and
/// Alt are ignored, and a pressed `Ctrl+Shift+S` would otherwise match a
/// plain `Ctrl+S` binding before a `Ctrl+Shift+S` one. (This is egui's own
/// rule, documented on [`egui::InputState::consume_key`].)
///
/// The registry owns no input of its own: the application calls [`poll`](Self::poll)
/// once per frame and dispatches the returned command on its command bus.
#[derive(Clone, Debug, Default)]
pub struct ShortcutRegistry<C> {
    bindings: Vec<(KeyboardShortcut, C)>,
}

impl<C> ShortcutRegistry<C> {
    /// An empty registry.
    pub fn new() -> Self {
        Self {
            bindings: Vec::new(),
        }
    }

    /// Bind a shortcut to a command, replacing any earlier binding for the
    /// same shortcut and returning the command it replaced, if any. The new
    /// binding takes the replaced binding's place in the check order.
    pub fn bind(&mut self, shortcut: KeyboardShortcut, command: C) -> Option<C> {
        if let Some((_, old)) = self
            .bindings
            .iter_mut()
            .find(|(bound, _)| *bound == shortcut)
        {
            return Some(std::mem::replace(old, command));
        }
        self.bindings.push((shortcut, command));
        None
    }

    /// Remove the binding for a shortcut, returning its command if there
    /// was one.
    pub fn unbind(&mut self, shortcut: &KeyboardShortcut) -> Option<C> {
        let index = self
            .bindings
            .iter()
            .position(|(bound, _)| bound == shortcut)?;
        Some(self.bindings.remove(index).1)
    }

    /// The command bound to this exact shortcut, if any.
    pub fn command_for(&self, shortcut: &KeyboardShortcut) -> Option<&C> {
        self.bindings
            .iter()
            .find(|(bound, _)| bound == shortcut)
            .map(|(_, command)| command)
    }

    /// The shortcut bound to this command, if any. When a command is bound
    /// under several shortcuts, the first one added wins.
    pub fn shortcut_for(&self, command: &C) -> Option<KeyboardShortcut>
    where
        C: PartialEq,
    {
        self.bindings
            .iter()
            .find(|(_, bound)| bound == command)
            .map(|(shortcut, _)| *shortcut)
    }

    /// All bindings, in the order they are checked by [`poll`](Self::poll).
    pub fn bindings(&self) -> &[(KeyboardShortcut, C)] {
        &self.bindings
    }

    /// How many shortcuts are bound.
    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    /// Whether no shortcut is bound.
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    /// Remove every binding.
    pub fn clear(&mut self) {
        self.bindings.clear();
    }
}

impl<C: Clone> ShortcutRegistry<C> {
    /// Check egui's input once and return the command whose shortcut was
    /// pressed, if any.
    ///
    /// Bindings are checked in the order they were added and the first
    /// match wins — and the match consumes the key event, so the same press
    /// is never reported twice and never reaches a text field as input.
    /// Shortcuts that would interfere with editing text (plain keys, or
    /// Alt/Shift with an arrow or Home/End) are skipped while a widget has
    /// keyboard focus; see
    /// [`KeyboardShortcut::conflicts_with_text_editing`].
    pub fn poll(&self, ctx: &Context) -> Option<C> {
        let wants_text = ctx.egui_wants_keyboard_input();
        for (shortcut, command) in &self.bindings {
            if shortcut.conflicts_with_text_editing() && wants_text {
                continue;
            }
            if ctx.input_mut(|input| input.consume_shortcut(shortcut)) {
                return Some(command.clone());
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Pos2, RawInput, Rect, vec2};

    fn shortcut(text: &str) -> KeyboardShortcut {
        parse_shortcut(text).expect("the test shortcut must parse")
    }

    fn frame_input(events: Vec<Event>) -> RawInput {
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            focused: true,
            events,
            ..Default::default()
        }
    }

    fn key_press(modifiers: Modifiers, key: Key) -> RawInput {
        frame_input(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }])
    }

    #[test]
    fn parses_modifiers_and_keys() {
        assert_eq!(
            parse_shortcut("Ctrl+S"),
            Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::S))
        );
        assert_eq!(
            parse_shortcut("cmd+shift+n"),
            Some(KeyboardShortcut::new(
                Modifiers::COMMAND | Modifiers::SHIFT,
                Key::N
            ))
        );
        assert_eq!(
            parse_shortcut("Ctrl+Alt+Delete"),
            Some(KeyboardShortcut::new(
                Modifiers::COMMAND | Modifiers::ALT,
                Key::Delete
            ))
        );
        assert_eq!(
            parse_shortcut("F5"),
            Some(KeyboardShortcut::new(Modifiers::NONE, Key::F5))
        );
        assert_eq!(
            parse_shortcut("Escape"),
            Some(KeyboardShortcut::new(Modifiers::NONE, Key::Escape))
        );
        assert_eq!(
            parse_shortcut("Ctrl+ArrowLeft"),
            Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::ArrowLeft))
        );
    }

    #[test]
    fn rejects_bad_shortcuts() {
        assert_eq!(parse_shortcut(""), None);
        assert_eq!(parse_shortcut("Ctrl+"), None);
        assert_eq!(parse_shortcut("+S"), None);
        assert_eq!(parse_shortcut("Ctrl+Foo"), None);
        assert_eq!(parse_shortcut("Ctrl+S+X"), None);
        assert_eq!(parse_shortcut("Ctrl+ "), None);
    }

    #[test]
    fn formats_and_round_trips() {
        assert_eq!(format_shortcut(&shortcut("Ctrl+S")), "Ctrl+S");
        assert_eq!(format_shortcut(&shortcut("Ctrl+Shift+N")), "Ctrl+Shift+N");
        assert_eq!(format_shortcut(&shortcut("F5")), "F5");
        for text in ["Ctrl+S", "Ctrl+Shift+N", "Ctrl+Alt+Delete", "F5", "Escape"] {
            assert_eq!(format_shortcut(&shortcut(text)), text);
        }
    }

    #[test]
    fn registry_binds_replaces_and_unbinds() {
        let mut registry = ShortcutRegistry::new();
        assert!(registry.is_empty());
        assert_eq!(registry.bind(shortcut("Ctrl+S"), "save"), None);
        assert_eq!(registry.bind(shortcut("Ctrl+N"), "new"), None);
        assert_eq!(registry.len(), 2);
        assert_eq!(registry.command_for(&shortcut("Ctrl+S")), Some(&"save"));
        assert_eq!(registry.shortcut_for(&"new"), Some(shortcut("Ctrl+N")));
        assert_eq!(registry.shortcut_for(&"missing"), None);
        assert_eq!(registry.bind(shortcut("Ctrl+S"), "save-as"), Some("save"));
        assert_eq!(registry.len(), 2);
        assert_eq!(registry.command_for(&shortcut("Ctrl+S")), Some(&"save-as"));
        assert_eq!(registry.unbind(&shortcut("Ctrl+N")), Some("new"));
        assert_eq!(registry.unbind(&shortcut("Ctrl+N")), None);
        assert_eq!(registry.len(), 1);
        registry.clear();
        assert!(registry.is_empty());
    }

    /// Run one egui frame with the given raw input, polling the registry
    /// inside it, and return what `poll` returned.
    fn poll_once<C: Clone>(registry: &ShortcutRegistry<C>, raw_input: RawInput) -> Option<C> {
        let ctx = egui::Context::default();
        let mut found = None;
        let mut output = ctx.run_ui(raw_input, |ui| {
            found = registry.poll(ui.ctx());
        });
        output.textures_delta.clear();
        found
    }

    #[test]
    fn poll_returns_the_pressed_command() {
        let mut registry = ShortcutRegistry::new();
        registry.bind(shortcut("Ctrl+S"), "save");
        registry.bind(shortcut("Ctrl+N"), "new");

        assert_eq!(
            poll_once(&registry, key_press(Modifiers::COMMAND, Key::S)),
            Some("save")
        );
        assert_eq!(
            poll_once(&registry, key_press(Modifiers::COMMAND, Key::N)),
            Some("new")
        );
        // The same key without the modifier is not a match.
        assert_eq!(
            poll_once(&registry, key_press(Modifiers::NONE, Key::S)),
            None
        );
        // An unbound key is not a match.
        assert_eq!(
            poll_once(&registry, key_press(Modifiers::COMMAND, Key::X)),
            None
        );
    }

    #[test]
    fn poll_checks_specific_bindings_first() {
        let mut registry = ShortcutRegistry::new();
        // The specific binding must come first: egui matches logically, so
        // Ctrl+Shift+S would also match a plain Ctrl+S binding.
        registry.bind(shortcut("Ctrl+Shift+S"), "save-as");
        registry.bind(shortcut("Ctrl+S"), "save");

        assert_eq!(
            poll_once(
                &registry,
                key_press(Modifiers::COMMAND | Modifiers::SHIFT, Key::S)
            ),
            Some("save-as")
        );
        assert_eq!(
            poll_once(&registry, key_press(Modifiers::COMMAND, Key::S)),
            Some("save")
        );
    }

    #[test]
    fn poll_skips_text_editing_shortcuts_while_a_field_has_focus() {
        let mut registry = ShortcutRegistry::new();
        registry.bind(shortcut("Delete"), "delete");

        // No widget has focus: the plain key fires.
        assert_eq!(
            poll_once(&registry, key_press(Modifiers::NONE, Key::Delete)),
            Some("delete")
        );

        // With a text field focused, the same press is skipped: Delete is
        // a text-editing key, and the field must keep it. The field is
        // rendered again in the second frame so its focus survives.
        let ctx = egui::Context::default();
        let mut text = String::new();
        let mut output = ctx.run_ui(frame_input(vec![]), |ui| {
            let response =
                ui.add(egui::TextEdit::singleline(&mut text).id(egui::Id::unique("poll-text")));
            response.request_focus();
        });
        output.textures_delta.clear();
        let mut found = None;
        let mut output = ctx.run_ui(key_press(Modifiers::NONE, Key::Delete), |ui| {
            ui.add(egui::TextEdit::singleline(&mut text).id(egui::Id::unique("poll-text")));
            found = registry.poll(ui.ctx());
        });
        output.textures_delta.clear();
        assert_eq!(found, None);
    }
}
