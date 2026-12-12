//! Embedded bilingual typography, independent of color theme.
//!
//! The library default is one family designed for both scripts: IBM Plex Sans for Latin and
//! IBM Plex Sans Arabic for Arabic (both SIL Open Font License 1.1; see `LICENSE-IBMPlex.txt`),
//! each in Regular and SemiBold. Noto Sans Arabic and DejaVu Sans stay behind them as broad
//! Unicode fallbacks.

use egui::{Context, FontData, FontFamily, FontInsert, FontPriority, Id, InsertFontFamily};

/// The SemiBold companion of the default proportional stack.
///
/// egui has no font weights: `RichText::strong()` only changes color. Headings and titles that
/// should actually be heavier use this family, whose fallback chain mirrors
/// [`FontFamily::Proportional`] at SemiBold weight (IBM Plex Sans SemiBold, then IBM Plex Sans
/// Arabic SemiBold, then the broad fallbacks). Installed by [`install_fonts`], which
/// [`super::apply_preset`] calls, so the family exists whenever a preset is applied.
pub fn semibold_family() -> FontFamily {
    FontFamily::Name("faseela-semibold".into())
}

/// Install the Faseela bilingual font stack as the default UI typography.
///
/// Proportional text resolves in this order: IBM Plex Sans (Latin), IBM Plex Sans Arabic
/// (Arabic), whatever fonts the application already installed, then Noto Sans Arabic and
/// DejaVu Sans as broad Unicode fallbacks. Latin therefore comes from Plex Sans and Arabic
/// from its Arabic companion, so the two scripts share one design, weight, and rhythm.
/// Monospace keeps the application's monospace font first and gains the Arabic faces as
/// fallbacks. [`semibold_family`] gets the SemiBold pair.
///
/// Safe to call repeatedly; existing application fonts are preserved as fallbacks. If an
/// application later replaces all fonts with `set_fonts`, call this again afterward.
pub fn install_fonts(ctx: &Context) {
    // egui deduplicates installed fonts by name, but not insertions queued before the next pass.
    let pass = ctx.cumulative_pass_nr();
    let already_queued = ctx.data_mut(|data| {
        let id = Id::unique("faseela_ui::theme::font-install-pass");
        let previous = data.get_temp::<u64>(id);
        data.insert_temp(id, pass);
        previous == Some(pass)
    });
    if already_queued {
        return;
    }
    // `FontPriority::Highest` inserts at the front of a family, so within each pair the Arabic
    // face is queued first and the Latin face second, leaving Latin first in the final chain.
    // `FontPriority::Lowest` appends, so broad fallbacks are queued in chain order.
    let proportional = FontFamily::Proportional;
    let monospace = FontFamily::Monospace;
    let semibold = semibold_family();
    let highest = FontPriority::Highest;
    let lowest = FontPriority::Lowest;
    for (name, bytes, families) in [
        (
            "faseela-plex-sans-arabic",
            include_bytes!("../../assets/fonts/IBMPlexSansArabic-Regular.ttf").as_slice(),
            vec![(proportional.clone(), highest), (monospace.clone(), lowest)],
        ),
        (
            "faseela-plex-sans",
            include_bytes!("../../assets/fonts/IBMPlexSans-Regular.ttf").as_slice(),
            vec![(proportional.clone(), highest)],
        ),
        (
            "faseela-plex-sans-arabic-semibold",
            include_bytes!("../../assets/fonts/IBMPlexSansArabic-SemiBold.ttf").as_slice(),
            vec![(semibold.clone(), highest)],
        ),
        (
            "faseela-plex-sans-semibold",
            include_bytes!("../../assets/fonts/IBMPlexSans-SemiBold.ttf").as_slice(),
            vec![(semibold.clone(), highest)],
        ),
        (
            "faseela-noto-sans-arabic",
            uzor_fonts::NOTO_SANS_ARABIC,
            vec![
                (proportional.clone(), lowest),
                (monospace.clone(), lowest),
                (semibold.clone(), lowest),
            ],
        ),
        (
            "faseela-arabic-fallback",
            dejavu::sans::regular(),
            vec![
                (proportional, lowest),
                (monospace, lowest),
                (semibold, lowest),
            ],
        ),
    ] {
        ctx.add_font(FontInsert::new(
            name,
            FontData::from_static(bytes),
            families
                .into_iter()
                .map(|(family, priority)| InsertFontFamily { family, priority })
                .collect(),
        ));
    }
}

/// Backwards-compatible name for [`install_fonts`].
///
/// Earlier versions only added Arabic fallbacks behind the application's fonts; the stack is
/// now the library default typography, but existing call sites keep working unchanged.
pub fn install_arabic_font(ctx: &Context) {
    install_fonts(ctx);
}
