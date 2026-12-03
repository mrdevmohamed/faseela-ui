use super::*;
use eframe::egui::{Id, RichText, Ui};
use faseela_ui::{
    buttons::{Button, ButtonVariant, ControlSize},
    icons::Icon,
    menus::MenuEntry,
    shortcuts::format_shortcut,
    theme,
    toasts::{Toast, ToastTone},
    widgets::{
        Badge, BadgeTone, EmptyState, LoadingIndicator, ProgressBar, SectionHeader,
        StatusIndicator, Tooltip,
    },
};

impl Showcase {
    pub(super) fn feedback(&mut self, ui: &mut Ui) {
        let tokens = theme::active_tokens(ui.ctx());
        card(ui, |ui| {
            SectionHeader::new("Progress")
                .caption("A determinate bar with visible and accessible percent value.")
                .show(ui);
            ui.add_space(8.0);
            ProgressBar::new(self.progress)
                .label("Release upload")
                .show_value(true)
                .show(ui);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if Button::new("Advance 10%")
                    .variant(ButtonVariant::Secondary)
                    .size(ControlSize::Small)
                    .id(Id::unique("showcase-progress-advance"))
                    .show(ui)
                    .clicked()
                {
                    self.progress = (self.progress + 0.1).min(1.0);
                }
                if Button::new("Reset")
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .id(Id::unique("showcase-progress-reset"))
                    .show(ui)
                    .clicked()
                {
                    self.progress = 0.0;
                }
                ui.label(
                    RichText::new(format!("{:.0}% complete", self.progress * 100.0))
                        .size(10.5)
                        .color(tokens.muted_text),
                );
            });
        });

        ui.add_space(12.0);
        card(ui, |ui| {
            SectionHeader::new("Loading & status")
                .caption("Spinners and status rows use semantic tones from the active theme.")
                .show(ui);
            ui.add_space(8.0);
            if Button::new(if self.show_loading {
                "Stop loading"
            } else {
                "Start loading"
            })
            .variant(ButtonVariant::Outline)
            .size(ControlSize::Small)
            .id(Id::unique("showcase-loading-toggle"))
            .show(ui)
            .clicked()
            {
                self.show_loading = !self.show_loading;
            }
            ui.add_space(8.0);
            if self.show_loading {
                LoadingIndicator::new().label("Syncing workspace…").show(ui);
            } else {
                StatusIndicator::new("Idle", BadgeTone::Neutral)
                    .detail("No background work")
                    .show(ui);
            }
            ui.add_space(8.0);
            StatusIndicator::new("API connected", BadgeTone::Success)
                .detail("42 ms")
                .show(ui);
            StatusIndicator::new("Token expires soon", BadgeTone::Warning)
                .detail("in 2 days")
                .show(ui);
            StatusIndicator::new("Sync failed", BadgeTone::Error)
                .detail("retry queued")
                .show(ui);
        });

        ui.add_space(12.0);
        card(ui, |ui| {
            SectionHeader::new("Badges, empty state & tooltip")
                .caption("Tone foregrounds and measurements come from the same tokens.")
                .show(ui);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.add(Badge::new("Neutral", BadgeTone::Neutral));
                ui.add(Badge::new("Primary", BadgeTone::Primary));
                ui.add(Badge::new("Success", BadgeTone::Success));
                ui.add(Badge::new("Warning", BadgeTone::Warning));
                ui.add(Badge::new("Error", BadgeTone::Error));
            });
            ui.add_space(10.0);
            if self.notifications {
                for (title, tone, detail) in [
                    ("Build finished", BadgeTone::Success, "2 minutes ago"),
                    ("Update available", BadgeTone::Warning, "version 0.2"),
                    ("Sync failed", BadgeTone::Error, "retry scheduled"),
                ] {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(title).size(11.5).color(tokens.text));
                        ui.add(Badge::new(detail, tone));
                    });
                }
                if Button::new("Clear notifications")
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .id(Id::unique("showcase-clear-notifications"))
                    .show(ui)
                    .clicked()
                {
                    self.notifications = false;
                }
            } else {
                let empty = EmptyState::new("Inbox is clear")
                    .description("Turn on notifications to see the populated state.")
                    .action("Show sample notifications")
                    .show(ui);
                if empty.inner.action_clicked {
                    self.notifications = true;
                }
            }
            ui.add_space(8.0);
            let tooltip_response = Button::new("Hover for tooltip")
                .variant(ButtonVariant::Outline)
                .size(ControlSize::Small)
                .id(Id::unique("showcase-tooltip"))
                .show(ui);
            if tooltip_response.clicked() {
                self.last_action =
                    "Tooltip action activated; supporting text is available below.".to_owned();
            }
            let _ = Tooltip::new(
                "Tooltips provide pointer-hover details. Essential information stays visible below.",
            )
            .show(tooltip_response);
            ui.label(
                RichText::new(&self.last_action)
                    .small()
                    .color(tokens.muted_text),
            );
        });

        ui.add_space(12.0);
        card(ui, |ui| {
            SectionHeader::new("Dialogs & toasts")
                .caption("The shared Dialog and Toasts APIs from the app modules.")
                .show(ui);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if Button::new("Open dialog")
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Small)
                    .id(Id::unique("showcase-open-dialog"))
                    .show(ui)
                    .clicked()
                {
                    self.show_demo_dialog = true;
                }
                if Button::new("Show toast")
                    .variant(ButtonVariant::Secondary)
                    .size(ControlSize::Small)
                    .id(Id::unique("showcase-show-toast"))
                    .show(ui)
                    .clicked()
                {
                    self.toasts.push(
                        Toast::new(ToastTone::Success, "Toast shown")
                            .message("It dismisses itself after a few seconds."),
                    );
                    self.last_action = "Demo toast shown.".to_owned();
                }
            });
        });

        ui.add_space(12.0);
        card(ui, |ui| {
            SectionHeader::new("Command bus")
                .caption("Buttons dispatch commands; the app drains them once per frame, in order.")
                .show(ui);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if Button::new("Dispatch Ping")
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Small)
                    .id(Id::unique("showcase-command-ping"))
                    .show(ui)
                    .clicked()
                {
                    self.commands.dispatch(DemoCommand::Ping);
                }
                if Button::new("Dispatch Save")
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Small)
                    .id(Id::unique("showcase-command-save"))
                    .show(ui)
                    .clicked()
                {
                    self.commands.dispatch(DemoCommand::Save);
                }
                if Button::new("Dispatch Delete")
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Small)
                    .id(Id::unique("showcase-command-delete"))
                    .show(ui)
                    .clicked()
                {
                    self.commands.dispatch(DemoCommand::Delete);
                }
            });
            ui.add_space(8.0);
            if self.command_log.is_empty() {
                ui.label(
                    RichText::new("No commands handled yet — dispatch one above.")
                        .size(11.0)
                        .color(tokens.muted_text),
                );
            } else {
                ui.label(
                    RichText::new(format!("Handled: {}", self.command_log.join(" → ")))
                        .size(11.0)
                        .color(tokens.text),
                );
            }
        });

        ui.add_space(12.0);
        card(ui, |ui| {
            SectionHeader::new("Command palette")
                .caption(
                    "Fuzzy-search the application's commands and run one — with the \
                    keyboard or the mouse. Press Ctrl+K anywhere to open it.",
                )
                .show(ui);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if Button::new("Open palette")
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Small)
                    .id(Id::unique("showcase-palette-open"))
                    .show(ui)
                    .clicked()
                {
                    self.palette.clear_query();
                    self.show_palette = true;
                }
                if Button::new("Toggle theme")
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .id(Id::unique("showcase-palette-theme"))
                    .show(ui)
                    .clicked()
                {
                    self.run_palette_command("theme");
                }
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("Last action: {}", self.last_action))
                    .size(10.5)
                    .color(tokens.muted_text),
            );
        });

        ui.add_space(12.0);
        card(ui, |ui| {
            SectionHeader::new("Keyboard shortcuts")
                .caption(
                    "The application's shortcuts, bound in a ShortcutRegistry and \
                    polled once per frame. Press one to see it land in the command \
                    log above.",
                )
                .show(ui);
            ui.add_space(8.0);
            for (shortcut, command) in self.shortcuts.bindings() {
                ui.label(
                    RichText::new(format!("{} — {:?}", format_shortcut(shortcut), command))
                        .size(11.0)
                        .color(tokens.text),
                );
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new(
                    "Bindings are checked most-specific first: Ctrl+Shift+S must come \
                    before Ctrl+S, because egui matches logically and ignores extra \
                    Shift and Alt.",
                )
                .size(10.5)
                .color(tokens.muted_text),
            );
        });

        ui.add_space(12.0);
        card(ui, |ui| {
            SectionHeader::new("Menus")
                .caption(
                    "The same menu bar that sits at the top of this window, \
                    described as data. Clicking an item dispatches its command \
                    on the bus, like every other action.",
                )
                .show(ui);
            ui.add_space(8.0);
            for menu in Self::demo_menus().menus() {
                let labels: Vec<&str> = menu
                    .items
                    .iter()
                    .filter_map(|entry| match entry {
                        MenuEntry::Item(item) => Some(item.label.as_str()),
                        MenuEntry::Submenu { label, .. } => Some(label.as_str()),
                        MenuEntry::Separator => None,
                    })
                    .collect();
                ui.label(
                    RichText::new(format!("{}: {}", menu.label, labels.join(" · ")))
                        .size(11.0)
                        .color(tokens.text),
                );
            }
        });
        card(ui, |ui| {
            SectionHeader::new("Icons")
                .caption(
                    "The library's built-in vector icons, painted with egui shapes — no assets, \
                    no new dependency. Buttons take one with `.icon_vector(...)`.",
                )
                .show(ui);
            ui.add_space(8.0);
            // A fixed 4-column grid, not a wrapped row: the grid's width
            // is bounded by its columns, so the card never overflows the
            // narrow 320pt viewport the showcase tests render at.
            eframe::egui::Grid::new("showcase-icons")
                .num_columns(4)
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    for (index, icon) in Icon::ALL.iter().enumerate() {
                        ui.vertical(|ui| {
                            icon.show(ui, 20.0, tokens.text);
                            ui.label(
                                RichText::new(icon.name())
                                    .size(10.0)
                                    .color(tokens.muted_text),
                            );
                        });
                        if (index + 1) % 4 == 0 {
                            ui.end_row();
                        }
                    }
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if Button::new("Download")
                    .variant(ButtonVariant::Primary)
                    .size(ControlSize::Small)
                    .icon_vector(Icon::Download)
                    .id(Id::unique("showcase-icons-download"))
                    .show(ui)
                    .clicked()
                {
                    self.toasts.push(Toast::new(
                        ToastTone::Info,
                        "Icon buttons carry the same variants as text buttons.",
                    ));
                }
                if Button::new("Delete")
                    .variant(ButtonVariant::Destructive)
                    .size(ControlSize::Small)
                    .icon_vector(Icon::Trash)
                    .id(Id::unique("showcase-icons-delete"))
                    .show(ui)
                    .clicked()
                {
                    self.toasts.push(Toast::new(
                        ToastTone::Warning,
                        "The icon is painted, not a font glyph, so it renders the same at every size.",
                    ));
                }
            });
        });
    }
}
