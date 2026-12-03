//! Faseela Downloads: a download-manager application in the style of
//! Internet Download Manager, built only from faseela-ui's public APIs.
//!
//! The download engine is simulated, not a network client: each download
//! advances by a deterministic speed every frame, so the queue, the
//! categories, the pause/resume/cancel flow, the speed limit, and the
//! statistics all behave like a real manager without touching the network
//! — and the app runs identically natively and in the browser. It
//! exercises the same pieces as the other example apps — the [`Shell`]
//! frame with theme/direction settings, [`Dialog`] confirmation,
//! [`Toasts`] feedback, [`Router`] navigation between the Downloads /
//! Finished views, a [`CommandBus`] so view code dispatches commands
//! instead of mutating state, a [`Store`] holding the downloads and
//! settings, an [`AppState`] holding the live statistics the
//! [`StatsExtension`] shows, and an [`ExtensionRegistry`] the
//! application loads that extension into. A [`Lifecycle`] tracks the
//! application's phase and its unsaved changes, and the window close
//! goes through it. Downloads are stored with a hand-rolled
//! tab-separated encoding (see [`encode_downloads`] /
//! [`decode_downloads`]); there is no database and no new dependency.
use eframe::egui::{self, Id, Key, KeyboardShortcut, Modifiers, RichText, Ui};
use faseela_ui::{
    app::{AppSettings, Shell, ShellSection, ShellState},
    buttons::{Button, ButtonVariant, ControlSize},
    commands::CommandBus,
    context::AppContext,
    dialogs::Dialog,
    direction,
    extensions::{Extension, ExtensionRegistry},
    forms::{Select, TextField},
    icons::Icon,
    lifecycle::{CloseDecision, Lifecycle, LifecyclePhase},
    menus::{Menu, MenuBar, MenuEntry, MenuItem},
    palette::{CommandPalette, PaletteItem},
    router::Router,
    shortcuts::ShortcutRegistry,
    state::AppState,
    store::Store,
    theme,
    toasts::{Toast, ToastTone, Toasts},
    widgets::{Badge, BadgeTone, Card, EmptyState, SectionHeader},
};
use std::time::Instant;

const STORAGE_KEY: &str = "faseela-downloads-v1";
const URL_ID: &str = "downloads-new-url";
const FILENAME_ID: &str = "downloads-new-filename";
const MAX_DOWNLOADS: usize = 200;
const MAX_SIMULTANEOUS: usize = 2;

/// A download's state. The engine only advances `Downloading` ones;
/// `Queued` ones start when a slot frees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DownloadState {
    #[default]
    Queued,
    Downloading,
    Paused,
    Completed,
    Cancelled,
}

impl DownloadState {
    fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Downloading => "Downloading",
            Self::Paused => "Paused",
            Self::Completed => "Completed",
            Self::Cancelled => "Cancelled",
        }
    }

    /// The vector icon for this state, painted in the row.
    fn vector_icon(self) -> Icon {
        match self {
            Self::Queued => Icon::Clock,
            Self::Downloading => Icon::Download,
            Self::Paused => Icon::Pause,
            Self::Completed => Icon::Check,
            Self::Cancelled => Icon::Close,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::Queued => "q",
            Self::Downloading => "d",
            Self::Paused => "p",
            Self::Completed => "c",
            Self::Cancelled => "x",
        }
    }

    fn from_code(code: &str) -> Self {
        match code {
            "d" => Self::Downloading,
            "p" => Self::Paused,
            "c" => Self::Completed,
            "x" => Self::Cancelled,
            _ => Self::Queued,
        }
    }
}

/// A download category, derived from the file extension when a download
/// is added.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    #[default]
    General,
    Video,
    Music,
    Documents,
    Programs,
    Compressed,
}

impl Category {
    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Video => "Video",
            Self::Music => "Music",
            Self::Documents => "Documents",
            Self::Programs => "Programs",
            Self::Compressed => "Compressed",
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::General => "g",
            Self::Video => "v",
            Self::Music => "m",
            Self::Documents => "d",
            Self::Programs => "p",
            Self::Compressed => "c",
        }
    }

    fn from_code(code: &str) -> Self {
        match code {
            "v" => Self::Video,
            "m" => Self::Music,
            "d" => Self::Documents,
            "p" => Self::Programs,
            "c" => Self::Compressed,
            _ => Self::General,
        }
    }

    /// The vector icon for a file of this category.
    pub fn icon(self) -> Icon {
        match self {
            Self::General => Icon::File,
            Self::Video => Icon::Video,
            Self::Music => Icon::Music,
            Self::Documents => Icon::Document,
            Self::Programs => Icon::App,
            Self::Compressed => Icon::Archive,
        }
    }

    /// The tile color for this category, like a file manager's file-type
    /// colors: video violet, music green, documents blue, programs amber,
    /// compressed gray.
    pub fn color(self) -> egui::Color32 {
        match self {
            Self::General => egui::Color32::from_rgb(0x61, 0x61, 0x61),
            Self::Video => egui::Color32::from_rgb(0x7C, 0x3A, 0xED),
            Self::Music => egui::Color32::from_rgb(0x15, 0x80, 0x3D),
            Self::Documents => egui::Color32::from_rgb(0x00, 0x67, 0xB8),
            Self::Programs => egui::Color32::from_rgb(0xB4, 0x53, 0x09),
            Self::Compressed => egui::Color32::from_rgb(0x6B, 0x72, 0x80),
        }
    }

    /// The category for a filename, from its extension.
    pub fn from_filename(filename: &str) -> Self {
        let lower = filename.to_lowercase();
        let ext = lower.rsplit('.').next().unwrap_or("");
        match ext {
            "mp4" | "mkv" | "webm" | "mov" | "avi" => Self::Video,
            "mp3" | "flac" | "ogg" | "wav" | "aac" => Self::Music,
            "pdf" | "doc" | "docx" | "txt" | "epub" | "odt" => Self::Documents,
            "exe" | "msi" | "deb" | "rpm" | "dmg" | "apk" | "iso" => Self::Programs,
            "zip" | "7z" | "tar" | "gz" | "rar" | "xz" => Self::Compressed,
            _ => Self::General,
        }
    }
}

/// One download: application-owned data, not library state.
#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub id: u64,
    pub url: String,
    pub filename: String,
    pub size_bytes: u64,
    pub downloaded_bytes: u64,
    pub state: DownloadState,
    pub category: Category,
    /// Base speed in bytes per second. The engine wobbles it slightly so
    /// the transfer rate looks alive instead of frozen.
    pub base_speed_bps: f64,
    /// Seconds this download has been actively downloading.
    pub active_secs: f32,
}

impl Download {
    fn new(id: u64, url: String, filename: String, size_bytes: u64) -> Self {
        let category = Category::from_filename(&filename);
        // 1.5–4 MB/s by id, so downloads of different sizes finish on
        // different timescales.
        let base_speed_bps = 1_500_000.0 + (id % 5) as f64 * 500_000.0;
        Self {
            id,
            url,
            filename,
            size_bytes: size_bytes.max(1),
            downloaded_bytes: 0,
            state: DownloadState::Queued,
            category,
            base_speed_bps,
            active_secs: 0.0,
        }
    }

    fn progress(&self) -> f32 {
        (self.downloaded_bytes as f32 / self.size_bytes as f32).clamp(0.0, 1.0)
    }

    /// Current speed in bytes per second, with a deterministic wobble so
    /// the rate moves a little over time.
    fn speed_bps(&self) -> f64 {
        let wobble = 0.85 + 0.15 * (self.active_secs * 0.9 + self.id as f32).sin() as f64;
        self.base_speed_bps * wobble
    }

    /// Seconds left at the current speed, or `None` when not downloading.
    fn eta_secs(&self) -> Option<f64> {
        if self.state != DownloadState::Downloading {
            return None;
        }
        let remaining = self.size_bytes.saturating_sub(self.downloaded_bytes) as f64;
        let speed = self.speed_bps().max(1.0);
        Some(remaining / speed)
    }
}

/// One engine step. `downloads` is advanced by `dt` seconds. Queued
/// downloads start while a slot is free and the queue is running. The
/// speed limit, when set, is split equally among the active downloads.
/// Pure: no I/O, no time source — the app passes `dt` in.
pub fn tick(
    downloads: &mut [Download],
    dt: f32,
    queue_running: bool,
    speed_limit_bps: Option<f64>,
) {
    if queue_running {
        let active = downloads
            .iter()
            .filter(|d| d.state == DownloadState::Downloading)
            .count();
        let mut free = MAX_SIMULTANEOUS.saturating_sub(active);
        for download in downloads.iter_mut() {
            if free == 0 {
                break;
            }
            if download.state == DownloadState::Queued {
                download.state = DownloadState::Downloading;
                free -= 1;
            }
        }
    }
    let active = downloads
        .iter()
        .filter(|d| d.state == DownloadState::Downloading)
        .count();
    let share = speed_limit_bps.map(|limit| limit / active.max(1) as f64);
    for download in downloads.iter_mut() {
        if download.state != DownloadState::Downloading {
            continue;
        }
        download.active_secs += dt;
        let mut speed = download.speed_bps();
        if let Some(share) = share {
            speed = speed.min(share);
        }
        let advanced = (speed * dt as f64) as u64;
        download.downloaded_bytes = download
            .downloaded_bytes
            .saturating_add(advanced)
            .min(download.size_bytes);
        if download.downloaded_bytes >= download.size_bytes {
            download.state = DownloadState::Completed;
        }
    }
}

/// Format a byte count: 512 B, 3.2 KB, 45.0 MB, 1.2 GB.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Format a transfer rate: 512 B/s, 3.2 KB/s, 2.5 MB/s.
pub fn format_speed(bytes_per_sec: f64) -> String {
    format!("{}/s", format_bytes(bytes_per_sec as u64))
}

/// Format a duration: 45 s, 3:12, 1:05:30. `None` renders as an em dash.
pub fn format_eta(secs: Option<f64>) -> String {
    let Some(secs) = secs else {
        return "—".to_owned();
    };
    let secs = secs.max(0.0) as u64;
    let (hours, mins, secs) = (secs / 3600, (secs / 60) % 60, secs % 60);
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins}:{secs:02}")
    }
}

/// The filename for a URL: the last path segment, query and fragment
/// stripped, `%20` decoded. Falls back to "download".
pub fn filename_from_url(url: &str) -> String {
    let without_scheme = url.split("://").nth(1).unwrap_or(url);
    let path = without_scheme
        .split(['?', '#'])
        .next()
        .unwrap_or(without_scheme);
    let name = path.rsplit('/').next().unwrap_or("");
    let name = name.replace("%20", " ");
    if name.is_empty() {
        "download".to_owned()
    } else {
        name
    }
}

/// A plausible size for a URL the user adds: a deterministic 2 MB–800 MB
/// from a hash of the URL, so the same URL always gets the same size.
pub fn simulated_size_bytes(url: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in url.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    2_000_000 + hash % 798_000_000
}

/// Whether a URL looks downloadable: an http(s) URL with something after
/// the scheme.
pub fn valid_url(url: &str) -> bool {
    let trimmed = url.trim();
    (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
        && trimmed.len() > "https://".len()
}

/// Which list the router shows. The route is the source of truth:
/// `/downloads`, `/finished`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DownloadsView {
    #[default]
    Downloads,
    Finished,
}

impl DownloadsView {
    fn path(self) -> &'static str {
        match self {
            Self::Downloads => "/downloads",
            Self::Finished => "/finished",
        }
    }

    fn section_index(self) -> usize {
        match self {
            Self::Downloads => 0,
            Self::Finished => 1,
        }
    }

    fn from_path(path: &str) -> Self {
        match path {
            "/finished" => Self::Finished,
            _ => Self::Downloads,
        }
    }
}

/// The category filter inside the Downloads view. `All` shows every
/// download; the rest filter by state or by file category.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DownloadFilter {
    #[default]
    All,
    Active,
    Queued,
    Paused,
    Video,
    Music,
    Documents,
    Programs,
    Compressed,
}

impl DownloadFilter {
    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Active => "Active",
            Self::Queued => "Queued",
            Self::Paused => "Paused",
            Self::Video => "Video",
            Self::Music => "Music",
            Self::Documents => "Documents",
            Self::Programs => "Programs",
            Self::Compressed => "Compressed",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::All => Icon::List,
            Self::Active => Icon::Play,
            Self::Queued => Icon::Clock,
            Self::Paused => Icon::Pause,
            Self::Video => Icon::Video,
            Self::Music => Icon::Music,
            Self::Documents => Icon::Document,
            Self::Programs => Icon::App,
            Self::Compressed => Icon::Archive,
        }
    }

    fn matches(self, download: &Download) -> bool {
        match self {
            Self::All => true,
            Self::Active => download.state == DownloadState::Downloading,
            Self::Queued => download.state == DownloadState::Queued,
            Self::Paused => download.state == DownloadState::Paused,
            Self::Video => download.category == Category::Video,
            Self::Music => download.category == Category::Music,
            Self::Documents => download.category == Category::Documents,
            Self::Programs => download.category == Category::Programs,
            Self::Compressed => download.category == Category::Compressed,
        }
    }
}

const FILTERS: [DownloadFilter; 9] = [
    DownloadFilter::All,
    DownloadFilter::Active,
    DownloadFilter::Queued,
    DownloadFilter::Paused,
    DownloadFilter::Video,
    DownloadFilter::Music,
    DownloadFilter::Documents,
    DownloadFilter::Programs,
    DownloadFilter::Compressed,
];

/// Application commands, dispatched from view code and handled once per
/// frame in `DownloadsApp::ui` after the shell draws.
#[derive(Clone, Debug, PartialEq, Eq)]
enum DownloadCommand {
    /// Open the Add URL dialog.
    New,
    /// Add the download currently typed in the Add URL dialog.
    Add,
    /// Pause the download with this id.
    Pause(u64),
    /// Resume (re-queue) the download with this id.
    Resume(u64),
    /// Cancel the download with this id.
    Cancel(u64),
    /// Restart the download with this id from zero.
    Restart(u64),
    /// Delete the download with this id.
    Delete(u64),
    /// Show the details dialog for the download with this id.
    Details(u64),
    /// Pause every active download.
    PauseAll,
    /// Resume every paused download.
    ResumeAll,
    /// Start or stop the queue.
    ToggleQueue,
    /// Ask for confirmation before deleting all finished downloads.
    ClearFinished,
    /// Show this view.
    GoTo(DownloadsView),
    /// Open the command palette when it is closed, close it when open.
    TogglePalette,
    /// Show the about toast.
    ShowAbout,
}

pub struct DownloadsApp {
    shell: ShellState,
    router: Router,
    commands: CommandBus<DownloadCommand>,
    store: Store,
    state: AppState,
    lifecycle: Lifecycle,
    palette: CommandPalette,
    show_palette: bool,
    shortcuts: ShortcutRegistry<DownloadCommand>,
    extensions: ExtensionRegistry<DownloadCommand>,
    downloads: Vec<Download>,
    next_id: u64,
    filter: DownloadFilter,
    search: String,
    queue_running: bool,
    speed_limit_index: usize,
    new_url: String,
    new_filename: String,
    show_add: bool,
    show_clear: bool,
    show_details: Option<u64>,
    show_close_confirm: bool,
    dirty: bool,
    last_tick: Instant,
    toasts: Toasts,
}

/// The speed-limit options in the toolbar Select. Index 0 is no limit.
const SPEED_LIMITS: [(&str, Option<f64>); 4] = [
    ("No limit", None),
    ("512 KB/s", Some(512.0 * 1024.0)),
    ("1 MB/s", Some(1024.0 * 1024.0)),
    ("5 MB/s", Some(5.0 * 1024.0 * 1024.0)),
];

/// Live statistics, kept in the shared [`AppState`] for the
/// [`StatsExtension`] to read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct DownloadStats {
    total_bytes: u64,
    completed: usize,
    active: usize,
    active_speed_bps: f64,
}

/// An example extension: a Statistics section that reads its numbers from
/// the shared state, which the application keeps up to date.
struct StatsExtension;

impl Extension<DownloadCommand> for StatsExtension {
    fn id(&self) -> &str {
        "statistics"
    }

    fn name(&self) -> &str {
        "Statistics"
    }

    fn sections(&self) -> Vec<ShellSection<'static>> {
        vec![
            ShellSection::new("Statistics")
                .id("statistics")
                .icon(Icon::Chart),
        ]
    }

    fn render(&mut self, ui: &mut Ui, ctx: &mut AppContext<'_, DownloadCommand>) {
        let stats = ctx.state.get::<DownloadStats>().unwrap_or_default();
        Card::new().show(ui, |ui| {
            SectionHeader::new("Statistics")
                .caption("An example extension: it reads its numbers from the shared state.")
                .show(ui);
            ui.add_space(8.0);
            ui.label(format!(
                "{} downloaded in total",
                format_bytes(stats.total_bytes)
            ));
            ui.add_space(4.0);
            ui.label(format!(
                "{} completed · {} active at {}",
                stats.completed,
                stats.active,
                format_speed(stats.active_speed_bps)
            ));
            ui.add_space(8.0);
            ui.label(format!("Current route: {}", ctx.router.current().path()));
            ui.label(format!("State version: {}", ctx.state.version()));
        });
    }
}

/// Recompute the statistics the [`StatsExtension`] reads from the state.
fn update_stats(state: &mut AppState, downloads: &[Download]) {
    state.set(DownloadStats {
        total_bytes: downloads.iter().map(|d| d.downloaded_bytes).sum(),
        completed: downloads
            .iter()
            .filter(|d| d.state == DownloadState::Completed)
            .count(),
        active: downloads
            .iter()
            .filter(|d| d.state == DownloadState::Downloading)
            .count(),
        active_speed_bps: downloads
            .iter()
            .filter(|d| d.state == DownloadState::Downloading)
            .map(|d| d.speed_bps())
            .sum(),
    });
}

/// The downloads app's keyboard shortcuts: add a download, and the palette.
fn default_shortcuts() -> ShortcutRegistry<DownloadCommand> {
    let mut shortcuts = ShortcutRegistry::new();
    shortcuts.bind(
        KeyboardShortcut::new(Modifiers::COMMAND, Key::N),
        DownloadCommand::New,
    );
    shortcuts.bind(
        KeyboardShortcut::new(Modifiers::COMMAND, Key::K),
        DownloadCommand::TogglePalette,
    );
    shortcuts
}

/// The downloads app's menu bar, rebuilt every frame.
fn downloads_menu_bar() -> MenuBar {
    MenuBar::new(vec![
        Menu::new(
            "File",
            vec![
                MenuEntry::Item(
                    MenuItem::new("new", "Add URL…")
                        .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::N)),
                ),
                MenuEntry::Item(MenuItem::new("pause-all", "Pause all")),
                MenuEntry::Item(MenuItem::new("resume-all", "Resume all")),
                MenuEntry::Separator,
                MenuEntry::Item(
                    MenuItem::new("palette", "Command palette")
                        .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::K)),
                ),
            ],
        ),
        Menu::new(
            "View",
            vec![
                MenuEntry::Item(MenuItem::new("downloads", "Downloads")),
                MenuEntry::Item(MenuItem::new("finished", "Finished")),
            ],
        ),
        Menu::new(
            "Help",
            vec![MenuEntry::Item(MenuItem::new(
                "about",
                "About Faseela Downloads",
            ))],
        ),
    ])
}

fn starter_downloads() -> Vec<Download> {
    let mut iso = Download::new(
        1,
        "https://cdn.faseela.example/releases/faseela-0.16.0.iso".to_owned(),
        "faseela-0.16.0.iso".to_owned(),
        1_288_490_188,
    );
    iso.downloaded_bytes = 580_000_000;
    iso.state = DownloadState::Downloading;
    iso.active_secs = 320.0;
    let mut video = Download::new(
        2,
        "https://videos.example.com/faseela-tour.mp4".to_owned(),
        "faseela-tour.mp4".to_owned(),
        335_544_320,
    );
    video.state = DownloadState::Queued;
    let mut zip = Download::new(
        3,
        "https://files.example.com/wallpapers.zip".to_owned(),
        "wallpapers.zip".to_owned(),
        89_128_960,
    );
    zip.downloaded_bytes = 53_477_376;
    zip.state = DownloadState::Paused;
    zip.active_secs = 40.0;
    let mut pdf = Download::new(
        4,
        "https://docs.example.com/faseela-manual.pdf".to_owned(),
        "faseela-manual.pdf".to_owned(),
        12_582_912,
    );
    pdf.downloaded_bytes = pdf.size_bytes;
    pdf.state = DownloadState::Completed;
    pdf.active_secs = 9.0;
    let mut song = Download::new(
        5,
        "https://music.example.com/nile-song.flac".to_owned(),
        "nile-song.flac".to_owned(),
        29_360_128,
    );
    song.state = DownloadState::Queued;
    vec![iso, video, zip, pdf, song]
}

impl Default for DownloadsApp {
    fn default() -> Self {
        let downloads = starter_downloads();
        let mut store = Store::new();
        let mut state = AppState::new();
        update_stats(&mut state, &downloads);
        let mut router = Router::new("/downloads");
        let mut commands = CommandBus::new();
        let mut toasts = Toasts::new();
        let mut extensions = ExtensionRegistry::new();
        extensions.register(StatsExtension);
        {
            let mut ctx = AppContext::new(
                &mut router,
                &mut commands,
                &mut toasts,
                &mut store,
                &mut state,
            );
            extensions.load_all(&mut ctx);
        }
        Self {
            shell: ShellState::default(),
            router,
            commands,
            store,
            state,
            lifecycle: Lifecycle::new(),
            palette: CommandPalette::new(palette_items(&downloads)),
            show_palette: false,
            shortcuts: default_shortcuts(),
            extensions,
            downloads,
            next_id: 6,
            filter: DownloadFilter::All,
            search: String::new(),
            queue_running: true,
            speed_limit_index: 0,
            new_url: String::new(),
            new_filename: String::new(),
            show_add: false,
            show_clear: false,
            show_details: None,
            show_close_confirm: false,
            dirty: false,
            last_tick: Instant::now(),
            toasts,
        }
    }
}

impl DownloadsApp {
    /// Load saved state from `eframe` storage, falling back to the starter
    /// downloads when nothing was saved yet. The store holds the downloads
    /// under `downloads`, the settings under `settings`, and the queue
    /// state under `queue`.
    pub fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        let mut store = storage
            .and_then(|storage| storage.get_string(STORAGE_KEY))
            .map(|saved| Store::decode(&saved))
            .unwrap_or_default();
        let downloads = store
            .get("downloads")
            .map(decode_downloads)
            .filter(|downloads| !downloads.is_empty());
        let Some(downloads) = downloads else {
            return Self::default();
        };
        let next_id = downloads.iter().map(|d| d.id).max().unwrap_or(0) + 1;
        let mut shell = ShellState::default();
        if let Some(encoded) = store.get("settings") {
            shell.settings = AppSettings::decode(encoded);
        }
        let queue_running = store.get("queue") != Some("stopped");
        let speed_limit_index = store
            .get("speed-limit")
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|index| *index < SPEED_LIMITS.len())
            .unwrap_or(0);
        let mut state = AppState::new();
        update_stats(&mut state, &downloads);
        let mut router = Router::new("/downloads");
        let mut commands = CommandBus::new();
        let mut toasts = Toasts::new();
        let mut extensions = ExtensionRegistry::new();
        extensions.register(StatsExtension);
        {
            let mut ctx = AppContext::new(
                &mut router,
                &mut commands,
                &mut toasts,
                &mut store,
                &mut state,
            );
            extensions.load_all(&mut ctx);
        }
        Self {
            shell,
            router,
            commands,
            store,
            state,
            lifecycle: Lifecycle::new(),
            palette: CommandPalette::new(palette_items(&downloads)),
            show_palette: false,
            shortcuts: default_shortcuts(),
            extensions,
            downloads,
            next_id,
            filter: DownloadFilter::All,
            search: String::new(),
            queue_running,
            speed_limit_index,
            new_url: String::new(),
            new_filename: String::new(),
            show_add: false,
            show_clear: false,
            show_details: None,
            show_close_confirm: false,
            dirty: false,
            last_tick: Instant::now(),
            toasts,
        }
    }

    fn sections(&self) -> Vec<ShellSection<'static>> {
        let mut sections = vec![
            ShellSection::new("Downloads")
                .id("downloads")
                .icon(Icon::Download),
            ShellSection::new("Finished")
                .id("finished")
                .icon(Icon::Check),
            ShellSection::new("About").id("about").icon(Icon::Info),
        ];
        sections.extend(self.extensions.sections());
        sections
    }

    /// Persist the downloads, settings, and queue state into `eframe` storage.
    fn persist(&mut self, frame: &mut eframe::Frame) {
        self.store
            .set("downloads", encode_downloads(&self.downloads));
        self.store.set("settings", self.shell.settings.encode());
        self.store.set(
            "queue",
            if self.queue_running {
                "running"
            } else {
                "stopped"
            },
        );
        self.store
            .set("speed-limit", self.speed_limit_index.to_string());
        update_stats(&mut self.state, &self.downloads);
        if let Some(storage) = frame.storage_mut() {
            storage.set_string(STORAGE_KEY, self.store.encode());
        }
        self.dirty = false;
    }
}

impl eframe::App for DownloadsApp {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        // Advance the engine by the time since the last frame, capped so
        // a long pause (a minimized window, a breakpoint) does not jump
        // the progress forward. While anything is downloading, ask for
        // another frame so the progress bars keep moving.
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().min(0.5);
        self.last_tick = now;
        let limit = SPEED_LIMITS[self.speed_limit_index].1;
        tick(&mut self.downloads, dt, self.queue_running, limit);
        if self
            .downloads
            .iter()
            .any(|d| d.state == DownloadState::Downloading)
        {
            self.dirty = true;
            ui.ctx().request_repaint();
        }
        // Shortcuts are polled once per frame and dispatched as commands,
        // so they go through the same drain loop as every other action.
        if let Some(command) = self.shortcuts.poll(ui.ctx()) {
            self.commands.dispatch(command);
        }
        // The menu bar renders at the top of the window, before the
        // shell, so the shell lays out below it. A click in the bar
        // dispatches the item's command like any other action.
        let menu_bar = downloads_menu_bar();
        if let Some(id) = menu_bar.show(ui) {
            match id.as_str() {
                "new" => self.commands.dispatch(DownloadCommand::New),
                "pause-all" => self.commands.dispatch(DownloadCommand::PauseAll),
                "resume-all" => self.commands.dispatch(DownloadCommand::ResumeAll),
                "palette" => self.commands.dispatch(DownloadCommand::TogglePalette),
                "downloads" => self
                    .commands
                    .dispatch(DownloadCommand::GoTo(DownloadsView::Downloads)),
                "finished" => self
                    .commands
                    .dispatch(DownloadCommand::GoTo(DownloadsView::Finished)),
                "about" => self.commands.dispatch(DownloadCommand::ShowAbout),
                _ => {}
            }
        }
        // The palette lists the downloads; rebuild it only when it
        // changed, so the user's query and selection survive across frames.
        let items = palette_items(&self.downloads);
        if self.palette.items() != items.as_slice() {
            self.palette.set_items(items);
        }
        // The first frame moves the lifecycle from Starting to Running.
        self.lifecycle.start();
        // The window close goes through the lifecycle: a clean app closes
        // at once, a dirty one cancels the close and asks first. Once the
        // phase is Closed, later close requests are left alone so the
        // `ViewportCommand::Close` the dialog sends is not cancelled.
        if ui.ctx().input(|i| i.viewport().close_requested())
            && self.lifecycle.phase() != LifecyclePhase::Closed
        {
            match self.lifecycle.request_close() {
                CloseDecision::Close => {}
                CloseDecision::Confirm => {
                    self.show_close_confirm = true;
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
                CloseDecision::Ignore => {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }
        }
        // Persist the whole store as one string when downloads changed or
        // when the shell settings (theme/direction) changed.
        let settings_encoded = self.shell.settings.encode();
        if self.dirty || self.store.get("settings") != Some(settings_encoded.as_str()) {
            self.persist(frame);
        }
        // The lifecycle mirrors the app's dirty flag, so a close request
        // knows whether there is anything unsaved.
        if self.dirty {
            self.lifecycle.mark_dirty();
        } else {
            self.lifecycle.mark_clean();
        }

        let sections = Self::sections(self);
        // The shell selection and the router are the same navigation seen
        // from two sides: the section buttons change the selection, the
        // menu changes the route. Sync the route from the selection here
        // so the two never drift apart (About has no route, so the route
        // is left alone while it is selected).
        let selected_view = match self.shell.selected {
            1 => DownloadsView::Finished,
            _ => DownloadsView::Downloads,
        };
        if DownloadsView::from_path(self.router.current().path()) != selected_view {
            self.router.push(selected_view.path());
        }
        let Self {
            shell,
            router,
            commands,
            store,
            state,
            lifecycle,
            palette,
            show_palette,
            shortcuts: _,
            extensions,
            downloads,
            next_id,
            filter,
            search,
            queue_running,
            speed_limit_index,
            new_url,
            new_filename,
            show_add,
            show_clear,
            show_details,
            show_close_confirm,
            dirty,
            last_tick: _,
            toasts,
        } = self;
        Shell::new("Faseela Downloads", &sections)
            .subtitle("faseela-ui 0.18")
            .show(ui, shell, |ui, selected| match selected {
                0 => downloads_section(
                    ui,
                    DownloadsViewState {
                        commands: &mut *commands,
                        downloads: &mut *downloads,
                        filter: &mut *filter,
                        search: &mut *search,
                        queue_running: &mut *queue_running,
                        speed_limit_index: &mut *speed_limit_index,
                    },
                ),
                1 => finished_section(ui, commands, downloads),
                2 => about_section(ui, downloads.len(), lifecycle.phase()),
                _ => {
                    let Some(section) = sections.get(selected) else {
                        return;
                    };
                    let id = section.id;
                    let mut ctx = AppContext::new(
                        &mut *router,
                        &mut *commands,
                        &mut *toasts,
                        &mut *store,
                        &mut *state,
                    );
                    extensions.render(id, ui, &mut ctx);
                }
            });

        // Handle commands drained from view code, in dispatch order.
        // The command palette runs its selected id as a command, so it is
        // rendered (and dispatched) before the drain loop.
        if *show_palette {
            let response = palette.show(ui.ctx());
            if let Some(id) = response.selected {
                *show_palette = false;
                if let Some(rest) = id.strip_prefix("pause:") {
                    if let Ok(download_id) = rest.parse::<u64>() {
                        commands.dispatch(DownloadCommand::Pause(download_id));
                    }
                } else if let Some(rest) = id.strip_prefix("resume:") {
                    if let Ok(download_id) = rest.parse::<u64>() {
                        commands.dispatch(DownloadCommand::Resume(download_id));
                    }
                } else {
                    match id.as_str() {
                        "new" => commands.dispatch(DownloadCommand::New),
                        "pause-all" => commands.dispatch(DownloadCommand::PauseAll),
                        "resume-all" => commands.dispatch(DownloadCommand::ResumeAll),
                        "clear-finished" => commands.dispatch(DownloadCommand::ClearFinished),
                        "downloads" => {
                            commands.dispatch(DownloadCommand::GoTo(DownloadsView::Downloads))
                        }
                        "finished" => {
                            commands.dispatch(DownloadCommand::GoTo(DownloadsView::Finished))
                        }
                        _ => {}
                    }
                }
            }
            if response.dismissed {
                *show_palette = false;
            }
        }

        // Extensions get the first chance at each command.
        for command in commands.drain() {
            let mut ctx = AppContext::new(
                &mut *router,
                &mut *commands,
                &mut *toasts,
                &mut *store,
                &mut *state,
            );
            if extensions.handle_command(&command, &mut ctx) {
                continue;
            }
            match command {
                DownloadCommand::New => *show_add = true,
                DownloadCommand::Add => {
                    let url = new_url.trim().to_owned();
                    if !valid_url(&url) {
                        toasts.push(Toast::new(
                            ToastTone::Error,
                            "That URL is not valid — it must start with http:// or https://",
                        ));
                        continue;
                    }
                    let filename = new_filename.trim().to_owned();
                    {
                        let filename = if filename.is_empty() {
                            filename_from_url(&url)
                        } else {
                            filename
                        };
                        let id = *next_id;
                        *next_id += 1;
                        let size = simulated_size_bytes(&url);
                        downloads.push(Download::new(id, url, filename, size));
                        if downloads.len() > MAX_DOWNLOADS {
                            let excess = downloads.len() - MAX_DOWNLOADS;
                            downloads.drain(..excess);
                        }
                    }
                    *new_url = String::new();
                    *new_filename = String::new();
                    *show_add = false;
                    *dirty = true;
                    toasts.push(Toast::new(ToastTone::Info, "Download added to the queue"));
                }
                DownloadCommand::Pause(id) => {
                    if let Some(download) = downloads.iter_mut().find(|d| d.id == id)
                        && download.state == DownloadState::Downloading
                    {
                        download.state = DownloadState::Paused;
                        *dirty = true;
                    }
                }
                DownloadCommand::Resume(id) => {
                    if let Some(download) = downloads.iter_mut().find(|d| d.id == id)
                        && matches!(
                            download.state,
                            DownloadState::Paused | DownloadState::Cancelled
                        )
                    {
                        download.state = DownloadState::Queued;
                        *dirty = true;
                    }
                }
                DownloadCommand::Cancel(id) => {
                    if let Some(download) = downloads.iter_mut().find(|d| d.id == id)
                        && download.state != DownloadState::Completed
                    {
                        download.state = DownloadState::Cancelled;
                        *dirty = true;
                        toasts.push(Toast::new(ToastTone::Warning, "Download cancelled"));
                    }
                }
                DownloadCommand::Restart(id) => {
                    if let Some(download) = downloads.iter_mut().find(|d| d.id == id) {
                        download.downloaded_bytes = 0;
                        download.active_secs = 0.0;
                        download.state = DownloadState::Queued;
                        *dirty = true;
                    }
                }
                DownloadCommand::Delete(id) => {
                    if let Some(position) = downloads.iter().position(|d| d.id == id) {
                        downloads.remove(position);
                        *dirty = true;
                        toasts.push(Toast::new(ToastTone::Warning, "Download deleted"));
                    }
                }
                DownloadCommand::Details(id) => *show_details = Some(id),
                DownloadCommand::PauseAll => {
                    for download in downloads.iter_mut() {
                        if download.state == DownloadState::Downloading {
                            download.state = DownloadState::Paused;
                        }
                    }
                    *dirty = true;
                }
                DownloadCommand::ResumeAll => {
                    for download in downloads.iter_mut() {
                        if download.state == DownloadState::Paused {
                            download.state = DownloadState::Queued;
                        }
                    }
                    *dirty = true;
                }
                DownloadCommand::ToggleQueue => {
                    *queue_running = !*queue_running;
                    if !*queue_running {
                        for download in downloads.iter_mut() {
                            if download.state == DownloadState::Downloading {
                                download.state = DownloadState::Paused;
                            }
                        }
                    }
                    *dirty = true;
                }
                DownloadCommand::ClearFinished => *show_clear = true,
                DownloadCommand::GoTo(view) => {
                    router.push(view.path());
                    shell.select(view.section_index(), sections.len());
                }
                DownloadCommand::TogglePalette => {
                    *show_palette = !*show_palette;
                    if *show_palette {
                        palette.clear_query();
                    }
                }
                DownloadCommand::ShowAbout => {
                    toasts.push(Toast::new(
                        ToastTone::Info,
                        "Faseela Downloads 0.17 — built with faseela-ui",
                    ));
                }
            }
        }

        if *show_add {
            let derived_filename = filename_from_url(new_url);
            let response = Dialog::new("Add URL")
                .primary_label("Download")
                .show(ui.ctx(), |ui| {
                    let tokens = theme::active_tokens(ui.ctx());
                    ui.label(RichText::new("URL").color(tokens.text));
                    let url_response = TextField::new(new_url)
                        .hint("https://example.com/file.zip")
                        .id(Id::unique(URL_ID))
                        .show(ui);
                    if url_response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        commands.dispatch(DownloadCommand::Add);
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Filename (empty derives it from the URL)")
                            .color(tokens.text),
                    );
                    TextField::new(new_filename)
                        .hint(&derived_filename)
                        .id(Id::unique(FILENAME_ID))
                        .show(ui);
                });
            if response.confirmed {
                commands.dispatch(DownloadCommand::Add);
            } else if response.dismissed {
                *show_add = false;
            }
        }

        if *show_clear {
            let finished = downloads
                .iter()
                .filter(|d| {
                    d.state == DownloadState::Completed || d.state == DownloadState::Cancelled
                })
                .count();
            let response = Dialog::new("Clear finished downloads")
                .primary_label("Clear")
                .show(ui.ctx(), |ui| {
                    let tokens = theme::active_tokens(ui.ctx());
                    ui.label(
                        RichText::new(format!(
                            "Delete {finished} finished download{} from the list? The files are not affected.",
                            if finished == 1 { "" } else { "s" }
                        ))
                        .color(tokens.text),
                    );
                });
            if response.confirmed {
                downloads.retain(|d| {
                    d.state != DownloadState::Completed && d.state != DownloadState::Cancelled
                });
                *show_clear = false;
                *dirty = true;
                toasts.push(Toast::new(ToastTone::Warning, "Finished downloads cleared"));
            } else if response.dismissed {
                *show_clear = false;
            }
        }

        if let Some(id) = *show_details {
            if let Some(download) = downloads.iter().find(|d| d.id == id) {
                let filename = download.filename.clone();
                let url = download.url.clone();
                let state = download.state;
                let category = download.category;
                let size = format_bytes(download.size_bytes);
                let downloaded = format_bytes(download.downloaded_bytes);
                let progress = download.progress() * 100.0;
                let speed = if state == DownloadState::Downloading {
                    format_speed(download.speed_bps())
                } else {
                    "—".to_owned()
                };
                let eta = format_eta(download.eta_secs());
                let response =
                    Dialog::new("Download details")
                        .primary_label("Close")
                        .show(ui.ctx(), |ui| {
                            let tokens = theme::active_tokens(ui.ctx());
                            ui.label(RichText::new(format!("File: {filename}")).color(tokens.text));
                            ui.label(RichText::new(format!("URL: {url}")).color(tokens.text));
                            ui.label(
                                RichText::new(format!("State: {}", state.label()))
                                    .color(tokens.text),
                            );
                            ui.label(
                                RichText::new(format!("Category: {}", category.label()))
                                    .color(tokens.text),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "Size: {downloaded} of {size} ({progress:.0}%)"
                                ))
                                .color(tokens.text),
                            );
                            ui.label(
                                RichText::new(format!("Speed: {speed} · Time left: {eta}"))
                                    .color(tokens.text),
                            );
                        });
                if response.confirmed || response.dismissed {
                    *show_details = None;
                }
            } else {
                *show_details = None;
            }
        }

        if *show_close_confirm {
            let response = Dialog::new("Unsaved changes")
                .primary_label("Save and quit")
                .show(ui.ctx(), |ui| {
                    let tokens = theme::active_tokens(ui.ctx());
                    ui.label(
                        RichText::new("You have unsaved changes. Save them and quit?")
                            .color(tokens.text),
                    );
                });
            if response.confirmed {
                *show_close_confirm = false;
                lifecycle.confirm_close();
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            } else if response.dismissed {
                *show_close_confirm = false;
                lifecycle.cancel_close();
            }
        }

        toasts.show(ui.ctx());
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.store
            .set("downloads", encode_downloads(&self.downloads));
        self.store.set("settings", self.shell.settings.encode());
        self.store.set(
            "queue",
            if self.queue_running {
                "running"
            } else {
                "stopped"
            },
        );
        self.store
            .set("speed-limit", self.speed_limit_index.to_string());
        update_stats(&mut self.state, &self.downloads);
        storage.set_string(STORAGE_KEY, self.store.encode());
    }
}

/// The mutable view state `downloads_section` needs, grouped so the
/// section function takes one state argument instead of seven.
struct DownloadsViewState<'a> {
    commands: &'a mut CommandBus<DownloadCommand>,
    downloads: &'a mut Vec<Download>,
    filter: &'a mut DownloadFilter,
    search: &'a mut String,
    queue_running: &'a mut bool,
    speed_limit_index: &'a mut usize,
}

/// The palette's items: the download commands, then one Pause/Resume
/// entry per unfinished download. The item order is the palette's
/// tie-break order.
fn palette_items(downloads: &[Download]) -> Vec<PaletteItem> {
    let mut items = vec![
        PaletteItem::new("new", "Add URL…")
            .subtitle("Add a download")
            .keywords(["create", "download"]),
        PaletteItem::new("pause-all", "Pause all")
            .subtitle("Pause every active download")
            .keywords(["stop"]),
        PaletteItem::new("resume-all", "Resume all")
            .subtitle("Resume every paused download")
            .keywords(["start", "continue"]),
        PaletteItem::new("clear-finished", "Clear finished")
            .subtitle("Delete finished downloads from the list")
            .keywords(["remove", "delete"]),
        PaletteItem::new("downloads", "Downloads")
            .subtitle("Show the download list")
            .keywords(["list"]),
        PaletteItem::new("finished", "Finished")
            .subtitle("Show finished downloads")
            .keywords(["list", "done"]),
    ];
    for download in downloads {
        match download.state {
            DownloadState::Downloading => items.push(
                PaletteItem::new(
                    format!("pause:{}", download.id),
                    format!("Pause “{}”", download.filename),
                )
                .subtitle("Pause this download")
                .keywords(["stop"]),
            ),
            DownloadState::Paused | DownloadState::Cancelled => items.push(
                PaletteItem::new(
                    format!("resume:{}", download.id),
                    format!("Resume “{}”", download.filename),
                )
                .subtitle("Resume this download")
                .keywords(["start", "continue"]),
            ),
            _ => {}
        }
    }
    items
}

/// One download row: name and state, a progress bar, the numbers, and the
/// actions. The row is three lines so the list stays scannable at a
/// glance, like IDM's.
fn download_row(ui: &mut Ui, download: &Download, commands: &mut CommandBus<DownloadCommand>) {
    let tokens = theme::active_tokens(ui.ctx());
    // Line one: the file-type tile, the state icon, the filename, the
    // state and the category. The tile is a colored rounded square with
    // the category's icon, like a file manager's file icons.
    ui.horizontal(|ui| {
        let (tile_rect, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
        ui.painter().rect_filled(
            tile_rect,
            egui::CornerRadius::same(6),
            download.category.color(),
        );
        download
            .category
            .icon()
            .paint(ui.painter(), tile_rect.shrink(5.0), egui::Color32::WHITE);
        download.state.vector_icon().show(
            ui,
            16.0,
            match download.state {
                DownloadState::Completed => tokens.success,
                DownloadState::Cancelled => tokens.error,
                DownloadState::Paused => tokens.warning,
                _ => tokens.secondary,
            },
        );
        ui.label(
            RichText::new(&download.filename)
                .strong()
                .color(tokens.text),
        );
        Badge::new(
            download.state.label(),
            match download.state {
                DownloadState::Completed => BadgeTone::Success,
                DownloadState::Cancelled => BadgeTone::Error,
                DownloadState::Paused => BadgeTone::Warning,
                DownloadState::Downloading => BadgeTone::Primary,
                DownloadState::Queued => BadgeTone::Neutral,
            },
        )
        .show(ui);
        Badge::new(download.category.label(), BadgeTone::Neutral).show(ui);
    });
    // Line two: the progress bar. The bar carries no text of its own:
    // egui draws ProgressBar text in the on-accent color, so it is
    // invisible over the unfilled part at small percentages. The numbers
    // live in the muted line below instead.
    let progress = download.progress();
    ui.add(egui::ProgressBar::new(progress));
    // Line three: percent, size, speed, time left, and the actions.
    ui.horizontal(|ui| {
        let (speed, eta) = match download.state {
            DownloadState::Downloading => (
                format_speed(download.speed_bps()),
                format_eta(download.eta_secs()),
            ),
            _ => ("—".to_owned(), "—".to_owned()),
        };
        ui.label(
            RichText::new(format!(
                "{:.0}% — {} of {} · {speed} · {eta} left",
                progress * 100.0,
                format_bytes(download.downloaded_bytes),
                format_bytes(download.size_bytes)
            ))
            .color(tokens.muted_text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if Button::new("Delete")
                .variant(ButtonVariant::Destructive)
                .size(ControlSize::Small)
                .icon_vector(Icon::Trash)
                .id(Id::unique("downloads-delete").with(download.id))
                .show(ui)
                .clicked()
            {
                commands.dispatch(DownloadCommand::Delete(download.id));
            }
            if Button::new("Details")
                .variant(ButtonVariant::Outline)
                .size(ControlSize::Small)
                .icon_vector(Icon::Info)
                .id(Id::unique("downloads-details").with(download.id))
                .show(ui)
                .clicked()
            {
                commands.dispatch(DownloadCommand::Details(download.id));
            }
            match download.state {
                DownloadState::Downloading => {
                    if Button::new("Pause")
                        .variant(ButtonVariant::Primary)
                        .size(ControlSize::Small)
                        .icon_vector(Icon::Pause)
                        .id(Id::unique("downloads-pause").with(download.id))
                        .show(ui)
                        .clicked()
                    {
                        commands.dispatch(DownloadCommand::Pause(download.id));
                    }
                    if Button::new("Cancel")
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Small)
                        .icon_vector(Icon::Close)
                        .id(Id::unique("downloads-cancel").with(download.id))
                        .show(ui)
                        .clicked()
                    {
                        commands.dispatch(DownloadCommand::Cancel(download.id));
                    }
                }
                DownloadState::Paused => {
                    if Button::new("Resume")
                        .variant(ButtonVariant::Primary)
                        .size(ControlSize::Small)
                        .icon_vector(Icon::Play)
                        .id(Id::unique("downloads-resume").with(download.id))
                        .show(ui)
                        .clicked()
                    {
                        commands.dispatch(DownloadCommand::Resume(download.id));
                    }
                    if Button::new("Cancel")
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Small)
                        .icon_vector(Icon::Close)
                        .id(Id::unique("downloads-cancel").with(download.id))
                        .show(ui)
                        .clicked()
                    {
                        commands.dispatch(DownloadCommand::Cancel(download.id));
                    }
                }
                DownloadState::Queued => {
                    if Button::new("Cancel")
                        .variant(ButtonVariant::Ghost)
                        .size(ControlSize::Small)
                        .icon_vector(Icon::Close)
                        .id(Id::unique("downloads-cancel").with(download.id))
                        .show(ui)
                        .clicked()
                    {
                        commands.dispatch(DownloadCommand::Cancel(download.id));
                    }
                }
                DownloadState::Cancelled => {
                    if Button::new("Restart")
                        .variant(ButtonVariant::Primary)
                        .size(ControlSize::Small)
                        .icon_vector(Icon::Refresh)
                        .id(Id::unique("downloads-restart").with(download.id))
                        .show(ui)
                        .clicked()
                    {
                        commands.dispatch(DownloadCommand::Restart(download.id));
                    }
                }
                DownloadState::Completed => {}
            }
        });
    });
}

fn downloads_section(ui: &mut Ui, view: DownloadsViewState<'_>) {
    let DownloadsViewState {
        commands,
        downloads,
        filter,
        search,
        queue_running,
        speed_limit_index,
    } = view;

    // Toolbar row one: the queue actions.
    ui.horizontal(|ui| {
        if Button::new("Add URL…")
            .variant(ButtonVariant::Primary)
            .size(ControlSize::Small)
            .icon_vector(Icon::Plus)
            .id(Id::unique("downloads-add"))
            .show(ui)
            .clicked()
        {
            commands.dispatch(DownloadCommand::New);
        }
        if Button::new("Pause all")
            .variant(ButtonVariant::Outline)
            .size(ControlSize::Small)
            .icon_vector(Icon::Pause)
            .id(Id::unique("downloads-pause-all"))
            .show(ui)
            .clicked()
        {
            commands.dispatch(DownloadCommand::PauseAll);
        }
        if Button::new("Resume all")
            .variant(ButtonVariant::Outline)
            .size(ControlSize::Small)
            .icon_vector(Icon::Play)
            .id(Id::unique("downloads-resume-all"))
            .show(ui)
            .clicked()
        {
            commands.dispatch(DownloadCommand::ResumeAll);
        }
        if Button::new(if *queue_running {
            "Stop queue"
        } else {
            "Start queue"
        })
        .variant(if *queue_running {
            ButtonVariant::Ghost
        } else {
            ButtonVariant::Primary
        })
        .selected(*queue_running)
        .icon_vector(if *queue_running {
            Icon::Pause
        } else {
            Icon::Play
        })
        .size(ControlSize::Small)
        .id(Id::unique("downloads-queue"))
        .show(ui)
        .clicked()
        {
            commands.dispatch(DownloadCommand::ToggleQueue);
        }
    });
    ui.add_space(8.0);

    // Toolbar row two: search and the speed limit.
    ui.horizontal(|ui| {
        faseela_ui::forms::SearchField::new(search)
            .label("Filter downloads")
            .hint("Try “faseela”")
            .width((ui.available_width() - 170.0).max(100.0))
            .id(Id::unique("downloads-search"))
            .show(ui);
        let mut limit = *speed_limit_index;
        Select::new(
            "Speed limit",
            &[
                SPEED_LIMITS[0].0,
                SPEED_LIMITS[1].0,
                SPEED_LIMITS[2].0,
                SPEED_LIMITS[3].0,
            ],
            &mut limit,
        )
        .id(Id::unique("downloads-speed-limit"))
        .width(140.0)
        .show(ui);
        *speed_limit_index = limit;
    });
    ui.add_space(8.0);

    // Category filter tabs. They wrap, so all nine fit in the narrow
    // content column.
    ui.horizontal_wrapped(|ui| {
        for tab in FILTERS {
            let selected = *filter == tab;
            if Button::new(tab.label())
                .variant(if selected {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                })
                .selected(selected)
                .icon_vector(tab.icon())
                .size(ControlSize::Small)
                .id(Id::unique("downloads-filter").with(tab.label()))
                .show(ui)
                .clicked()
            {
                *filter = tab;
            }
        }
    });
    ui.add_space(8.0);

    let query = search.to_lowercase();
    let visible: Vec<&Download> = downloads
        .iter()
        .filter(|d| {
            filter.matches(d)
                && (query.is_empty()
                    || d.filename.to_lowercase().contains(&query)
                    || d.url.to_lowercase().contains(&query))
        })
        .collect();
    if visible.is_empty() {
        EmptyState::new("Nothing here")
            .description("Add a download with the button above, or try another filter.")
            .show(ui);
        return;
    }

    // The list takes the remaining height minus the status bar below it:
    // without the reserve, the ScrollArea pushes the status bar out of
    // the window.
    egui::ScrollArea::vertical()
        .id_salt("downloads-list")
        .auto_shrink([false, false])
        .max_height((ui.available_height() - 48.0).max(80.0))
        .show(ui, |ui| {
            for download in visible {
                download_row(ui, download, commands);
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
            }
        });

    // Status bar: the totals for the whole list.
    ui.add_space(8.0);
    let active = downloads
        .iter()
        .filter(|d| d.state == DownloadState::Downloading)
        .count();
    let total_speed: f64 = downloads
        .iter()
        .filter(|d| d.state == DownloadState::Downloading)
        .map(|d| d.speed_bps())
        .sum();
    let queued = downloads
        .iter()
        .filter(|d| d.state == DownloadState::Queued)
        .count();
    let tokens = theme::active_tokens(ui.ctx());
    ui.label(
        RichText::new(format!(
            "{} active · {} queued · {} total",
            active,
            queued,
            format_speed(total_speed)
        ))
        .color(tokens.muted_text),
    );
}

fn finished_section(
    ui: &mut Ui,
    commands: &mut CommandBus<DownloadCommand>,
    downloads: &[Download],
) {
    let finished: Vec<&Download> = downloads
        .iter()
        .filter(|d| d.state == DownloadState::Completed)
        .collect();
    if finished.is_empty() {
        EmptyState::new("Nothing finished yet")
            .description("Completed downloads show up here.")
            .show(ui);
        return;
    }
    ui.horizontal(|ui| {
        if Button::new("Clear finished")
            .variant(ButtonVariant::Outline)
            .size(ControlSize::Small)
            .icon_vector(Icon::Trash)
            .id(Id::unique("downloads-clear-finished"))
            .show(ui)
            .clicked()
        {
            commands.dispatch(DownloadCommand::ClearFinished);
        }
    });
    ui.add_space(8.0);
    egui::ScrollArea::vertical()
        .id_salt("downloads-finished")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for download in finished {
                download_row(ui, download, commands);
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
            }
        });
}

fn about_section(ui: &mut Ui, download_count: usize, phase: LifecyclePhase) {
    let tokens = theme::active_tokens(ui.ctx());
    Card::new().show(ui, |ui| {
        SectionHeader::new("About Faseela Downloads")
            .caption("A demo application, not a demo gallery.")
            .show(ui);
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!(
                "You have {download_count} download{}. Downloads persist in app storage between runs.",
                if download_count == 1 { "" } else { "s" }
            ))
            .color(tokens.text),
        );
        ui.add_space(8.0);
        ui.label(RichText::new(format!("Lifecycle phase: {phase:?}")).color(tokens.text));
        ui.add_space(8.0);
        ui.label(RichText::new("Shortcuts: Ctrl+N adds a download, Ctrl+K (Cmd+K on macOS) opens the command palette. The engine is simulated: downloads advance by a deterministic speed, so the queue, categories, and statistics behave like a real manager without touching the network.").color(tokens.text));
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!(
                "Built with faseela-ui 0.18 — Shell, Dialog, Toasts, Router, CommandBus, \
                Store, extensions, lifecycle, command palette, shortcuts, menus, forms, and theme. \
                Active preset: {}. Direction: {}.",
                theme::active_preset(ui.ctx()).label(),
                if direction::is_rtl(ui) { "RTL" } else { "LTR" }
            ))
            .color(tokens.muted_text),
        );
    });
}

/// Encode downloads as tab-separated lines with backslash escapes.
///
/// One download per line: `id<TAB>escaped url<TAB>escaped filename<TAB>
/// size<TAB>downloaded<TAB>state<TAB>category<TAB>base speed<TAB>active
/// seconds`. The base speed is stored as whole bytes per second.
pub fn encode_downloads(downloads: &[Download]) -> String {
    downloads
        .iter()
        .map(|d| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                d.id,
                escape(&d.url),
                escape(&d.filename),
                d.size_bytes,
                d.downloaded_bytes,
                d.state.code(),
                d.category.code(),
                d.base_speed_bps as u64,
                d.active_secs as u64,
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Decode downloads produced by [`encode_downloads`]; malformed lines are
/// skipped. A completed download decodes back as completed, and a
/// downloading one comes back queued so it restarts cleanly.
pub fn decode_downloads(encoded: &str) -> Vec<Download> {
    encoded
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let id: u64 = parts.next()?.parse().ok()?;
            let url = unescape(parts.next()?);
            let filename = unescape(parts.next()?);
            let size_bytes: u64 = parts.next()?.parse().ok()?;
            let downloaded_bytes: u64 = parts.next()?.parse().ok()?;
            let state = DownloadState::from_code(parts.next()?);
            let category = Category::from_code(parts.next()?);
            let base_speed_bps: u64 = parts.next()?.parse().ok()?;
            let active_secs: u64 = parts.next()?.parse().ok()?;
            let state = if state == DownloadState::Downloading {
                DownloadState::Queued
            } else {
                state
            };
            Some(Download {
                id,
                url,
                filename,
                size_bytes: size_bytes.max(1),
                downloaded_bytes: downloaded_bytes.min(size_bytes.max(1)),
                state,
                category,
                base_speed_bps: base_speed_bps.max(1) as f64,
                active_secs: active_secs as f32,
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
    fn engine_advances_and_completes() {
        let mut downloads = vec![Download::new(
            1,
            "https://x/y.zip".into(),
            "y.zip".into(),
            1_000_000,
        )];
        downloads[0].base_speed_bps = 1_000_000.0;
        tick(&mut downloads, 0.5, true, None);
        // The wobble keeps the speed between 70% and 100% of base.
        assert!(downloads[0].downloaded_bytes >= 350_000);
        assert!(downloads[0].downloaded_bytes <= 500_000);
        assert_eq!(downloads[0].state, DownloadState::Downloading);
        tick(&mut downloads, 1.0, true, None);
        assert_eq!(downloads[0].state, DownloadState::Completed);
        assert_eq!(downloads[0].downloaded_bytes, 1_000_000);
    }

    #[test]
    fn engine_starts_queued_when_a_slot_frees() {
        let mut downloads = vec![
            Download::new(1, "https://x/a.zip".into(), "a.zip".into(), 1_000_000),
            Download::new(2, "https://x/b.zip".into(), "b.zip".into(), 1_000_000),
            Download::new(3, "https://x/c.zip".into(), "c.zip".into(), 1_000_000),
        ];
        for download in &mut downloads {
            download.base_speed_bps = 10_000_000.0;
        }
        tick(&mut downloads, 0.1, true, None);
        assert_eq!(downloads[0].state, DownloadState::Downloading);
        assert_eq!(downloads[1].state, DownloadState::Downloading);
        assert_eq!(downloads[2].state, DownloadState::Queued);
        // Finishing the first two frees both slots for the third — on
        // the next tick, when the promotion step runs again.
        tick(&mut downloads, 1.0, true, None);
        assert_eq!(downloads[0].state, DownloadState::Completed);
        assert_eq!(downloads[1].state, DownloadState::Completed);
        assert_eq!(downloads[2].state, DownloadState::Queued);
        tick(&mut downloads, 0.1, true, None);
        assert_eq!(downloads[2].state, DownloadState::Downloading);
    }

    #[test]
    fn engine_paused_downloads_do_not_advance() {
        let mut downloads = vec![Download::new(
            1,
            "https://x/y.zip".into(),
            "y.zip".into(),
            1_000_000,
        )];
        downloads[0].state = DownloadState::Paused;
        tick(&mut downloads, 5.0, true, None);
        assert_eq!(downloads[0].downloaded_bytes, 0);
        assert_eq!(downloads[0].state, DownloadState::Paused);
        // A stopped queue starts nothing.
        downloads[0].state = DownloadState::Queued;
        tick(&mut downloads, 5.0, false, None);
        assert_eq!(downloads[0].state, DownloadState::Queued);
    }

    #[test]
    fn engine_speed_limit_is_shared() {
        let mut downloads = vec![
            Download::new(1, "https://x/a.zip".into(), "a.zip".into(), 10_000_000),
            Download::new(2, "https://x/b.zip".into(), "b.zip".into(), 10_000_000),
        ];
        for download in &mut downloads {
            download.base_speed_bps = 10_000_000.0;
        }
        tick(&mut downloads, 1.0, true, Some(1_000_000.0));
        // 1 MB/s split two ways: each advances ~500 KB, never more.
        for download in &downloads {
            assert!(download.downloaded_bytes <= 500_000);
            assert!(download.downloaded_bytes >= 400_000);
        }
    }

    #[test]
    fn category_follows_the_extension() {
        assert_eq!(Category::from_filename("movie.mp4"), Category::Video);
        assert_eq!(Category::from_filename("song.FLAC"), Category::Music);
        assert_eq!(Category::from_filename("manual.pdf"), Category::Documents);
        assert_eq!(Category::from_filename("setup.exe"), Category::Programs);
        assert_eq!(
            Category::from_filename("archive.tar.gz"),
            Category::Compressed
        );
        assert_eq!(Category::from_filename("notes"), Category::General);
    }

    #[test]
    fn filename_and_url_helpers() {
        assert_eq!(
            filename_from_url("https://example.com/files/my%20file.zip?x=1#frag"),
            "my file.zip"
        );
        assert_eq!(filename_from_url("https://example.com/"), "download");
        assert!(valid_url("https://example.com/a.zip"));
        assert!(!valid_url("ftp://example.com/a.zip"));
        assert!(!valid_url("https://"));
        // The same URL always simulates the same size.
        assert_eq!(
            simulated_size_bytes("https://example.com/a.zip"),
            simulated_size_bytes("https://example.com/a.zip")
        );
    }

    #[test]
    fn downloads_codec_round_trips() {
        let mut downloads = starter_downloads();
        downloads[0].filename = "we\tird\nname.zip".to_owned();
        // A downloading download decodes back as queued, so the expected
        // value adjusts that one state.
        let mut expected = downloads.clone();
        expected[0].state = DownloadState::Queued;
        assert_eq!(decode_downloads(&encode_downloads(&downloads)), expected);
        assert!(decode_downloads("").is_empty());
        // Malformed lines are skipped.
        assert_eq!(decode_downloads("no-tabs-here\n"), Vec::<Download>::new());
    }

    #[test]
    fn formatters_render() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(1_500_000), "1.4 MB");
        assert_eq!(format_speed(2_500_000.0), "2.4 MB/s");
        assert_eq!(format_eta(Some(95.0)), "1:35");
        assert_eq!(format_eta(Some(3725.0)), "1:02:05");
        assert_eq!(format_eta(None), "—");
    }
}
