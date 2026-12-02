//! Faseela Notes: a small real application built only from faseela-ui's
//! public APIs.
//!
//! It exercises the pieces an application needs beyond single widgets: the
//! [`Shell`] frame with theme/direction settings, [`Dialog`] confirmation,
//! [`Toasts`] feedback, and persistence through `eframe` storage. Notes are
//! stored with a hand-rolled tab-separated encoding (see
//! [`encode_notes`]/[`decode_notes`]); there is no database and no new
//! dependency.
use eframe::egui::{self, Id, RichText, Ui};
use faseela_ui::{
    app::{Shell, ShellSection, ShellState},
    buttons::{Button, ButtonVariant, ControlSize},
    dialogs::Dialog,
    direction,
    forms::{SearchField, TextField},
    theme,
    toasts::{Toast, ToastTone, Toasts},
    widgets::{Card, EmptyState, SectionHeader},
};

const STORAGE_KEY: &str = "faseela-notes-v1";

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

pub struct NotesApp {
    shell: ShellState,
    notes: Vec<Note>,
    editor: Editor,
    search: String,
    show_delete: bool,
    dirty: bool,
    toasts: Toasts,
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
        Self {
            shell: ShellState::default(),
            notes,
            editor,
            search: String::new(),
            show_delete: false,
            dirty: false,
            toasts: Toasts::new(),
        }
    }
}

impl NotesApp {
    /// Load saved notes from `eframe` storage, falling back to the starter
    /// notes when nothing was saved yet.
    pub fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        let Some(saved) = storage.and_then(|storage| storage.get_string(STORAGE_KEY)) else {
            return Self::default();
        };
        let notes = decode_notes(&saved);
        if notes.is_empty() {
            return Self::default();
        }
        let mut app = Self {
            shell: ShellState::default(),
            notes,
            editor: Editor::default(),
            search: String::new(),
            show_delete: false,
            dirty: false,
            toasts: Toasts::new(),
        };
        app.editor.select(0, &app.notes);
        app
    }

    fn sections() -> [ShellSection<'static>; 2] {
        [
            ShellSection::new("Notes").id("notes").icon("✎"),
            ShellSection::new("About").id("about").icon("ℹ"),
        ]
    }
}

impl eframe::App for NotesApp {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        if self.dirty
            && let Some(storage) = frame.storage_mut()
        {
            storage.set_string(STORAGE_KEY, encode_notes(&self.notes));
            self.dirty = false;
        }

        let Self {
            shell,
            notes,
            editor,
            search,
            show_delete,
            dirty,
            toasts,
        } = self;
        Shell::new("Faseela Notes", &NotesApp::sections())
            .subtitle("faseela-ui 0.2")
            .show(ui, shell, |ui, selected| {
                if selected == 0 {
                    notes_section(
                        ui,
                        &mut *notes,
                        &mut *editor,
                        &mut *search,
                        &mut *show_delete,
                        &mut *dirty,
                        &mut *toasts,
                    );
                } else {
                    about_section(ui, notes.len());
                }
            });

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
                *dirty = true;
                *show_delete = false;
                toasts.push(Toast::new(ToastTone::Warning, "Note deleted"));
            } else if response.dismissed {
                *show_delete = false;
            }
        }

        toasts.show(ui.ctx());
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(STORAGE_KEY, encode_notes(&self.notes));
    }
}

fn notes_section(
    ui: &mut Ui,
    notes: &mut Vec<Note>,
    editor: &mut Editor,
    search: &mut String,
    show_delete: &mut bool,
    dirty: &mut bool,
    toasts: &mut Toasts,
) {
    ui.horizontal(|ui| {
        SearchField::new(search)
            .label("Filter notes")
            .hint("Try “faseela”")
            .id(Id::unique("notes-search"))
            .show(ui);
        if Button::new("New note")
            .variant(ButtonVariant::Primary)
            .size(ControlSize::Small)
            .id(Id::unique("notes-new"))
            .show(ui)
            .clicked()
        {
            notes.push(Note {
                title: "Untitled note".to_owned(),
                body: String::new(),
            });
            let index = notes.len() - 1;
            editor.select(index, notes);
            *dirty = true;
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

    ui.columns(2, |columns| {
        let [list, editor_ui] = columns else { return };
        egui::ScrollArea::vertical()
            .id_salt("notes-list")
            .auto_shrink([false, false])
            .show(list, |ui| {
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
                        editor.select(index, notes);
                    }
                    ui.add_space(2.0);
                }
            });

        if editor.selected.is_none() {
            EmptyState::new("Select a note")
                .description("Pick a note from the list to read or edit it.")
                .show(editor_ui);
            return;
        }
        Card::new().show(editor_ui, |ui| {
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
                    .id(Id::unique("notes-save"))
                    .show(ui)
                    .clicked()
                    && let Some(index) = editor.selected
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
                if Button::new("Delete")
                    .variant(ButtonVariant::Destructive)
                    .size(ControlSize::Small)
                    .id(Id::unique("notes-delete"))
                    .show(ui)
                    .clicked()
                {
                    *show_delete = true;
                }
            });
        });
    });
}

fn about_section(ui: &mut Ui, note_count: usize) {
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
        ui.label(
            RichText::new(format!(
                "Built with faseela-ui 0.2 — Shell, Dialog, Toasts, forms, and theme. \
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
