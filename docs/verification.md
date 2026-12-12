# Verification, audit, and maintenance notes

## Starting point

The implementation audit started at `c00a7d4066733cd0467128ae7a97c4b75f072963` on `main`. `origin/main`
was fetched before creating `feat/library-quality-completion`; it still pointed to that revision.
Merged PRs #1–#4 supplied the initial Unicode display work, layout algorithms, resize handles and
themed component set. Baseline `fmt`, all 104 library tests, all 11 showcase tests, and Clippy passed.
The original checks did not catch the compact-row geometry bug, duplicate label-derived option IDs,
stale checked state in the activation frame, omitted `changed()` responses, button selection contrast,
incorrect badge galley foreground, or the Arabic font installer replacing application fonts.

## Architecture and preserved boundaries

Private implementations now follow the public component responsibilities. The showcase has a small
platform entry point, `app` owns its state/frame orchestration, `shell.rs` owns responsive chrome,
`navigation.rs` owns section metadata, and each `app/demos/*.rs` owns one demo. Helpers and demo code
stay in the example crate. The library has no global app state,
window controller or application lifecycle API. The 0.2.0 `app` module adds only
presentation for those concerns: a responsive shell, a two-field settings value with a plain-text
encoding, confirmation dialogs, and toast notifications. The 0.3.0 `router` module adds
navigation (normalized paths, `:param` matching, back/forward history) without any of those
concerns. The 0.4.0 `commands`, `store`, `context`, and `extensions` modules add
the application frame: a FIFO command queue drained once per frame, a typed
key/value store with a plain-text encoding, one borrowed context handle over
the shared pieces, and an extension registry (sidebar sections, command
handling, rendering, lifecycle). The 0.5.0 `state` module adds app-wide
shared state (one typed value per type, with a version counter), and the
context handle now also carries it. The 0.6.0 `dock` module adds dockable
panels (a split tree of tabbed leaves, draggable dividers, and a one-string
layout encoding); the notes example keeps its list/editor split in a dock
and restores it from the store. The 0.7.0 `lifecycle` module adds the
application lifecycle (starting/running/closing/closed phases with an
unsaved-changes gate on close); the notes example wires its window close
through it. The 0.8.0 `palette` module adds the command palette (fuzzy
search over the application's commands with keyboard navigation, opened
with Ctrl+K); selecting an item returns its id, and the notes example
dispatches it as a `NoteCommand`. The 0.9.0 `shortcuts` module adds the
keyboard-shortcut registry (`ShortcutRegistry`, `parse_shortcut`,
`format_shortcut`): bindings from shortcuts to commands on the bus, polled
once per frame, with the most-specific binding checked first and
text-editing shortcuts skipped while a field has focus. The notes example
binds Ctrl+S/Ctrl+N/Ctrl+K through it, and the showcase lists its bindings
in a feedback card. The 0.10.0 `menus` module adds the menu bar
(`MenuBar`, `Menu`, `MenuEntry`, `MenuItem`): menus described as data
(items, separators, submenus) rendered on egui's own menu bar in a top
panel, returning the clicked item's id for the application to dispatch as
a command; shortcuts shown next to labels come from `format_shortcut`.
The notes example renders a File / View / Help bar and the showcase a
Demo / View bar, each listing its menus in a feedback card.
Applications still own routes' meaning,
command types, and where the store's encoding is persisted; the notes example
shows one minimal wiring with `eframe` storage, including a Statistics
extension that reads its numbers from the shared state. Existing
`faseela_ui::buttons`, `forms`, `navigation`, `theme`, and `widgets` public paths are kept through
their module re-exports.

| Module | Responsibility |
| --- | --- |
| `buttons/{text,icon,style}.rs` | Text/icon interaction, visuals, sizing and shared variant state. |
| `forms/{text,toggles,selection,options,common}.rs` | egui input/combo adapters, caller-owned selection, toggle controls and common option paint/semantics. |
| `navigation/{group,segmented,breadcrumb}.rs` | Independent composable navigation controls; no route ownership. |
| `widgets/{surface,badge,feedback,toolbar}.rs` | Surfaces, semantic badges, progress/status feedback and responsive command presentation. |
| `theme/{presets,tokens,color,fonts}.rs` | Built-in themes, semantic API, contrast/interpolation and additive embedded fonts. |
| `layout/{geometry,resize,toolbar}.rs` | Stateless geometry/fitting and a delta-returning divider. |
| `app/{settings,shell}.rs` | Application settings value with text encoding, and the responsive sidebar/mobile shell with theme/direction controls. |
| `router.rs` | Normalized routes with `:param` matching and a back/forward history stack. No query strings, guards, or storage. |
| `commands.rs` | FIFO queue of the application's commands; view code dispatches, the application drains once per frame. |
| `store.rs` | Typed key/value storage with a deterministic plain-text encoding for persistence and extension sharing. |
| `shortcuts.rs` | Keyboard shortcuts: a binding table from shortcuts to commands on the bus, polled once per frame; `parse_shortcut`/`format_shortcut` for shortcut text. Built on egui's own `KeyboardShortcut`. |
| `menus.rs` | Menu bar: menus described as data (items, separators, submenus), rendered on egui's own menu bar in a top panel; clicking an item returns its id for the application to dispatch. Built on egui's `menu::MenuBar` and `menu_button`. |
| `palette.rs` | Command palette: fuzzy-searched commands with keyboard navigation (Ctrl+K), rendered as a centered window; selecting an item returns its id for the application to run. |
| `lifecycle.rs` | Application lifecycle: starting/running/closing/closed phases with an unsaved-changes gate on close. |
| `dock.rs` | Dockable panels: a split tree of tabbed leaves with split/close/move/select, draggable dividers, and a one-string layout encoding. |
| `state.rs` | App-wide shared state: one typed value per type, with a version counter for change detection. |
| `context.rs` | One borrowed handle over router, command bus, toasts, store, and state, handed to extensions. |
| `extensions.rs` | Extension trait (sections, lifecycle, command handling, rendering) and the registry that aggregates them. |
| `dialogs.rs` | Centered confirmation/message window returning a per-frame response; the caller owns visibility. |
| `toasts.rs` | Capped toast queue with expiry, repaint scheduling, and dismissal. |
| `prelude.rs` | Re-exports of the most commonly used types. |
| `app/demos/*.rs` | One public-API showcase section per module. |
| `examples/notes` | A complete notes application built only from public APIs, with `eframe` storage persistence, a command bus, a shared store, and a Statistics extension. |

No new runtime crate dependency was added. The Arabic editing/display boundary is deliberately not
misrepresented; see [Arabic support](arabic-support.md) for upstream feasibility and migration gates.

## Correctness audit implemented

- Default checkbox/switch/radio IDs no longer depend on a translated label. Radio groups preserve an
  out-of-range caller index when disabled or empty, and clamp it only when a nonempty enabled group
  is actually shown. Selection responses report `changed()`; radio/segment navigation consumes keys.
- `support_text` links visible helper/error nodes using AccessKit relationships. Invalid state reaches
  toggle, radio group, combo and text input controls. Checkboxes/switches publish updated values in
  their activation frame. Tabs publish `selected`, icon buttons preserve disabled selection, and the
  segmented group uses its visible accessible name.
- Select text truncates within its available width, emits changed response on selection, and shows a
  visible error border. Button, text field, search field and select allocations are bounded in tiny
  parents. Painter clipping and direction-aware row composition stay local to the components.
- Button/breadcrumb rows no longer expand to the full available parent height. Repeated item identity
  is independent of display labels, and toolbar overflow identity is scoped to its explicit ID.
- egui selected-text foreground uses `on_primary`, not the focus-ring token. Badge shaping and painting
  use the same semantic foreground. Progress grows from the RTL reading start; insets and item counts
  are bounded before geometry/allocation.
- `install_fonts` uses egui 0.37 `Context::add_font` to install the IBM Plex Sans / IBM Plex Sans
  Arabic default stack (Regular and SemiBold) ahead of application fonts, with Noto Sans Arabic and
  DejaVu Sans as broad fallbacks, and skips duplicate insertions in the same egui pass. Bundled IBM
  Plex OFL, Noto OFL, DejaVu, upstream Craft, project MIT/Apache notices are included in the
  package/showcase output.
- The demo's size/icon/tooltip actions report application state; disabled-control and tooltip copy no
  longer overclaim focus/keyboard access. Mobile Escape closes section disclosure and returns focus.
- Browser screenshots caught and fixed the original navigation row expanding in tall showcase cards.
  All showcase sections are tested at seven target sizes across four presets and both directions.

## Evidence, limits, and manual follow-up

Automated evidence in this checkout:

- 193 library unit tests, 13 public-API interaction/accessibility/Unicode integration tests, 31
  rustdoc examples, 3 notes-example tests, 4 tasks-example tests, 6 terminal-example tests,
  8 downloads-example tests, and 14 showcase tests (272 total).
- Automated interaction events cover pointer and keyboard behavior, AccessKit node state, popup
  selection/dismissal, clipboard text and IME commit in egui's test harness. This does not assert
  native window-system focus behavior or native screen-reader announcements.
- The 560-case showcase geometry matrix checks all seven viewports × ten sections × four built-in
  themes × LTR/RTL for bounds, drawing and clipping. Headless Chrome production checks assert actual
  canvas CSS/intrinsic dimensions, page scroll width and absence of JS/WASM exceptions. A 560-image
  screenshot matrix is available for visual review; screenshots are not cross-driver pixel baselines.
- Contrast checks cover the published semantic token pairs and custom-widget paint tests. They are
  not certification of all app combinations, contrast during animation, images, or arbitrary custom
  paint. Disabled contrast and small type need visual/system settings review in consuming apps.

Not verified in this environment: physical native desktop/browser accessibility adapters, NVDA,
VoiceOver, Orca, TalkBack, touch hardware, Android/iOS, unusual IMEs, actual multi-monitor DPI,
Windows/macOS integration. eframe 0.37 web does not publish per-widget AccessKit nodes; this project
does not claim browser screen-reader parity. The public `text::display_text` remains a short-label
workaround, not paragraph BiDi, exact wrapped mixed-script layout, selection/caret, search or editing.

## Reproduce checks

From the repository root:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo check -p faseela-ui-showcase --locked
cargo check -p faseela-ui-showcase --locked --target wasm32-unknown-unknown
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo package -p faseela-ui --locked
cargo +1.95.0 check --workspace --all-targets --locked
(cd examples/showcase && trunk build --release --locked)
node tools/browser-smoke.mjs
FASEELA_BROWSER_MATRIX=1 node tools/browser-smoke.mjs
```

The smoke tool needs Node.js 24+ and Chrome/Chromium (`CHROME=/path/to/chrome` overrides the binary).
Screenshots and a geometry/console `results.json` go to `target/browser-smoke` by default, which is
ignored by git. Set an output path as the first script argument to retain captures elsewhere. In CI,
the basic browser captures are uploaded as an artifact; run IDs are available from Actions after the
branch is pushed.

## Changes and compatibility

Version `0.18.0` adds a built-in vector icon set (`faseela_ui::icons::Icon`, 33 icons painted
with egui shapes — no assets, no new dependency), `Button::icon_vector`, and vector icons on
`ShellSection`; the four example apps now use them everywhere their emoji glyphs were, with
colored file-type tiles and status badges in the downloads rows, so the apps look like real
applications instead of button-and-text demos. **Breaking:** `ShellSection::icon` now takes an
`Icon` instead of a text glyph. The showcase has a new Icons card with the whole set. No other
breaking change.

Version `0.17.0` adds a fourth complete example application,
`examples/downloads`: a download manager in the style of Internet
Download Manager, with a simulated engine (a queue with two
simultaneous downloads, pause/resume/cancel/restart, a global speed
limit, categories derived from file extensions), Downloads / Finished
views via the Router, a Statistics extension reading live numbers from
AppState, and the same Store persistence, palette, shortcuts (Ctrl+N
adds a download), menus, dialogs, toasts, and lifecycle close gate as
the other apps. The engine is simulated, not a network client, so it
runs identically natively and in the browser. No breaking change.

Version `0.16.0` adds a third complete example application,
`examples/terminal`: a simulated terminal with its own command
interpreter (`help`, `echo`, `clear`, `history`, `theme`, `whoami`,
`about`, `version`), arrow-key history, Terminal / History views via
the Router, a Session extension reading live statistics from AppState,
and the same Store persistence, palette, shortcuts (Ctrl+L clears the
screen), menus, dialogs, toasts, and lifecycle close gate as the other
apps. The interpreter is pure and unit-tested; it is simulated, not a
PTY, so it runs identically natively and in the browser. No breaking
change.

Version `0.15.0` fixes the Shell sidebar footer: the theme Select and
the direction Switch overlapped, because both widgets render in a
vertical child Ui and a vertical child inside a bottom-up parent is
placed at the top instead of stacking from the bottom (egui 0.37).
The footer is now a plain top-down stack directly under the section
buttons, with a regression test that renders the Shell and asserts the
"Theme", "Light", and "Right to left" texts do not overlap. No
breaking change.

Version `0.14.0` adds a second complete example application,
`examples/tasks`: a to-do list with All / Today / Done views driven by
the router, priorities, due-today flags, search, a Progress extension,
and the same Store persistence, command palette, shortcuts, menus,
dialogs, toasts, and lifecycle wiring as the notes app. No breaking
change.

Version `0.13.0` makes `Light` the default preset, so applications open
on the light platform look first; `FaseelaDark` stays available as index
0 and through `ThemePreset::FaseelaDark`, and stored settings keep their
meaning (`theme=0` still loads `FaseelaDark`). The showcase and the
notes example now start from `ThemePreset::default()` instead of a
hardcoded dark preset. No breaking change.

Version `0.12.0` reworks the default themes to look like a normal Windows /
macOS app: `FaseelaDark` is now neutral dark grays (`#202020` page) with a
standard light-blue accent, and `Light` is a light-gray page with white
cards and a standard Windows-blue accent. No brand color fills the window
anymore; the brand colors stay available in `palette` for applications
that want the branded look. `Midnight` and `Forest` are unchanged. All
presets still pass the crate's WCAG AA contrast tests. No breaking change.

Version `0.11.0` reworks all four theme presets: every preset now builds on
a desaturated near-neutral base tinted with its hue, with the brand colors
(lapis, gold, cream) kept for actions, selection, and focus instead of
full-surface fills. `FaseelaDark` moves from a saturated lapis window to a
near-black navy base with cool-white text; `Light` moves from a saturated
cream page to a barely warm off-white with white surfaces. The `palette`
brand constants are unchanged, and all presets still pass the crate's WCAG
AA contrast tests. The showcase footer now shows the real crate version
instead of a hardcoded `0.1`, and `FASEELA_THEME` (preset index or name)
selects its starting theme for previews. No breaking change.

Version `0.10.0` adds the `menus` module (`MenuBar`, `Menu`,
`MenuEntry`, `MenuItem`) and re-exports it from the `prelude`; the notes
example renders a File / View / Help bar in a top panel (File: New,
Save, Delete disabled without a selection; View: All notes, Command
palette; Help: About as a toast) and the showcase a Demo / View bar,
each dispatching clicks as commands through the existing drain loop, and
the showcase gains a menus card. No breaking change.

Version `0.9.0` adds the `shortcuts` module (`ShortcutRegistry`,
`Shortcut`, `parse_shortcut`, `format_shortcut`) and re-exports it from
the `prelude`; the notes example binds Ctrl+S/Ctrl+N/Ctrl+K through the
registry (Ctrl+K is now a `NoteCommand::TogglePalette` instead of a
one-off handler), and the showcase gains a shortcuts card. No breaking
change.

Version `0.8.0` adds the `palette` module (`CommandPalette`,
`PaletteItem`, `PaletteResponse`, `fuzzy_score`) and re-exports it from
the `prelude`; the notes example opens it with Ctrl+K (or the "Commands
⌘K" button) and dispatches the selected id as a `NoteCommand`, and the
showcase gains a palette card. No breaking change.

Version `0.7.0` adds the `lifecycle` module (`Lifecycle`,
`LifecyclePhase`, `CloseDecision`) and re-exports it from the `prelude`;
the notes example wires its window close through it (dirty close shows a
"Save and quit" dialog) and the showcase gains a lifecycle card. No
breaking change.

Version `0.6.0` adds the `dock` module (`DockState`, `DockSide`) and
re-exports them from the `prelude`; the notes example keeps its list/editor
split in a dock (persisted under the `dock` store key) and the showcase
gains a docking card. No breaking change.

Version `0.5.0` adds the `state` module (`AppState`) and re-exports it from
the `prelude`; the notes example keeps its statistics in the state and its
Statistics extension reads them from there, and the showcase gains an
app-state card. One breaking change, pre-1.0 and within a version of the
API's introduction: `AppContext::new` takes a fifth argument, the shared
`AppState`, so the context now covers router, bus, toasts, store, and state.

Version `0.4.0` adds the `commands` (`CommandBus`), `store` (`Store`),
`context` (`AppContext`), and `extensions` (`Extension`,
`ExtensionRegistry`) modules, re-exports them from the `prelude`, wires the
notes example through the command bus and the shared store (with a
Statistics extension), and adds a command-bus card to the showcase; all new
APIs are additive and no existing public signature or module path changes.
The notes example now persists under storage key `faseela-notes-v2`, since
the stored value changed from the raw notes codec to the store encoding.

Version `0.3.0` adds the `router` module (`Route`, `Router`) and re-exports
both from the `prelude`; all new APIs are additive and no existing public
signature or module path changes.

Version `0.2.0` adds the `app`, `dialogs`, `toasts`, and `prelude` modules; all
new APIs are additive and no existing public signature or module path changes.
Two visible changes are intentional:

- `ThemePreset::FaseelaDark` and `ThemePreset::Light` now use the Faseela brand
  palette (lapis `#0F196C`, gold `#EBC156`, cream `#F4EBD3`) instead of the old
  green palette, matching the distro's Faseela-Dark/Light GTK themes. The old
  green palette lives on in the `Forest` preset. All presets still pass the
  crate's WCAG AA contrast tests.
- `ThemePreset` gains `index()` and `next()` for settings storage and theme
  cycling; `ThemeTokens` layout and its preexisting migration note are
  unchanged.

Index-based IDs continue to mean position; apps needing identity across
reordering provide their own stable namespace/scope. The crate is pre-1.0,
and future breaking changes require release notes before 1.0.

## Remaining work

1. Wait for or integrate a published egui/epaint release that includes the complete bidi layout,
   caret, selection and grapheme editing upstream efforts; then reevaluate `display_text`.
2. Run manual native/browser screen-reader and touch testing on supported platforms; record backend
   and browser versions.
3. Promote a selected subset of the visual capture matrix to reviewed per-platform golden baselines
   only after choosing stable fonts, GPU/browser and updating policy.
4. Remove pre-1.0 `ThemeTokens` struct-literal migration burden only through an explicitly versioned
   public API change.
