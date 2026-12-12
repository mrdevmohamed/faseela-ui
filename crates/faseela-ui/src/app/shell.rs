//! Responsive application shell: sidebar navigation, themed chrome, and a
//! scrolling content area.
//!
//! [`Shell`] is the frame every Faseela application would otherwise rewrite:
//! a desktop sidebar above [`MOBILE_BREAKPOINT`] logical points wide, a mobile
//! header with a section disclosure below it, and the theme/direction controls
//! from [`AppSettings`] in the sidebar footer. Applications own their section
//! content and state; the shell only owns which section is selected.
use super::AppSettings;
use crate::{
    buttons::{Button, ButtonVariant, ControlSize},
    direction,
    forms::{Select, Switch},
    theme::{self, ThemePreset},
    widgets::Card,
};
use egui::{Id, Margin, RichText, Ui, Vec2, vec2};

/// Width below which the shell switches from the desktop sidebar to the
/// mobile header. Matches the showcase breakpoint.
pub const MOBILE_BREAKPOINT: f32 = 680.0;

const SIDEBAR_WIDTH: f32 = 214.0;
const WIDE_SIDEBAR_WIDTH: f32 = 232.0;
const CONTENT_MAX_WIDTH: f32 = 1120.0;

/// One entry in the shell sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellSection<'a> {
    /// Stable id, used for widget identity. Defaults to the label.
    pub id: &'a str,
    /// Visible label.
    pub label: &'a str,
    /// Optional leading icon, painted from the library's vector set.
    pub icon: Option<crate::icons::Icon>,
}

impl<'a> ShellSection<'a> {
    /// Create a section whose id is its label.
    pub fn new(label: &'a str) -> Self {
        Self {
            id: label,
            label,
            icon: None,
        }
    }

    /// Use a stable id independent of the (possibly translated) label.
    pub fn id(mut self, id: &'a str) -> Self {
        self.id = id;
        self
    }

    /// Show a leading vector icon, for example [`Icon::Pencil`](crate::icons::Icon::Pencil)
    /// or [`Icon::Settings`](crate::icons::Icon::Settings).
    pub fn icon(mut self, icon: crate::icons::Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// Caller-owned shell state: selection, mobile navigation, and settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellState {
    /// Index of the selected section.
    pub selected: usize,
    /// Whether the mobile section disclosure is open.
    pub mobile_nav_open: bool,
    /// Theme and direction settings, edited from the sidebar footer.
    pub settings: AppSettings,
    scroll_to_top: bool,
}

impl ShellState {
    /// Create state with the first section selected.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create state with `selected` as the selected section.
    pub fn with_selected(selected: usize) -> Self {
        Self {
            selected,
            ..Default::default()
        }
    }
    /// Select a section, clamping the index and scrolling content to the top.
    pub fn select(&mut self, index: usize, section_count: usize) {
        self.selected = index.min(section_count.saturating_sub(1));
        self.mobile_nav_open = false;
        self.scroll_to_top = true;
    }
}

/// The application frame: title, sections, and content.
///
/// ```rust
/// use faseela_ui::app::{Shell, ShellSection, ShellState};
///
/// egui::__run_test_ui(|ui| {
///     let sections = [ShellSection::new("Notes"), ShellSection::new("About")];
///     let mut state = ShellState::default();
///     Shell::new("My notes", &sections).show(ui, &mut state, |ui, selected| {
///         ui.label(format!("Section {selected}"));
///     });
/// });
/// ```
pub struct Shell<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
    sections: &'a [ShellSection<'a>],
}

impl<'a> Shell<'a> {
    /// Create a shell for `title` with the given sections.
    pub fn new(title: &'a str, sections: &'a [ShellSection<'a>]) -> Self {
        Self {
            title,
            subtitle: None,
            sections,
        }
    }

    /// Small caption under the title in the sidebar, for example the app
    /// version or a one-line description.
    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    /// Draw the shell and the selected section's content.
    ///
    /// Applies `state.settings` (theme and direction) every frame, so a
    /// change made in the sidebar footer takes effect immediately. `content`
    /// receives the selected section index.
    pub fn show(self, ui: &mut Ui, state: &mut ShellState, content: impl FnMut(&mut Ui, usize)) {
        state.settings.apply(ui.ctx());
        state.selected = state.selected.min(self.sections.len().saturating_sub(1));

        let available = ui.available_size();
        let tokens = theme::active_tokens(ui.ctx());
        // The WebAssembly canvas is transparent; always paint the themed background.
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, tokens.background);
        ui.set_min_size(available);
        ui.set_max_width(available.x);

        if available.x < MOBILE_BREAKPOINT {
            self.mobile_shell(ui, state, available, content);
        } else {
            self.desktop_shell(ui, state, available, content);
        }
    }

    fn mobile_shell(
        self,
        ui: &mut Ui,
        state: &mut ShellState,
        available: Vec2,
        content: impl FnMut(&mut Ui, usize),
    ) {
        ui.vertical(|ui| {
            ui.set_width(available.x);
            self.mobile_header(ui, state);
            if state.mobile_nav_open {
                self.mobile_navigation(ui, state);
            }
            let height = ui.available_height().max(0.0);
            ui.allocate_ui_with_layout(
                vec2(available.x, height),
                egui::Layout::top_down(direction::start_align(ui)),
                |ui| self.scroll_content(ui, state, content),
            );
        });
    }

    fn desktop_shell(
        self,
        ui: &mut Ui,
        state: &mut ShellState,
        available: Vec2,
        mut content: impl FnMut(&mut Ui, usize),
    ) {
        direction::horizontal(ui, |ui| {
            let sidebar_width = if available.x >= 1100.0 {
                WIDE_SIDEBAR_WIDTH
            } else {
                SIDEBAR_WIDTH
            };
            ui.allocate_ui_with_layout(
                vec2(sidebar_width, available.y),
                egui::Layout::top_down(direction::start_align(ui)),
                |ui| {
                    ui.add_space(8.0);
                    self.sidebar(ui, state, available.y - 16.0);
                },
            );
            ui.allocate_ui_with_layout(
                vec2(ui.available_width().max(0.0), available.y),
                egui::Layout::top_down(direction::start_align(ui)),
                |ui| self.desktop_content(ui, state, available.y, &mut content),
            );
        });
    }

    fn desktop_content(
        &self,
        ui: &mut Ui,
        state: &mut ShellState,
        height: f32,
        content: &mut impl FnMut(&mut Ui, usize),
    ) {
        let tokens = theme::active_tokens(ui.ctx());
        ui.add_space(14.0);
        let width = ui.available_width().min(CONTENT_MAX_WIDTH);
        let offset = ((ui.available_width() - width) * 0.5).max(0.0);
        ui.horizontal(|ui| {
            ui.add_space(offset);
            ui.allocate_ui_with_layout(
                vec2(width, height),
                egui::Layout::top_down(direction::start_align(ui)),
                |ui| {
                    if let Some(section) = self.sections.get(state.selected) {
                        ui.heading(RichText::new(section.label).size(24.0).color(tokens.text));
                        ui.add_space(6.0);
                        ui.separator();
                    }
                    let remaining = ui.available_height().max(0.0);
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), remaining),
                        egui::Layout::top_down(direction::start_align(ui)),
                        |ui| self.scroll_content(ui, state, content),
                    );
                },
            );
        });
    }

    fn scroll_content(
        &self,
        ui: &mut Ui,
        state: &mut ShellState,
        mut content: impl FnMut(&mut Ui, usize),
    ) {
        let mut area = egui::ScrollArea::vertical()
            .id_salt("faseela-shell-content")
            .auto_shrink([false, false]);
        if state.scroll_to_top {
            area = area.vertical_scroll_offset(0.0);
            state.scroll_to_top = false;
        }
        area.show(ui, |ui| {
            content(ui, state.selected);
        });
    }

    fn mobile_header(&self, ui: &mut Ui, state: &mut ShellState) {
        let tokens = theme::active_tokens(ui.ctx());
        direction::horizontal(ui, |ui| {
            ui.heading(RichText::new(self.title).size(24.0).color(tokens.text));
            ui.with_layout(direction::trailing(ui), |ui| {
                let label = if state.mobile_nav_open {
                    "Close"
                } else {
                    "Sections"
                };
                let response = Button::new(label)
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .id(Id::unique("faseela-shell-mobile-menu"))
                    .show(ui);
                if response.clicked() {
                    state.mobile_nav_open = !state.mobile_nav_open;
                }
            });
        });
        let selected = self
            .sections
            .get(state.selected)
            .map(|section| section.label)
            .unwrap_or("");
        ui.label(
            RichText::new(format!(
                "{} · {} · {}",
                selected,
                state.settings.theme.label(),
                if state.settings.rtl { "RTL" } else { "LTR" }
            ))
            .size(11.0)
            .color(tokens.muted_text),
        );
    }

    fn mobile_navigation(&self, ui: &mut Ui, state: &mut ShellState) {
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            state.mobile_nav_open = false;
            ui.memory_mut(|memory| memory.request_focus(Id::unique("faseela-shell-mobile-menu")));
            return;
        }
        Card::new().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("faseela-shell-mobile-nav")
                .max_height(238.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (index, section) in self.sections.iter().enumerate() {
                        if self.section_button(ui, state, index, section).clicked() {
                            state.select(index, self.sections.len());
                        }
                    }
                });
        });
    }

    fn sidebar(&self, ui: &mut Ui, state: &mut ShellState, height: f32) {
        let tokens = theme::active_tokens(ui.ctx());
        Card::new()
            .outer_margin(Margin {
                left: 8,
                right: 8,
                top: 8,
                bottom: 8,
            })
            .padding(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height((height - 44.0).max(0.0));
                ui.label(
                    RichText::new(self.title)
                        .size(24.0)
                        .strong()
                        .family(theme::semibold_family())
                        .color(tokens.text),
                );
                if let Some(subtitle) = self.subtitle {
                    ui.label(
                        RichText::new(subtitle)
                            .size(9.0)
                            .strong()
                            .family(theme::semibold_family())
                            .color(tokens.secondary),
                    );
                }
                ui.add_space(18.0);
                for (index, section) in self.sections.iter().enumerate() {
                    if self.section_button(ui, state, index, section).clicked() {
                        state.select(index, self.sections.len());
                    }
                    ui.add_space(2.0);
                }
                // Footer: theme select above the direction switch, directly
                // under the section buttons. This used to be a bottom-up
                // layout, but Switch and Select render their content in a
                // vertical child Ui, and a vertical child inside a
                // bottom-up parent is placed at the top of the parent
                // instead of stacking from the bottom (egui 0.37) — so
                // the two controls overlapped. A plain top-down footer
                // stacks correctly.
                ui.add_space(8.0);
                let mut theme_index = state.settings.theme.index();
                Select::new(
                    "Theme",
                    &[
                        ThemePreset::FaseelaDark.label(),
                        ThemePreset::Midnight.label(),
                        ThemePreset::Forest.label(),
                        ThemePreset::Light.label(),
                    ],
                    &mut theme_index,
                )
                .id(Id::unique("faseela-shell-theme"))
                .show(ui);
                state.settings.theme = ThemePreset::from_index(theme_index);
                ui.add_space(4.0);
                Switch::new("Right to left", &mut state.settings.rtl)
                    .id(Id::unique("faseela-shell-rtl"))
                    .show(ui);
            });
    }

    fn section_button(
        &self,
        ui: &mut Ui,
        state: &ShellState,
        index: usize,
        section: &ShellSection<'_>,
    ) -> egui::Response {
        let selected = state.selected == index;
        let mut button = Button::new(section.label)
            .variant(if selected {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Ghost
            })
            .selected(selected)
            .size(ControlSize::Small)
            .full_width()
            .id(Id::unique("faseela-shell-nav").with(section.id));
        if let Some(icon) = section.icon {
            button = button.icon_vector(icon);
        }
        button.show(ui)
    }
}
