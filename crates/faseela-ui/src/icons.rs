//! Prepare an application's embedded SVG icons once, then share their bytes with egui.
//!
//! The application owns its assets, tool-name mapping, theme, sizing and button behavior.
//! Install `egui_extras`' SVG image loader on the context before drawing an icon. This module
//! does not parse SVG files, read from disk, or install global UI state.
//!
//! Adapted from <https://github.com/storytold/craft-libs> (MIT OR Apache-2.0).

use std::collections::HashMap;
use std::sync::Arc;

use egui::{ImageSource, load::Bytes};

/// Literal substitutions for trusted, embedded, monochrome SVG assets.
#[derive(Clone, Copy, Debug)]
pub struct SvgStyle {
    /// Replacement for `currentColor`, usually `white` or `#ffffff` for draw-time tinting.
    pub current_color: &'static str,
    /// Replacement width for the catalog's default two-unit stroke; `None` preserves it.
    pub stroke_width: Option<&'static str>,
}

/// An immutable catalog of prepared SVG bytes.
pub struct SvgIconSet {
    icons: HashMap<&'static str, Arc<[u8]>>,
    uri_prefix: &'static str,
    fallback: &'static str,
}

impl SvgIconSet {
    /// Prepare a finite, compile-time catalog. The last entry wins for duplicate names.
    ///
    /// `uri_prefix` includes the scheme and trailing separator, e.g. `bytes://my-app/icons/`.
    /// `fallback` is an icon name in the same catalog. If neither the requested icon nor the
    /// fallback exists, `source` returns empty bytes for egui to report as a load error.
    /// Invalid UTF-8 is replaced lossily. This API is for trusted embedded assets, not
    /// user-supplied SVG documents.
    pub fn new(
        icons: &'static [(&'static str, &'static [u8])],
        style: SvgStyle,
        uri_prefix: &'static str,
        fallback: &'static str,
    ) -> Self {
        let stroke = style
            .stroke_width
            .map(|width| format!("stroke-width=\"{width}\""));
        let icons = icons
            .iter()
            .map(|(name, bytes)| {
                let mut svg =
                    String::from_utf8_lossy(bytes).replace("currentColor", style.current_color);
                if let Some(stroke) = &stroke {
                    svg = svg.replace("stroke-width=\"2\"", stroke);
                }
                (*name, Arc::from(svg.into_bytes()))
            })
            .collect();
        Self {
            icons,
            uri_prefix,
            fallback,
        }
    }

    /// Whether the catalog contains `name`, without applying the fallback.
    pub fn contains(&self, name: &str) -> bool {
        self.icons.contains_key(name)
    }

    /// Borrow the embedded name, for applications that map dynamic tool names to static names.
    pub fn canonical_name(&self, name: &str) -> Option<&'static str> {
        self.icons.get_key_value(name).map(|(key, _)| *key)
    }

    /// A source suitable for `egui::Image::new`, with the requested name in the URI.
    pub fn source(&self, name: &str) -> ImageSource<'static> {
        let bytes = self
            .icons
            .get(name)
            .or_else(|| self.icons.get(self.fallback))
            .cloned()
            .unwrap_or_default();
        ImageSource::Bytes {
            uri: format!("{}{name}.svg", self.uri_prefix).into(),
            bytes: Bytes::Shared(bytes),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICONS: &[(&str, &[u8])] = &[
        ("check", br#"<svg stroke="currentColor" stroke-width="2"/>"#),
        ("plain", br#"<svg stroke="currentColor"/>"#),
    ];

    #[test]
    fn applies_color_and_stroke_to_embedded_assets() {
        let icons = SvgIconSet::new(
            ICONS,
            SvgStyle {
                current_color: "#ffffff",
                stroke_width: Some("1.5"),
            },
            "bytes://faseela/icons/",
            "check",
        );
        let ImageSource::Bytes {
            uri,
            bytes: Bytes::Shared(bytes),
        } = icons.source("check")
        else {
            panic!("expected shared embedded SVG bytes");
        };
        assert_eq!(uri.as_ref(), "bytes://faseela/icons/check.svg");
        let svg = std::str::from_utf8(&bytes).expect("generated SVG is UTF-8");
        assert!(svg.contains("#ffffff"));
        assert!(svg.contains("stroke-width=\"1.5\""));
    }

    #[test]
    fn missing_icons_use_fallback_but_keep_requested_uri() {
        let icons = SvgIconSet::new(
            ICONS,
            SvgStyle {
                current_color: "white",
                stroke_width: None,
            },
            "bytes://faseela/",
            "check",
        );
        assert!(!icons.contains("missing"));
        assert_eq!(icons.canonical_name("check"), Some("check"));
        assert_eq!(icons.canonical_name("missing"), None);
        let ImageSource::Bytes { uri, .. } = icons.source("missing") else {
            panic!("expected an embedded SVG source");
        };
        assert_eq!(uri.as_ref(), "bytes://faseela/missing.svg");
    }
}

/// A built-in vector icon, painted with egui shapes — no assets, no new
/// dependency, and it works identically natively and in the browser.
///
/// The SVG catalog above is for applications that bring their own icon
/// assets. These vector icons are the library's own set, for the common
/// actions and file types an application needs before it has any assets
/// of its own. Paint one with [`Icon::paint`], show one inline with
/// [`Icon::show`], or put one on a button with
/// [`Button::icon_vector`](crate::buttons::Button::icon_vector).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    /// A down arrow into a tray.
    Download,
    /// A right-pointing triangle.
    Play,
    /// Two vertical bars.
    Pause,
    /// A plus sign.
    Plus,
    /// A minus sign.
    Minus,
    /// A magnifier.
    Search,
    /// A waste bin.
    Trash,
    /// An X.
    Close,
    /// A check mark.
    Check,
    /// A down chevron.
    ChevronDown,
    /// An up chevron.
    ChevronUp,
    /// A right chevron.
    ChevronRight,
    /// A left chevron.
    ChevronLeft,
    /// A folder.
    Folder,
    /// A blank page.
    File,
    /// A music note.
    Music,
    /// A film frame with a play triangle.
    Video,
    /// A page with text lines.
    Document,
    /// A box.
    Archive,
    /// A picture: a sun over mountains.
    Image,
    /// A grid of four squares: an application.
    App,
    /// A clock face.
    Clock,
    /// A five-pointed star.
    Star,
    /// A gear.
    Settings,
    /// A circular arrow.
    Refresh,
    /// A pencil.
    Pencil,
    /// A terminal prompt.
    Terminal,
    /// An i in a circle.
    Info,
    /// An exclamation in a triangle.
    Warning,
    /// A clock with a counter-clockwise arrow.
    History,
    /// Three lines with dots: a list.
    List,
    /// Three bars: a chart.
    Chart,
    /// A funnel.
    Filter,
}

impl Icon {
    /// Every icon, in declaration order. Useful for a gallery or a test
    /// that paints each one.
    pub const ALL: &'static [Icon] = &[
        Icon::Download,
        Icon::Play,
        Icon::Pause,
        Icon::Plus,
        Icon::Minus,
        Icon::Search,
        Icon::Trash,
        Icon::Close,
        Icon::Check,
        Icon::ChevronDown,
        Icon::ChevronUp,
        Icon::ChevronRight,
        Icon::ChevronLeft,
        Icon::Folder,
        Icon::File,
        Icon::Music,
        Icon::Video,
        Icon::Document,
        Icon::Archive,
        Icon::Image,
        Icon::App,
        Icon::Clock,
        Icon::Star,
        Icon::Settings,
        Icon::Refresh,
        Icon::Pencil,
        Icon::Terminal,
        Icon::Info,
        Icon::Warning,
        Icon::History,
        Icon::List,
        Icon::Chart,
        Icon::Filter,
    ];

    /// The icon's stable name, for example `"download"`.
    pub fn name(self) -> &'static str {
        match self {
            Icon::Download => "download",
            Icon::Play => "play",
            Icon::Pause => "pause",
            Icon::Plus => "plus",
            Icon::Minus => "minus",
            Icon::Search => "search",
            Icon::Trash => "trash",
            Icon::Close => "close",
            Icon::Check => "check",
            Icon::ChevronDown => "chevron-down",
            Icon::ChevronUp => "chevron-up",
            Icon::ChevronRight => "chevron-right",
            Icon::ChevronLeft => "chevron-left",
            Icon::Folder => "folder",
            Icon::File => "file",
            Icon::Music => "music",
            Icon::Video => "video",
            Icon::Document => "document",
            Icon::Archive => "archive",
            Icon::Image => "image",
            Icon::App => "app",
            Icon::Clock => "clock",
            Icon::Star => "star",
            Icon::Settings => "settings",
            Icon::Refresh => "refresh",
            Icon::Pencil => "pencil",
            Icon::Terminal => "terminal",
            Icon::Info => "info",
            Icon::Warning => "warning",
            Icon::History => "history",
            Icon::List => "list",
            Icon::Chart => "chart",
            Icon::Filter => "filter",
        }
    }

    /// Paint the icon into `rect` with `color`. The drawing uses the
    /// inner 76% of the rect, so the icon reads at small sizes without
    /// touching its bounds.
    pub fn paint(self, painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
        let width = (rect.width() * 0.09).clamp(1.2, 2.5);
        let stroke = egui::Stroke::new(width, color);
        let draw = Draw {
            painter,
            rect,
            stroke,
            color,
        };
        match self {
            Icon::Download => {
                draw.seg((0.5, 0.14), (0.5, 0.62));
                draw.polyline(&[(0.3, 0.42), (0.5, 0.62), (0.7, 0.42)]);
                draw.polyline(&[(0.2, 0.56), (0.2, 0.82), (0.8, 0.82), (0.8, 0.56)]);
            }
            Icon::Play => {
                draw.filled_poly(&[(0.32, 0.2), (0.32, 0.8), (0.8, 0.5)]);
            }
            Icon::Pause => {
                draw.filled_rect(0.3, 0.2, 0.44, 0.8);
                draw.filled_rect(0.56, 0.2, 0.7, 0.8);
            }
            Icon::Plus => {
                draw.seg((0.5, 0.2), (0.5, 0.8));
                draw.seg((0.2, 0.5), (0.8, 0.5));
            }
            Icon::Minus => {
                draw.seg((0.2, 0.5), (0.8, 0.5));
            }
            Icon::Search => {
                draw.circle((0.44, 0.44), 0.26);
                draw.seg((0.62, 0.62), (0.82, 0.82));
            }
            Icon::Trash => {
                draw.seg((0.24, 0.24), (0.76, 0.24));
                draw.seg((0.38, 0.24), (0.38, 0.16));
                draw.seg((0.62, 0.24), (0.62, 0.16));
                draw.polyline(&[(0.3, 0.24), (0.34, 0.84), (0.66, 0.84), (0.7, 0.24)]);
                draw.seg((0.44, 0.38), (0.46, 0.7));
                draw.seg((0.56, 0.38), (0.54, 0.7));
            }
            Icon::Close => {
                draw.seg((0.24, 0.24), (0.76, 0.76));
                draw.seg((0.76, 0.24), (0.24, 0.76));
            }
            Icon::Check => {
                draw.polyline(&[(0.2, 0.54), (0.42, 0.76), (0.82, 0.26)]);
            }
            Icon::ChevronDown => {
                draw.polyline(&[(0.24, 0.36), (0.5, 0.62), (0.76, 0.36)]);
            }
            Icon::ChevronUp => {
                draw.polyline(&[(0.24, 0.64), (0.5, 0.38), (0.76, 0.64)]);
            }
            Icon::ChevronRight => {
                draw.polyline(&[(0.36, 0.24), (0.62, 0.5), (0.36, 0.76)]);
            }
            Icon::ChevronLeft => {
                draw.polyline(&[(0.64, 0.24), (0.38, 0.5), (0.64, 0.76)]);
            }
            Icon::Folder => {
                draw.polyline(&[
                    (0.18, 0.3),
                    (0.42, 0.3),
                    (0.5, 0.4),
                    (0.82, 0.4),
                    (0.82, 0.8),
                    (0.18, 0.8),
                    (0.18, 0.3),
                ]);
            }
            Icon::File => {
                draw.polyline(&[
                    (0.3, 0.16),
                    (0.64, 0.16),
                    (0.76, 0.28),
                    (0.76, 0.84),
                    (0.3, 0.84),
                    (0.3, 0.16),
                ]);
                draw.polyline(&[(0.64, 0.16), (0.64, 0.28), (0.76, 0.28)]);
            }
            Icon::Music => {
                draw.seg((0.66, 0.2), (0.66, 0.68));
                draw.polyline(&[(0.66, 0.2), (0.82, 0.28), (0.8, 0.42)]);
                draw.filled_circle((0.52, 0.7), 0.14);
            }
            Icon::Video => {
                draw.round_rect(0.16, 0.26, 0.84, 0.74, 0.08);
                draw.filled_poly(&[(0.4, 0.38), (0.4, 0.62), (0.66, 0.5)]);
            }
            Icon::Document => {
                draw.polyline(&[
                    (0.3, 0.16),
                    (0.64, 0.16),
                    (0.76, 0.28),
                    (0.76, 0.84),
                    (0.3, 0.84),
                    (0.3, 0.16),
                ]);
                draw.seg((0.4, 0.42), (0.66, 0.42));
                draw.seg((0.4, 0.56), (0.66, 0.56));
                draw.seg((0.4, 0.7), (0.58, 0.7));
            }
            Icon::Archive => {
                draw.polyline(&[
                    (0.2, 0.32),
                    (0.8, 0.32),
                    (0.8, 0.8),
                    (0.2, 0.8),
                    (0.2, 0.32),
                ]);
                draw.seg((0.2, 0.46), (0.8, 0.46));
                draw.polyline(&[(0.38, 0.32), (0.38, 0.2), (0.62, 0.2), (0.62, 0.32)]);
            }
            Icon::Image => {
                draw.round_rect(0.16, 0.2, 0.84, 0.8, 0.08);
                draw.filled_circle((0.36, 0.38), 0.08);
                draw.polyline(&[
                    (0.16, 0.68),
                    (0.4, 0.46),
                    (0.56, 0.62),
                    (0.68, 0.5),
                    (0.84, 0.66),
                ]);
            }
            Icon::App => {
                draw.filled_rect(0.18, 0.18, 0.42, 0.42);
                draw.filled_rect(0.58, 0.18, 0.82, 0.42);
                draw.filled_rect(0.18, 0.58, 0.42, 0.82);
                draw.filled_rect(0.58, 0.58, 0.82, 0.82);
            }
            Icon::Clock => {
                draw.circle((0.5, 0.5), 0.32);
                draw.seg((0.5, 0.5), (0.5, 0.3));
                draw.seg((0.5, 0.5), (0.66, 0.58));
            }
            Icon::Star => {
                let mut points = Vec::with_capacity(10);
                for i in 0..10 {
                    let radius = if i % 2 == 0 { 0.34 } else { 0.15 };
                    let angle =
                        -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                    points.push((0.5 + radius * angle.cos(), 0.5 + radius * angle.sin()));
                }
                points.push(points[0]);
                draw.polyline(&points);
            }
            Icon::Settings => {
                draw.circle((0.5, 0.5), 0.16);
                for i in 0..8 {
                    let angle = i as f32 * std::f32::consts::FRAC_PI_4;
                    let (sin, cos) = angle.sin_cos();
                    draw.seg(
                        (0.5 + 0.24 * cos, 0.5 + 0.24 * sin),
                        (0.5 + 0.34 * cos, 0.5 + 0.34 * sin),
                    );
                }
            }
            Icon::Refresh => {
                draw.arc((0.5, 0.5), 0.3, 0.6, 5.6);
                draw.polyline(&[(0.78, 0.3), (0.82, 0.52), (0.6, 0.46)]);
            }
            Icon::Pencil => {
                draw.polyline(&[
                    (0.24, 0.76),
                    (0.3, 0.5),
                    (0.66, 0.18),
                    (0.8, 0.32),
                    (0.44, 0.64),
                    (0.24, 0.76),
                ]);
                draw.seg((0.3, 0.5), (0.44, 0.64));
            }
            Icon::Terminal => {
                draw.polyline(&[(0.22, 0.32), (0.42, 0.5), (0.22, 0.68)]);
                draw.seg((0.52, 0.68), (0.78, 0.68));
            }
            Icon::Info => {
                draw.circle((0.5, 0.5), 0.32);
                draw.filled_circle((0.5, 0.36), 0.055);
                draw.seg((0.5, 0.48), (0.5, 0.68));
            }
            Icon::Warning => {
                draw.polyline(&[(0.5, 0.16), (0.84, 0.76), (0.16, 0.76), (0.5, 0.16)]);
                draw.seg((0.5, 0.38), (0.5, 0.58));
                draw.filled_circle((0.5, 0.68), 0.05);
            }
            Icon::History => {
                draw.arc((0.5, 0.5), 0.3, 0.9, 5.4);
                draw.polyline(&[(0.54, 0.14), (0.72, 0.26), (0.52, 0.34)]);
                draw.seg((0.5, 0.5), (0.5, 0.34));
                draw.seg((0.5, 0.5), (0.62, 0.58));
            }
            Icon::List => {
                for y in [0.26, 0.5, 0.74] {
                    draw.filled_circle((0.24, y), 0.055);
                    draw.seg((0.36, y), (0.8, y));
                }
            }
            Icon::Chart => {
                draw.filled_rect(0.2, 0.56, 0.34, 0.8);
                draw.filled_rect(0.43, 0.4, 0.57, 0.8);
                draw.filled_rect(0.66, 0.24, 0.8, 0.8);
            }
            Icon::Filter => {
                draw.polyline(&[
                    (0.18, 0.22),
                    (0.82, 0.22),
                    (0.58, 0.52),
                    (0.58, 0.78),
                    (0.42, 0.78),
                    (0.42, 0.52),
                    (0.18, 0.22),
                ]);
            }
        }
    }

    /// Show the icon inline, painted in `color`, at `size` points square.
    /// Returns the response for the allocated space.
    pub fn show(self, ui: &mut egui::Ui, size: f32, color: egui::Color32) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        self.paint(ui.painter(), rect, color);
        response
    }
}

/// The drawing helpers for one icon: unit coordinates (0..1) mapped into
/// the icon rect with a 12% inset on each side.
struct Draw<'a> {
    painter: &'a egui::Painter,
    rect: egui::Rect,
    stroke: egui::Stroke,
    color: egui::Color32,
}

impl Draw<'_> {
    fn pt(&self, x: f32, y: f32) -> egui::Pos2 {
        let inset = self.rect.size() * 0.12;
        let origin = self.rect.min + inset;
        let size = self.rect.size() - inset * 2.0;
        egui::pos2(origin.x + x * size.x, origin.y + y * size.y)
    }

    fn seg(&self, a: (f32, f32), b: (f32, f32)) {
        self.painter
            .line_segment([self.pt(a.0, a.1), self.pt(b.0, b.1)], self.stroke);
    }

    fn polyline(&self, points: &[(f32, f32)]) {
        let points: Vec<egui::Pos2> = points.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.painter.line(points, self.stroke);
    }

    fn circle(&self, center: (f32, f32), radius: f32) {
        let radius = radius * self.rect.width().min(self.rect.height()) * 0.76;
        self.painter.circle(
            self.pt(center.0, center.1),
            radius,
            egui::Color32::TRANSPARENT,
            self.stroke,
        );
    }

    fn filled_circle(&self, center: (f32, f32), radius: f32) {
        let radius = radius * self.rect.width().min(self.rect.height()) * 0.76;
        self.painter
            .circle_filled(self.pt(center.0, center.1), radius, self.color);
    }

    fn filled_poly(&self, points: &[(f32, f32)]) {
        let points: Vec<egui::Pos2> = points.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.painter.add(egui::Shape::convex_polygon(
            points,
            self.color,
            egui::Stroke::NONE,
        ));
    }

    fn filled_rect(&self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.painter.rect_filled(
            egui::Rect::from_min_max(self.pt(x0, y0), self.pt(x1, y1)),
            0.0,
            self.color,
        );
    }

    fn round_rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32) {
        self.painter.rect_stroke(
            egui::Rect::from_min_max(self.pt(x0, y0), self.pt(x1, y1)),
            egui::CornerRadius::same((radius * self.rect.width()) as u8),
            self.stroke,
            egui::StrokeKind::Inside,
        );
    }

    /// An arc centred at `center` with unit `radius`, from `start` to
    /// `end` radians, drawn as a polyline.
    fn arc(&self, center: (f32, f32), radius: f32, start: f32, end: f32) {
        let steps = 24;
        let points: Vec<(f32, f32)> = (0..=steps)
            .map(|i| {
                let angle = start + (end - start) * i as f32 / steps as f32;
                (
                    center.0 + radius * angle.cos(),
                    center.1 + radius * angle.sin(),
                )
            })
            .collect();
        self.polyline(&points);
    }
}

#[cfg(test)]
mod vector_icon_tests {
    use super::*;
    use egui::{Context, RawInput, Rect, Vec2};

    #[test]
    fn every_icon_has_a_unique_name() {
        let mut names: Vec<&str> = Icon::ALL.iter().map(|icon| icon.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Icon::ALL.len());
    }

    #[test]
    fn every_icon_paints_without_panicking() {
        let ctx = Context::default();
        let output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(400.0, 400.0),
                )),
                focused: true,
                events: Vec::new(),
                ..Default::default()
            },
            |ui| {
                for (index, icon) in Icon::ALL.iter().enumerate() {
                    let x = (index % 8) as f32 * 32.0;
                    let y = (index / 8) as f32 * 32.0;
                    let rect = Rect::from_min_size(egui::pos2(x, y), Vec2::splat(24.0));
                    icon.paint(ui.painter(), rect, egui::Color32::BLACK);
                }
            },
        );
        let mut output = output;
        output.textures_delta.clear();
        assert!(!output.shapes.is_empty());
    }

    #[test]
    fn icon_show_allocates_the_requested_size() {
        let ctx = Context::default();
        let output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(100.0, 100.0),
                )),
                focused: true,
                events: Vec::new(),
                ..Default::default()
            },
            |ui| {
                let response = Icon::Download.show(ui, 24.0, egui::Color32::BLACK);
                assert_eq!(response.rect.size(), Vec2::splat(24.0));
            },
        );
        let mut output = output;
        output.textures_delta.clear();
    }
}
