use super::*;
use eframe::egui::{Align2, CornerRadius, FontId, Id, Rect, RichText, Sense, Ui, pos2, vec2};
use faseela_ui::{
    buttons::{Button, ButtonVariant, ControlSize},
    lifecycle::{Lifecycle, LifecyclePhase},
    navigation::{Breadcrumb, ButtonGroup, SegmentedControl},
    tabs::Tab,
    theme,
    widgets::SectionHeader,
};

impl Showcase {
    pub(super) fn navigation(&mut self, ui: &mut Ui) {
        let tokens = theme::active_tokens(ui.ctx());
        card(ui, |ui| {
            SectionHeader::new("Breadcrumb")
                .caption("Earlier path entries stay interactive; the current page does not.")
                .show(ui);
            ui.add_space(8.0);
            let crumbs = ["Workspace", "Projects", "Faseela UI", "Navigation"];
            let result = Breadcrumb::new(&crumbs)
                .id(Id::unique("showcase-breadcrumb"))
                .show(ui);
            if let Some(index) = result.activated {
                self.breadcrumb_last = Some(index);
                self.last_action = format!("Breadcrumb opened “{}”.", crumbs[index]);
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new(match self.breadcrumb_last {
                    Some(index) => format!("Last opened crumb: {}", crumbs[index]),
                    None => "No breadcrumb has been activated.".to_owned(),
                })
                .size(10.5)
                .color(tokens.muted_text),
            );
        });

        ui.add_space(12.0);
        card(ui, |ui| {
            SectionHeader::new("Modes & views")
                .caption(
                    "Exclusive controls update application-owned indices and report activation.",
                )
                .show(ui);
            ui.add_space(8.0);
            let segmented =
                SegmentedControl::new(&["Design", "Develop", "Ship"], &mut self.nav_segment)
                    .label("Workspace view")
                    .full_width()
                    .id(Id::unique("showcase-segmented"))
                    .show(ui);
            if let Some(index) = segmented.activated {
                self.last_action = format!(
                    "Workspace view set to {}.",
                    ["Design", "Develop", "Ship"][index]
                );
            }
            ui.add_space(10.0);
            let group = ButtonGroup::new(&["Day", "Week", "Month"], &mut self.nav_group)
                .accessible_label("Reporting period")
                .id(Id::unique("showcase-period"))
                .show(ui);
            if let Some(index) = group.activated {
                self.last_action = format!(
                    "Reporting period set to {}.",
                    ["Day", "Week", "Month"][index]
                );
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "View {} · period {}",
                    ["Design", "Develop", "Ship"][self.nav_segment.min(2)],
                    ["Day", "Week", "Month"][self.nav_group.min(2)]
                ))
                .size(10.5)
                .color(tokens.muted_text),
            );
        });

        ui.add_space(12.0);
        card(ui, |ui| {
            SectionHeader::new("Tabs")
                .caption("The Tab primitive paints with caller-owned selection and focus.")
                .show(ui);
            ui.add_space(8.0);
            self.tab_strip(ui);
            ui.add_space(8.0);
            ui.label(
                RichText::new(match self.nav_tab {
                    0 => "Preview: responsive content area.",
                    _ => "Details: keyboard focus and selected state are managed by the caller.",
                })
                .size(11.0)
                .color(tokens.muted_text),
            );
        });

        ui.add_space(12.0);
        card(ui, |ui| {
            SectionHeader::new("Router")
                .caption("Push routes, go back and forward — the current route is real state.")
                .show(ui);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for (label, path) in [
                    ("Home", "/"),
                    ("Notes", "/notes"),
                    ("Note 3", "/notes/3"),
                    ("About", "/about"),
                ] {
                    if Button::new(label)
                        .variant(ButtonVariant::Outline)
                        .size(ControlSize::Small)
                        .id(Id::unique("showcase-route").with(path))
                        .show(ui)
                        .clicked()
                    {
                        self.router.push(path);
                        self.last_action = format!("Route pushed: {path}.");
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let can_back = self.router.can_go_back();
                let can_forward = self.router.can_go_forward();
                if Button::new("← Back")
                    .variant(ButtonVariant::Secondary)
                    .size(ControlSize::Small)
                    .enabled(can_back)
                    .id(Id::unique("showcase-route-back"))
                    .show(ui)
                    .clicked()
                {
                    self.router.back();
                    self.last_action = format!("Went back to {}.", self.router.current().path());
                }
                if Button::new("Forward →")
                    .variant(ButtonVariant::Secondary)
                    .size(ControlSize::Small)
                    .enabled(can_forward)
                    .id(Id::unique("showcase-route-forward"))
                    .show(ui)
                    .clicked()
                {
                    self.router.forward();
                    self.last_action = format!("Went forward to {}.", self.router.current().path());
                }
            });
            ui.add_space(6.0);
            let detail = match self.router.current().matches("/notes/:id") {
                Some(captures) => format!("Open note: {}", captures["id"]),
                None => match self.router.current().first_segment() {
                    Some(section) => format!("Section: {section}"),
                    None => "Section: home".to_owned(),
                },
            };
            ui.label(
                RichText::new(format!(
                    "Current route: {} (depth {}) · {detail}",
                    self.router.current().path(),
                    self.router.depth()
                ))
                .size(10.5)
                .color(tokens.muted_text),
            );
        });

        ui.add_space(12.0);
        card(ui, |ui| {
            SectionHeader::new("App state")
                .caption(
                    "One typed value per type, shared across the app — with a version counter.",
                )
                .show(ui);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if Button::new("Increment counter")
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Small)
                    .id(Id::unique("showcase-state-increment"))
                    .show(ui)
                    .clicked()
                {
                    let next = self.state.get::<DemoCounter>().unwrap_or_default().0 + 1;
                    self.state.set(DemoCounter(next));
                }
                if Button::new("Reset counter")
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .id(Id::unique("showcase-state-reset"))
                    .show(ui)
                    .clicked()
                {
                    self.state.remove::<DemoCounter>();
                }
            });
            ui.add_space(8.0);
            let counter = self.state.get::<DemoCounter>().unwrap_or_default().0;
            ui.label(
                RichText::new(format!(
                    "Shared counter: {counter} · state version: {}",
                    self.state.version()
                ))
                .size(10.5)
                .color(tokens.muted_text),
            );
        });

        ui.add_space(12.0);
        card(ui, |ui| {
            SectionHeader::new("Lifecycle")
                .caption(
                    "Startup, running, and shutdown — with an unsaved-changes gate on close. \
                    This demos the state machine only; it never closes this window.",
                )
                .show(ui);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if Button::new("Start")
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Small)
                    .enabled(self.lifecycle.phase() == LifecyclePhase::Starting)
                    .id(Id::unique("showcase-lifecycle-start"))
                    .show(ui)
                    .clicked()
                {
                    self.lifecycle.start();
                    self.lifecycle_note = "Started.".to_owned();
                }
                if Button::new("Mark dirty")
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Small)
                    .enabled(self.lifecycle.is_running())
                    .id(Id::unique("showcase-lifecycle-dirty"))
                    .show(ui)
                    .clicked()
                {
                    self.lifecycle.mark_dirty();
                    self.lifecycle_note = "Marked dirty.".to_owned();
                }
                if Button::new("Save")
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Small)
                    .enabled(self.lifecycle.is_running() && self.lifecycle.is_dirty())
                    .id(Id::unique("showcase-lifecycle-save"))
                    .show(ui)
                    .clicked()
                {
                    self.lifecycle.mark_clean();
                    self.lifecycle_note = "Saved.".to_owned();
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if Button::new("Request close")
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Small)
                    .enabled(
                        self.lifecycle.is_running()
                            || self.lifecycle.phase() == LifecyclePhase::Closing,
                    )
                    .id(Id::unique("showcase-lifecycle-request"))
                    .show(ui)
                    .clicked()
                {
                    let decision = self.lifecycle.request_close();
                    self.lifecycle_note = format!("Close requested → {decision:?}.");
                }
                if Button::new("Confirm")
                    .variant(ButtonVariant::Outline)
                    .size(ControlSize::Small)
                    .enabled(self.lifecycle.phase() == LifecyclePhase::Closing)
                    .id(Id::unique("showcase-lifecycle-confirm"))
                    .show(ui)
                    .clicked()
                {
                    self.lifecycle.confirm_close();
                    self.lifecycle_note = "Close confirmed.".to_owned();
                }
                if Button::new("Cancel")
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .enabled(self.lifecycle.phase() == LifecyclePhase::Closing)
                    .id(Id::unique("showcase-lifecycle-cancel"))
                    .show(ui)
                    .clicked()
                {
                    self.lifecycle.cancel_close();
                    self.lifecycle_note = "Close cancelled.".to_owned();
                }
                if Button::new("Reset")
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .id(Id::unique("showcase-lifecycle-reset"))
                    .show(ui)
                    .clicked()
                {
                    self.lifecycle = Lifecycle::new();
                    self.lifecycle_note = "Reset.".to_owned();
                }
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "Phase: {:?} · {} · {}",
                    self.lifecycle.phase(),
                    if self.lifecycle.is_dirty() {
                        "unsaved changes"
                    } else {
                        "no unsaved changes"
                    },
                    self.lifecycle_note
                ))
                .size(10.5)
                .color(tokens.muted_text),
            );
        });
    }

    pub(super) fn tab_strip(&mut self, ui: &mut Ui) {
        let tokens = theme::active_tokens(ui.ctx());
        let labels = ["Preview", "Details"];
        let width = ui.available_width().max(1.0);
        let gap = 4.0;
        let tab_width = ((width - gap) * 0.5).max(1.0);
        let (outer, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
        let rtl = faseela_ui::direction::is_rtl(ui);
        for (index, label) in labels.iter().enumerate() {
            let physical_index = if rtl { labels.len() - 1 - index } else { index };
            let rect = Rect::from_min_size(
                pos2(
                    outer.left() + physical_index as f32 * (tab_width + gap),
                    outer.top(),
                ),
                vec2(tab_width, 34.0),
            );
            let selected = self.nav_tab == index;
            let response = Tab::new(Id::unique("showcase-tabs").with(index), label, selected)
                .show_at(ui, rect, |ui, response| {
                    let fill = if selected {
                        tokens.selection
                    } else if response.hovered() {
                        tokens.hover
                    } else {
                        tokens.elevated_surface
                    };
                    let fore = if selected {
                        tokens.on_primary
                    } else {
                        tokens.text
                    };
                    ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        *label,
                        FontId::proportional(12.5),
                        fore,
                    );
                });
            if response.clicked() {
                self.nav_tab = index;
            }
        }
    }
}
