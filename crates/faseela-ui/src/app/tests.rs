use super::*;
use crate::theme::{self, ThemePreset};
use egui::{Context, Event, Pos2, RawInput, Rect, Ui, vec2};

fn frame(ctx: &Context, size: egui::Vec2, add: impl FnMut(&mut Ui)) -> egui::FullOutput {
    let mut output = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            focused: true,
            events: Vec::<Event>::new(),
            ..Default::default()
        },
        add,
    );
    output.textures_delta.clear();
    output
}

fn sections() -> [ShellSection<'static>; 2] {
    [ShellSection::new("Notes"), ShellSection::new("About")]
}

#[test]
fn settings_encode_decode_round_trips() {
    let mut settings = AppSettings {
        theme: ThemePreset::Light,
        rtl: true,
    };
    assert_eq!(settings.encode(), "theme=3;direction=rtl");
    assert_eq!(AppSettings::decode(&settings.encode()), settings);
    settings.cycle_theme();
    assert_eq!(settings.theme, ThemePreset::FaseelaDark);
    settings.toggle_direction();
    assert!(!settings.rtl);
}

#[test]
fn settings_decode_ignores_unknown_fields_and_values() {
    assert_eq!(
        AppSettings::decode("theme=banana;direction=rtl;future=1"),
        AppSettings {
            theme: ThemePreset::FaseelaDark,
            rtl: true,
        }
    );
    assert_eq!(
        AppSettings::decode("theme=99;direction=ltr"),
        AppSettings::default()
    );
    assert_eq!(AppSettings::decode(""), AppSettings::default());
}

#[test]
fn preset_next_cycles_and_wraps() {
    let mut preset = ThemePreset::FaseelaDark;
    for expected in [
        ThemePreset::Midnight,
        ThemePreset::Forest,
        ThemePreset::Light,
        ThemePreset::FaseelaDark,
    ] {
        preset = preset.next();
        assert_eq!(preset, expected);
    }
    assert_eq!(ThemePreset::Light.index(), 3);
    assert_eq!(ThemePreset::from_index(3), ThemePreset::Light);
}

#[test]
fn shell_renders_desktop_and_mobile_and_reports_the_selected_section() {
    for size in [vec2(1280.0, 800.0), vec2(390.0, 844.0)] {
        let ctx = Context::default();
        let mut seen = usize::MAX;
        let mut state = ShellState::default();
        frame(&ctx, size, |ui| {
            Shell::new("Notes app", &sections()).show(ui, &mut state, |_, selected| {
                seen = selected;
            });
        });
        assert_eq!(seen, 0);
    }
}

#[test]
fn shell_clamps_an_out_of_range_selection() {
    let ctx = Context::default();
    let mut state = ShellState::with_selected(99);
    let mut seen = usize::MAX;
    frame(&ctx, vec2(1280.0, 800.0), |ui| {
        Shell::new("Notes app", &sections()).show(ui, &mut state, |_, selected| {
            seen = selected;
        });
    });
    assert_eq!(state.selected, 1);
    assert_eq!(seen, 1);
}

#[test]
fn shell_applies_the_settings_theme() {
    let ctx = Context::default();
    let mut state = ShellState::default();
    state.settings.theme = ThemePreset::Light;
    frame(&ctx, vec2(1280.0, 800.0), |ui| {
        Shell::new("Notes app", &sections()).show(ui, &mut state, |_, _| {});
    });
    assert_eq!(theme::active_preset(&ctx), ThemePreset::Light);
}

#[test]
fn shell_footer_controls_do_not_overlap() {
    // Regression test: the sidebar footer used to render the theme
    // Select and the direction Switch in a bottom-up layout, but both
    // widgets render in a vertical child Ui, and a vertical child
    // inside a bottom-up parent is placed at the top instead of
    // stacking from the bottom (egui 0.37) — so "Theme", the theme
    // dropdown, and "Right to left" overlapped.
    let ctx = Context::default();
    let mut state = ShellState::default();
    let output = frame(&ctx, vec2(1280.0, 800.0), |ui| {
        Shell::new("Notes app", &sections()).show(ui, &mut state, |_, _| {});
    });
    let mut texts = Vec::new();
    for painted in &output.shapes {
        if let egui::Shape::Text(text) = &painted.shape {
            texts.push((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
            ));
        }
    }
    let find = |needle: &str| {
        texts
            .iter()
            .find(|(text, _)| text == needle)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("no painted text {needle:?}; found: {texts:?}"))
    };
    let theme = find("Theme");
    let light = find("Faseela Dark");
    let rtl = find("Right to left");
    assert!(
        theme.bottom() <= light.top(),
        "Theme label overlaps the theme dropdown: {theme:?} vs {light:?}"
    );
    assert!(
        light.bottom() <= rtl.top(),
        "theme dropdown overlaps the direction switch: {light:?} vs {rtl:?}"
    );
}
