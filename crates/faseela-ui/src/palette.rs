//! Command palette: a searchable list of the application's commands.
//!
//! A [`CommandPalette`] holds the application's [`PaletteItem`]s, filters
//! them with a dependency-free fuzzy match as the user types, and renders
//! a centered window with keyboard navigation (Up/Down to move, Enter to
//! run, Escape to dismiss). The application owns the `open` boolean and
//! calls [`CommandPalette::show`] while it is true; the returned
//! [`PaletteResponse`] says what happened this frame.
//!
//! ```
//! use faseela_ui::palette::{CommandPalette, PaletteItem};
//!
//! let mut palette = CommandPalette::new(vec![
//!     PaletteItem::new("save", "Save note"),
//!     PaletteItem::new("new", "New note").keywords(["create", "add"]),
//! ]);
//! palette.set_query("sav");
//! assert_eq!(palette.matches().len(), 1);
//! assert_eq!(palette.selected_item().unwrap().id, "save");
//! ```
//!
//! There is deliberately no command execution here: selecting an item
//! returns its id, and the application decides what that id means —
//! usually dispatching a command on its [`CommandBus`](crate::commands::CommandBus).
//! The palette also keeps no history and no recent-items list: the item
//! order the application gives is the order results appear in (after the
//! fuzzy score).

use crate::{forms::TextField, theme, widgets::EmptyState};
use egui::{Align2, Context, CornerRadius, FontId, Id, Key, Modifiers, Sense, vec2};

/// One command the palette can run: an id the application matches on, a
/// title the user reads, an optional subtitle, and keywords that match
/// without being shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteItem {
    /// Stable id, returned on selection.
    pub id: String,
    /// Title shown in the list.
    pub title: String,
    /// Smaller text shown under the title, if any.
    pub subtitle: Option<String>,
    /// Extra words that match, such as synonyms.
    pub keywords: Vec<String>,
}

impl PaletteItem {
    /// An item with an id and a title.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            keywords: Vec::new(),
        }
    }

    /// Smaller text shown under the title.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Extra words that match without being shown.
    pub fn keywords(mut self, keywords: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.keywords = keywords.into_iter().map(Into::into).collect();
        self
    }

    /// Everything the query matches against: title, subtitle, keywords.
    fn haystack(&self) -> String {
        let mut parts = vec![self.title.clone()];
        if let Some(subtitle) = &self.subtitle {
            parts.push(subtitle.clone());
        }
        parts.extend(self.keywords.iter().cloned());
        parts.join(" ")
    }
}

/// Fuzzy-match `query` against `haystack`, case-insensitively, as a
/// subsequence. Returns a score (higher is better) or `None` when the
/// query is not a subsequence. An empty query matches everything with the
/// same top score, so results stay in item order.
pub fn fuzzy_score(query: &str, haystack: &str) -> Option<i32> {
    let query: Vec<char> = query.to_lowercase().chars().collect();
    if query.is_empty() {
        return Some(1_000);
    }
    let haystack: Vec<char> = haystack.to_lowercase().chars().collect();
    let mut gaps = 0i32;
    let mut first: Option<i32> = None;
    let mut position = 0usize;
    let mut run = 0i32;
    let mut best_run = 0i32;
    for wanted in &query {
        let mut found = false;
        while position < haystack.len() {
            let ch = haystack[position];
            position += 1;
            if ch == *wanted {
                if first.is_none() {
                    first = Some((position - 1) as i32);
                }
                run += 1;
                best_run = best_run.max(run);
                found = true;
                break;
            }
            run = 0;
            if first.is_some() {
                gaps += 1;
            }
        }
        if !found {
            return None;
        }
    }
    // Earlier first match, fewer gaps, and longer consecutive runs win.
    Some(1_000 - first.unwrap_or(0) * 10 - gaps + best_run * 20)
}

/// What the user did with the palette this frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaletteResponse {
    /// The id of the item the user ran (Enter or click), if any.
    pub selected: Option<String>,
    /// Escape was pressed.
    pub dismissed: bool,
}

/// The palette's state: its items, the current query, and the selected
/// match. The application owns one instance and renders it while open.
#[derive(Clone, Debug, Default)]
pub struct CommandPalette {
    items: Vec<PaletteItem>,
    query: String,
    selected: usize,
}

const ROW_HEIGHT: f32 = 44.0;
const MAX_LIST_HEIGHT: f32 = 308.0;

impl CommandPalette {
    /// A palette over these items, with an empty query.
    pub fn new(items: Vec<PaletteItem>) -> Self {
        Self {
            items,
            query: String::new(),
            selected: 0,
        }
    }

    /// Replace the items (for example when the open note changes). The
    /// query is kept; the selection resets to the first match.
    pub fn set_items(&mut self, items: Vec<PaletteItem>) {
        self.items = items;
        self.selected = 0;
    }

    /// All items, in the order they were given.
    pub fn items(&self) -> &[PaletteItem] {
        &self.items
    }

    /// The current query.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Set the query; the selection resets to the first match.
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
        self.selected = 0;
    }

    /// Clear the query; the selection resets to the first item.
    pub fn clear_query(&mut self) {
        self.query.clear();
        self.selected = 0;
    }

    /// The items matching the query, best score first (ties keep item
    /// order).
    pub fn matches(&self) -> Vec<&PaletteItem> {
        self.matched_indices()
            .into_iter()
            .map(|index| &self.items[index])
            .collect()
    }

    /// Indices of the matching items, best score first (ties keep item
    /// order). The render path uses indices so the query can be edited
    /// while the matches are being drawn.
    fn matched_indices(&self) -> Vec<usize> {
        let mut scored: Vec<(i32, usize)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                fuzzy_score(&self.query, &item.haystack()).map(|score| (score, index))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        scored.into_iter().map(|(_, index)| index).collect()
    }

    /// The currently selected match, if any.
    pub fn selected_item(&self) -> Option<&PaletteItem> {
        self.matches().into_iter().nth(self.selected)
    }

    /// Move the selection by `delta` rows, wrapping around. Does nothing
    /// when there are no matches.
    pub fn move_selection(&mut self, delta: isize) {
        let count = self.matches().len();
        if count == 0 {
            self.selected = 0;
            return;
        }
        let count = count as isize;
        let next = self.selected as isize + delta;
        self.selected = next.rem_euclid(count) as usize;
    }

    /// Select the match at `index`. Returns whether it exists.
    pub fn select(&mut self, index: usize) -> bool {
        if index < self.matches().len() {
            self.selected = index;
            true
        } else {
            false
        }
    }

    /// Render the palette as a centered window and return what the user
    /// did this frame. Up/Down move the selection, Enter runs the
    /// selected item, Escape dismisses, and clicking a row runs it.
    pub fn show(&mut self, ctx: &Context) -> PaletteResponse {
        let mut response = PaletteResponse::default();
        let query_id = Id::unique("faseela-palette-query");
        // Keep the query field focused while the palette is open.
        if !ctx.memory(|memory| memory.has_focus(query_id)) {
            ctx.memory_mut(|memory| memory.request_focus(query_id));
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            self.move_selection(1);
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            self.move_selection(-1);
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter)) {
            response.selected = self.selected_item().map(|item| item.id.clone());
        }
        if ctx.input(|input| input.key_pressed(Key::Escape)) {
            response.dismissed = true;
        }

        let matches = self.matched_indices();
        let selected = self.selected.min(matches.len().saturating_sub(1));
        self.selected = selected;
        egui::Window::new("Command palette")
            .anchor(Align2::CENTER_TOP, [0.0, 64.0])
            .collapsible(false)
            .resizable(false)
            .default_width(480.0)
            .show(ctx, |ui| {
                TextField::new(&mut self.query)
                    .hint("Type a command…")
                    .id(query_id)
                    .show(ui);
                ui.add_space(8.0);
                if matches.is_empty() {
                    EmptyState::new("No matching commands")
                        .description("Try a different search.")
                        .show(ui);
                    return;
                }
                let tokens = theme::active_tokens(ui.ctx());
                let width = ui.available_width().max(1.0);
                egui::ScrollArea::vertical()
                    .max_height(MAX_LIST_HEIGHT)
                    .show(ui, |ui| {
                        for (position, &index) in matches.iter().enumerate() {
                            let item = &self.items[index];
                            let is_selected = position == self.selected;
                            // Reserve the row's space without registering a
                            // widget: the `interact` below is the row's only
                            // interaction, so clicks land on it.
                            let (_, rect) = ui.allocate_space(vec2(width, ROW_HEIGHT));
                            let id = Id::unique("faseela-palette-row").with(item.id.as_str());
                            let item_response = ui.interact(rect, id, Sense::click());
                            let fill = if is_selected {
                                tokens.selection
                            } else if item_response.hovered() {
                                tokens.hover
                            } else {
                                tokens.elevated_surface
                            };
                            let fore = if is_selected {
                                tokens.on_primary
                            } else {
                                tokens.text
                            };
                            ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
                            ui.painter().text(
                                rect.left_top() + vec2(10.0, 11.0),
                                Align2::LEFT_TOP,
                                &item.title,
                                FontId::proportional(13.0),
                                fore,
                            );
                            if let Some(subtitle) = &item.subtitle {
                                ui.painter().text(
                                    rect.left_top() + vec2(10.0, 28.0),
                                    Align2::LEFT_TOP,
                                    subtitle,
                                    FontId::proportional(11.0),
                                    if is_selected {
                                        tokens.on_primary
                                    } else {
                                        tokens.muted_text
                                    },
                                );
                            }
                            if item_response.clicked() {
                                self.selected = position;
                                response.selected = Some(item.id.clone());
                            }
                        }
                    });
            });
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Ui, vec2};

    fn frame(ctx: &Context, events: Vec<Event>, add: impl FnMut(&mut Ui)) -> egui::FullOutput {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                focused: true,
                events,
                ..Default::default()
            },
            add,
        );
        output.textures_delta.clear();
        output
    }

    fn key(key: Key) -> Vec<Event> {
        vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]
    }

    fn items() -> Vec<PaletteItem> {
        vec![
            PaletteItem::new("save", "Save note").subtitle("Apply the editor draft"),
            PaletteItem::new("new", "New note").keywords(["create", "add"]),
            PaletteItem::new("open", "Open note").subtitle("Jump to a note"),
            PaletteItem::new("delete", "Delete note").keywords(["remove"]),
        ]
    }

    #[test]
    fn fuzzy_score_matches_subsequences_case_insensitively() {
        assert!(fuzzy_score("sav", "Save note").is_some());
        assert!(fuzzy_score("SAV", "Save note").is_some());
        assert!(fuzzy_score("sn", "Save note").is_some());
        assert!(fuzzy_score("xyz", "Save note").is_none());
        assert!(fuzzy_score("save note extra", "Save note").is_none());
        assert_eq!(fuzzy_score("", "Save note"), Some(1_000));
    }

    #[test]
    fn fuzzy_score_prefers_earlier_and_tighter_matches() {
        let title = fuzzy_score("save", "Save note").unwrap();
        let keyword = fuzzy_score("save", "New note save").unwrap();
        assert!(title > keyword, "{title} should beat {keyword}");
        let tight = fuzzy_score("sane", "Save note").unwrap();
        let gappy = fuzzy_score("sne", "Save note").unwrap();
        assert!(tight > gappy, "{tight} should beat {gappy}");
    }

    #[test]
    fn palette_filters_and_orders_matches() {
        let mut palette = CommandPalette::new(items());
        palette.set_query("note");
        assert_eq!(palette.matches().len(), 4);
        // "New note" matches in the title at index 4; "Save note" also at
        // index 5 — order is by score, then item order.
        palette.set_query("ne");
        let titles: Vec<&str> = palette
            .matches()
            .iter()
            .map(|item| item.title.as_str())
            .collect();
        // "New note" matches at index 0; "Open note" matches its 'n' in
        // "Open" (index 3), ahead of "Save note"'s 'n' (index 5).
        assert_eq!(
            titles,
            vec!["New note", "Open note", "Save note", "Delete note"]
        );
        palette.set_query("create");
        assert_eq!(palette.matches().len(), 1);
        assert_eq!(palette.matches()[0].id, "new");
        palette.set_query("zzz");
        assert!(palette.matches().is_empty());
        assert!(palette.selected_item().is_none());
    }

    #[test]
    fn palette_selection_wraps_and_clamps() {
        let mut palette = CommandPalette::new(items());
        palette.set_query("note");
        // Matches are score-ordered: New, Save, Open, Delete.
        assert_eq!(palette.selected_item().unwrap().id, "new");
        palette.move_selection(1);
        assert_eq!(palette.selected_item().unwrap().id, "save");
        palette.move_selection(-1);
        assert_eq!(palette.selected_item().unwrap().id, "new");
        // Wrapping both ways.
        palette.move_selection(-1);
        assert_eq!(palette.selected_item().unwrap().id, "delete");
        palette.move_selection(1);
        assert_eq!(palette.selected_item().unwrap().id, "new");
        assert!(palette.select(2));
        assert_eq!(palette.selected_item().unwrap().id, "open");
        assert!(!palette.select(99));
        assert_eq!(palette.selected_item().unwrap().id, "open");
        // A new query resets the selection.
        palette.set_query("del");
        assert_eq!(palette.selected_item().unwrap().id, "delete");
    }

    #[test]
    fn palette_enter_runs_the_selected_item() {
        let ctx = Context::default();
        let mut palette = CommandPalette::new(items());
        palette.set_query("new");
        let mut selected = None;
        frame(&ctx, key(Key::Enter), |ui| {
            selected = palette.show(ui.ctx()).selected;
        });
        assert_eq!(selected.as_deref(), Some("new"));
    }

    #[test]
    fn palette_arrow_keys_move_the_selection() {
        let ctx = Context::default();
        let mut palette = CommandPalette::new(items());
        palette.set_query("note");
        assert_eq!(palette.selected_item().unwrap().id, "new");
        frame(&ctx, key(Key::ArrowDown), |ui| {
            let _ = palette.show(ui.ctx());
        });
        assert_eq!(palette.selected_item().unwrap().id, "save");
        frame(&ctx, key(Key::ArrowUp), |ui| {
            let _ = palette.show(ui.ctx());
        });
        assert_eq!(palette.selected_item().unwrap().id, "new");
    }

    #[test]
    fn palette_escape_dismisses() {
        let ctx = Context::default();
        let mut palette = CommandPalette::new(items());
        let mut dismissed = false;
        frame(&ctx, key(Key::Escape), |ui| {
            dismissed = palette.show(ui.ctx()).dismissed;
        });
        assert!(dismissed);
    }

    #[test]
    fn palette_click_runs_a_row() {
        let ctx = Context::default();
        let mut palette = CommandPalette::new(items());
        palette.set_query("note");
        // Find the second row's rect, then click its center.
        frame(&ctx, vec![], |ui| {
            let _ = palette.show(ui.ctx());
        });
        let rect = ctx
            .read_response(Id::unique("faseela-palette-row").with("new"))
            .expect("row response")
            .rect;
        let mut selected = None;
        // The pointer must rest on the row for a frame before the press:
        // the window's hit test is computed from the previous pass.
        frame(&ctx, vec![Event::PointerMoved(rect.center())], |ui| {
            let _ = palette.show(ui.ctx());
        });
        let events = vec![
            Event::PointerMoved(rect.center()),
            Event::PointerButton {
                pos: rect.center(),
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            Event::PointerButton {
                pos: rect.center(),
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ];
        frame(&ctx, events, |ui| {
            selected = palette.show(ui.ctx()).selected;
        });
        assert_eq!(selected.as_deref(), Some("new"));
    }
}
