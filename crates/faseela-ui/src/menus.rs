//! Menu bars: declarative menus for desktop applications.
//!
//! An application describes its menus as data — [`MenuBar`] holds
//! [`Menu`]s, a menu holds [`MenuEntry`]s (an [`MenuItem`], a separator, or
//! a submenu) — and [`MenuBar::show`] renders the bar and returns the id of
//! the item clicked this frame, if any. The application decides what the id
//! means, usually dispatching a command on its
//! [`CommandBus`](crate::commands::CommandBus). The menu bar itself keeps
//! no state: egui owns the open-popup state, so an application rebuilds
//! its `MenuBar` every frame from its current state (which is also how a
//! menu item's `enabled` flag follows the selection).
//!
//! ```rust
//! use egui::{Key, KeyboardShortcut, Modifiers};
//! use faseela_ui::menus::{Menu, MenuBar, MenuEntry, MenuItem};
//!
//! let bar = MenuBar::new(vec![Menu::new(
//!     "File",
//!     vec![
//!         MenuEntry::Item(
//!             MenuItem::new("new", "New note")
//!                 .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::N)),
//!         ),
//!         MenuEntry::Separator,
//!         MenuEntry::Item(MenuItem::new("delete", "Delete note").enabled(false)),
//!     ],
//! )]);
//! assert_eq!(bar.menus()[0].label, "File");
//! assert_eq!(bar.menus()[0].items.len(), 3);
//! ```

use egui::{KeyboardShortcut, Ui};

use crate::shortcuts::format_shortcut;

/// One clickable item in a menu.
///
/// The `id` is what [`MenuBar::show`] returns when the item is clicked;
/// the application matches on it. The `shortcut`, when set, is shown next
/// to the label (inline, not right-aligned — egui's menu buttons take a
/// single text). `checked` is `None` for a plain item and `Some(state)`
/// for a checkable one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub id: String,
    pub label: String,
    pub shortcut: Option<KeyboardShortcut>,
    pub enabled: bool,
    pub checked: Option<bool>,
}

impl MenuItem {
    /// An enabled, unchecked item with no shortcut.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            shortcut: None,
            enabled: true,
            checked: None,
        }
    }

    /// Show this shortcut next to the label.
    pub fn shortcut(mut self, shortcut: KeyboardShortcut) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    /// Whether the item can be clicked. A disabled item is shown greyed
    /// out and never reports a click.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Make the item checkable, with this initial state. A checked item
    /// shows a check mark before its label.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }
}

/// One entry in a menu: an item, a separator line, or a submenu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuEntry {
    /// A clickable item.
    Item(MenuItem),
    /// A horizontal separator line.
    Separator,
    /// A submenu that opens to the side.
    Submenu {
        /// The submenu's label in its parent menu.
        label: String,
        /// The submenu's entries.
        items: Vec<MenuEntry>,
    },
}

impl MenuEntry {
    /// A clickable item.
    pub fn item(item: MenuItem) -> Self {
        Self::Item(item)
    }

    /// A horizontal separator line.
    pub fn separator() -> Self {
        Self::Separator
    }

    /// A submenu that opens to the side.
    pub fn submenu(label: impl Into<String>, items: Vec<MenuEntry>) -> Self {
        Self::Submenu {
            label: label.into(),
            items,
        }
    }
}

/// One top-level menu in a menu bar: a label and its entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Menu {
    /// The label shown in the menu bar.
    pub label: String,
    /// The menu's entries, in order.
    pub items: Vec<MenuEntry>,
}

impl Menu {
    /// A menu with this label and these entries.
    pub fn new(label: impl Into<String>, items: Vec<MenuEntry>) -> Self {
        Self {
            label: label.into(),
            items,
        }
    }
}

/// A menu bar: a row of menus across the top of the window.
///
/// The bar keeps no state of its own — egui owns which menu is open — so
/// an application builds a fresh `MenuBar` every frame from its current
/// state and calls [`show`](Self::show) at the top of `App::ui`, before
/// the shell:
///
/// ```ignore
/// if let Some(id) = bar.show(ui) {
///     commands.dispatch(command_for(&id));
/// }
/// ```
///
/// No panel is needed: the [`Shell`](crate::app::Shell) is plain layout
/// inside the application's `Ui`, not an egui panel, so the bar takes a
/// strip at the top and the shell flows below it.
#[derive(Clone, Debug, Default)]
pub struct MenuBar {
    menus: Vec<Menu>,
}

impl MenuBar {
    /// A menu bar with these menus, in order.
    pub fn new(menus: Vec<Menu>) -> Self {
        Self { menus }
    }

    /// The menus, in order.
    pub fn menus(&self) -> &[Menu] {
        &self.menus
    }

    /// Render the bar and return the id of the item clicked this frame, if
    /// any. Clicking an item closes the menu it was in.
    pub fn show(&self, ui: &mut Ui) -> Option<String> {
        let mut selected = None;
        egui::menu::MenuBar::new().ui(ui, |ui| {
            for menu in &self.menus {
                ui.menu_button(&menu.label, |ui| {
                    render_entries(ui, &menu.items, &mut selected);
                });
            }
        });
        selected
    }
}

/// Render one menu's entries, recording the clicked item's id.
fn render_entries(ui: &mut Ui, entries: &[MenuEntry], selected: &mut Option<String>) {
    for entry in entries {
        match entry {
            MenuEntry::Separator => {
                ui.separator();
            }
            MenuEntry::Submenu { label, items } => {
                ui.menu_button(label, |ui| {
                    render_entries(ui, items, selected);
                });
            }
            MenuEntry::Item(item) => {
                let mut text = String::new();
                if item.checked == Some(true) {
                    text.push_str("✓ ");
                }
                text.push_str(&item.label);
                if let Some(shortcut) = &item.shortcut {
                    text.push_str("   ");
                    text.push_str(&format_shortcut(shortcut));
                }
                if ui
                    .add_enabled(item.enabled, egui::Button::new(text))
                    .clicked()
                {
                    *selected = Some(item.id.clone());
                    ui.close();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};

    fn menus() -> MenuBar {
        MenuBar::new(vec![
            Menu::new(
                "File",
                vec![
                    MenuEntry::Item(
                        MenuItem::new("new", "New note")
                            .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::N)),
                    ),
                    MenuEntry::Item(MenuItem::new("save", "Save note")),
                    MenuEntry::Separator,
                    MenuEntry::Submenu {
                        label: "Recent".to_owned(),
                        items: vec![MenuEntry::Item(MenuItem::new("recent-1", "First note"))],
                    },
                    MenuEntry::Item(MenuItem::new("delete", "Delete note").enabled(false)),
                ],
            ),
            Menu::new(
                "View",
                vec![MenuEntry::Item(MenuItem::new("palette", "Command palette"))],
            ),
        ])
    }

    /// Run one egui frame with the given events, rendering the menu bar,
    /// and return what `show` returned plus whether any popup was open
    /// during the pass. The popup state is read inside the pass, after the
    /// bar renders: `Context::any_popup_open` reads the current pass
    /// state, so reading it after the frame ends sees nothing. The
    /// returned output's texture delta is cleared, the way the palette
    /// tests do it.
    fn frame(ctx: &Context, events: Vec<Event>, bar: &MenuBar) -> (Option<String>, bool) {
        let mut selected = None;
        let mut popup_open = false;
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                focused: true,
                events,
                ..Default::default()
            },
            |ui| {
                selected = bar.show(ui);
                popup_open = ui.ctx().any_popup_open();
            },
        );
        output.textures_delta.clear();
        (selected, popup_open)
    }

    fn move_to(pos: Pos2) -> Vec<Event> {
        vec![Event::PointerMoved(pos)]
    }

    fn click_at(pos: Pos2) -> Vec<Event> {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ]
    }

    #[test]
    fn menu_model_holds_its_shape() {
        let bar = menus();
        assert_eq!(bar.menus().len(), 2);
        assert_eq!(bar.menus()[0].label, "File");
        assert_eq!(bar.menus()[0].items.len(), 5);
        let item = MenuItem::new("save", "Save note")
            .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::S))
            .checked(true);
        assert_eq!(
            item.shortcut,
            Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::S))
        );
        assert_eq!(item.checked, Some(true));
        assert!(item.enabled);
        assert_eq!(MenuEntry::separator(), MenuEntry::Separator);
    }

    #[test]
    fn show_returns_none_without_a_click() {
        let ctx = Context::default();
        let bar = menus();
        let (selected, _) = frame(&ctx, vec![], &bar);
        assert_eq!(selected, None);
    }

    #[test]
    fn clicking_a_menu_item_returns_its_id_and_closes_the_menu() {
        let ctx = Context::default();
        let bar = menus();
        // The bar renders at the top-left of the Ui; the "File" button is
        // the first one, so a point near the left of the first row is
        // inside it. The pointer must rest there for a frame before the
        // press: the hit test is computed from the previous pass.
        let file = Pos2::new(18.0, 12.0);
        let (selected, popup_open) = frame(&ctx, move_to(file), &bar);
        assert_eq!(selected, None);
        assert!(!popup_open);
        let (selected, popup_open) = frame(&ctx, click_at(file), &bar);
        assert_eq!(selected, None);
        assert!(popup_open, "the File menu should be open");

        // The popup opens below the bar; its first item ("New note") is
        // the first row, so a point near the left of that row is inside
        // it.
        let new_note = Pos2::new(30.0, 38.0);
        let (selected, popup_open) = frame(&ctx, move_to(new_note), &bar);
        assert_eq!(selected, None);
        assert!(popup_open);
        let (selected, _) = frame(&ctx, click_at(new_note), &bar);
        assert_eq!(selected.as_deref(), Some("new"));
        // The menu closes on the click, so the next frame shows no popup.
        let (selected, popup_open) = frame(&ctx, vec![], &bar);
        assert_eq!(selected, None);
        assert!(!popup_open, "the menu should be closed");
    }

    #[test]
    fn clicking_a_submenu_item_returns_its_id_and_closes_the_menu() {
        let ctx = Context::default();
        let bar = menus();
        let file = Pos2::new(18.0, 12.0);
        frame(&ctx, move_to(file), &bar);
        let (_, popup_open) = frame(&ctx, click_at(file), &bar);
        assert!(popup_open, "the File menu should be open");

        // The "Recent" submenu button is the fourth row (New, Save,
        // separator, Recent); hovering it opens the submenu to the right.
        // The hover rests for a frame first: the hit test is computed
        // from the previous pass.
        let recent = Pos2::new(30.0, 92.0);
        frame(&ctx, move_to(recent), &bar);
        let (_, popup_open) = frame(&ctx, move_to(recent), &bar);
        assert!(popup_open);
        // The submenu's only item sits beside the Recent row, to the
        // right of the parent popup. Its x-range depends on the parent
        // popup's width, which depends on the font: probed, the item
        // spans x ~165-275 in the lib-only build and ~130-195 in the
        // feature-unified workspace build, so x=180 is inside both.
        let first = Pos2::new(180.0, 92.0);
        frame(&ctx, move_to(first), &bar);
        let (selected, popup_open) = frame(&ctx, move_to(first), &bar);
        assert_eq!(selected, None);
        assert!(popup_open);
        let (selected, _) = frame(&ctx, click_at(first), &bar);
        assert_eq!(selected.as_deref(), Some("recent-1"));
        // The whole menu chain closes, not just the submenu.
        let (selected, popup_open) = frame(&ctx, vec![], &bar);
        assert_eq!(selected, None);
        assert!(!popup_open, "the menu chain should be closed");
    }

    #[test]
    fn clicking_a_disabled_item_selects_nothing() {
        let ctx = Context::default();
        let bar = menus();
        let file = Pos2::new(18.0, 12.0);
        frame(&ctx, move_to(file), &bar);
        let (_, popup_open) = frame(&ctx, click_at(file), &bar);
        assert!(popup_open, "the File menu should be open");

        // The disabled "Delete note" item is the last row of the File
        // menu; the popup ends near y=105, so its center is near y=100
        // (probed: clicks at y=100 and y=103 keep the menu open, while
        // y=106 and below are outside the popup and close it).
        let delete = Pos2::new(30.0, 100.0);
        frame(&ctx, move_to(delete), &bar);
        let (selected, _) = frame(&ctx, click_at(delete), &bar);
        assert_eq!(selected, None);
        // Clicking a disabled item must not close the menu.
        let (_, popup_open) = frame(&ctx, vec![], &bar);
        assert!(popup_open);
    }
}
