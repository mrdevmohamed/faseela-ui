# Upstream attribution and extraction notes

Candidate upstream: [storytold/craft-libs](https://github.com/storytold/craft-libs), particularly
`crates/ui`.

The upstream project declares dual licensing under MIT OR Apache-2.0. Its original license texts and
copyright notices must be retained for any files copied or adapted from it. A modified upstream file
must carry a prominent notice that it has been changed. Copyright notices in the repository root
apply to the combined work; the upstream MIT OR Apache-2.0 terms also apply to adapted source.

This repository is not a fork and does not imply endorsement by the Craft/ArtCraft contributors. The
Faseela-owned code and branding are separate.

## Porting policy

1. Inspect the source file and all transitive local dependencies before copying it.
2. Prefer small reusable UI modules over importing Craft application-specific code.
3. Replace workspace-only dependencies with published crates or Faseela-owned equivalents.
4. Keep original attribution in derived files.
5. Add a compileable example and tests for every imported subsystem.
6. Do not import application state, command registries, docking trees, or persistence models.

## Ported components

- `crates/faseela-ui/src/buttons/icon.rs` adapts the icon-button interaction and accessibility model from
  [storytold/craft-libs](https://github.com/storytold/craft-libs/tree/main/crates/ui/src/buttons).
  The upstream component is distributed under MIT OR Apache-2.0. The port keeps application assets,
  styling values, selection state, and command handling owned by Faseela applications. The source
  file documents the upstream project; ongoing changes are maintained here. The text `Button`,
  `ButtonVariant`, and `ControlSize` additions in the same module are Faseela-owned work built on
  egui's public interaction APIs.

- `crates/faseela-ui/src/icons.rs` adapts Craft's embedded SVG icon catalog. Faseela apps supply their
  own SVG assets and install egui's SVG loader; this crate only prepares and shares trusted embedded
  bytes.

- `crates/faseela-ui/src/tabs.rs` adapts Craft's pure tab-width fitting algorithms. It intentionally
  excludes tab painting, drag interactions, dialog behavior, and application-owned overflow menus so
  the layout logic remains independent. The module also contains a caller-painted, accessible `Tab`
  interaction primitive that omits Craft's dialog tab style and application-specific docking/drag
  policy.

- `crates/faseela-ui/src/direction.rs` is a Faseela-owned implementation of reading-direction
  primitives informed by Craft's `direction` module. It does not import `craft-i18n` or Craft's egui
  fork. Applications resolve a language preference and explicitly apply the resulting direction to
  their egui context.

## Layout algorithms

- `crates/faseela-ui/src/layout/geometry.rs` adapts the stateless split-rectangle geometry from Craft
  UI's `crates/ui/src/layout/geometry.rs`. The Faseela module retains the MIT OR Apache-2.0
  attribution, but leaves drag gestures, persistence, pane ownership, and direction-to-pane mapping
  to the application.
- `crates/faseela-ui/src/layout/toolbar.rs` adapts Craft UI's bounded toolbar fitting algorithm from
  `crates/ui/src/layout/toolbar.rs`. The caller owns the overflow control and must make every
  returned overflow index reachable; the pure algorithm does not hide commands or build menus.
- The port intentionally excludes the larger Craft docking model and window policy. Each algorithm
  has independent boundary and sizing tests and uses only the existing `egui` dependency.
- `crates/faseela-ui/src/layout/resize.rs` adapts Craft UI's resize-handle interaction model from
  `crates/ui/src/layout/resize.rs`, using the published egui 0.37 APIs. It retains pointer/keyboard
  focus handling and AccessKit splitter actions, but returns a resize delta instead of mutating a
  dock model. The source adaptation retains the upstream MIT OR Apache-2.0 attribution.

## Faseela-owned modules

Implementation is organized into private modules while keeping the original public paths:
`buttons/{text,icon,style}`, `forms/{text,toggles,selection,options,common}`,
`navigation/{group,segmented,breadcrumb}`, `widgets/{surface,badge,feedback,toolbar}`, and
`theme/{tokens,presets,color,fonts}`. This is an internal-only refactor; it does not transfer
application behavior into the reusable library.

- `crates/faseela-ui/src/widgets/` is Faseela-owned code built on this repository's theme tokens
  and `layout::fit_toolbar`. It contains `Card`, `SectionHeader`, `Badge`, `ProgressBar`,
  `LoadingIndicator`, `StatusIndicator`, `Separator`, `Tooltip`, `EmptyState`, and the responsive
  `toolbar` / `toolbar_response` widgets. It copies no upstream source. The toolbar uses egui's
  public `MenuButton`/`Button` widgets so overflow commands stay reachable.
- `crates/faseela-ui/src/app/`, `crates/faseela-ui/src/dialogs.rs`, and
  `crates/faseela-ui/src/toasts.rs` are Faseela-owned. They build the responsive application
  shell, settings encoding, confirmation dialogs, and toast notifications on egui's public
  `Window`, `Area`, `ScrollArea`, and interaction APIs, following the showcase's shell pattern.
  They copy no upstream source and introduce no router, command bus, or persistence model.
- `crates/faseela-ui/src/router.rs` is Faseela-owned, dependency-free, and uses
  only the standard library. It normalizes paths, matches `:param` segments,
  and keeps a back/forward history stack; it copies no upstream source.
- `crates/faseela-ui/src/commands.rs`, `crates/faseela-ui/src/store.rs`,
  `crates/faseela-ui/src/context.rs`, and `crates/faseela-ui/src/extensions.rs`
  are Faseela-owned and dependency-free. They add the application frame —
  a FIFO command queue, a typed key/value store with a plain-text encoding,
  one borrowed context handle over the shared pieces, and an extension
  registry — using only the standard library (plus egui's `Ui` for extension
  rendering); they copy no upstream source.
- `crates/faseela-ui/src/menus.rs` is Faseela-owned and
  dependency-free. It adds the menu bar (declarative menus: items,
  separators, submenus; per-frame rendering returning the clicked
  item's id) using only the standard library and egui's own menu
  primitives (`menu::MenuBar`, `menu_button`); it copies no upstream
  source.
- `crates/faseela-ui/src/shortcuts.rs` is Faseela-owned and
  dependency-free. It adds the keyboard-shortcut registry (binding table,
  once-per-frame polling, shortcut text parsing and formatting) using only
  the standard library and egui's own `KeyboardShortcut` type; it copies
  no upstream source.
- `crates/faseela-ui/src/palette.rs` is Faseela-owned and
  dependency-free. It adds the command palette (fuzzy search, keyboard
  navigation, centered window) using only the standard library and the
  library's own forms/widgets/theme primitives; it copies no upstream
  source.
- `crates/faseela-ui/src/lifecycle.rs` is Faseela-owned and
  dependency-free. It adds the application lifecycle (phases plus an
  unsaved-changes gate on close) using only the standard library; it
  copies no upstream source.
- `crates/faseela-ui/src/dock.rs` is Faseela-owned and dependency-free for
  its layout model (a split tree with a recursive-descent codec, using only
  the standard library); its rendering uses the library's own `layout`
  split/resize primitives, `tabs::Tab`, and theme tokens. It copies no
  upstream source.
- `crates/faseela-ui/src/state.rs` is Faseela-owned and dependency-free. It
  adds app-wide shared state (one typed value per type, with a version
  counter) using only the standard library; it copies no upstream source.
- `crates/faseela-ui/src/forms/` is Faseela-owned. It builds text fields, search fields,
  checkboxes, switches, radio buttons, radio groups, and selects on egui's public `TextEdit`,
  `ComboBox`, and interaction APIs. It borrows application-owned values and does not introduce a
  form model or validation framework.
- `crates/faseela-ui/src/navigation/` is Faseela-owned. It adds `ButtonGroup`, `SegmentedControl`,
  and `Breadcrumb` with caller-owned selection and application-owned routing.
- `crates/faseela-ui/src/theme/` design-token API is Faseela-owned. It keeps the official Faseela
  palette from the first commit and adds coherent tokens for the other presets; no upstream theme
  code was copied. The WCAG relative-luminance and contrast-ratio functions follow the published
  WCAG 2.x formulas and are implemented locally.

## Arabic text rendering

- `crates/faseela-ui/src/text.rs` is Faseela-owned display logic for mixed RTL/LTR visual ordering and
  mirroring of paired punctuation. It uses the `unicode-bidi`, `unicode-segmentation`, and
  `unicode-bidi-mirroring` crates. Arabic letter joining is done by egui's own shaper, not by this
  crate. Application strings must remain in logical Unicode order; call `text::display_text` only at
  the rendering boundary.
- `theme::install_fonts` installs IBM Plex Sans and IBM Plex Sans Arabic (Regular and SemiBold,
  SIL OFL 1.1; see [LICENSE-IBMPlex.txt](LICENSE-IBMPlex.txt)) as the default proportional stack
  using egui's additive `add_font` API, ahead of application fonts, with Noto Sans Arabic before
  DejaVu Sans as broad fallbacks. Repeated installation within a pass is deduplicated. This
  supersedes the earlier Craft-style Noto Sans Arabic-first fallback arrangement.
  Noto Sans Arabic is supplied by `uzor-fonts` (font data under SIL OFL 1.1; see that crate's
  `NOTICE`); DejaVu Sans is supplied by the `dejavu` crate and its redistribution notices are
  retained in [LICENSE-DejaVu.txt](LICENSE-DejaVu.txt).
- The showcase installs the fonts in both native and WebAssembly startup paths and includes
  Arabic display and RTL interaction sections to exercise the rendering path. It does not claim full
  Arabic shaping, bidi editing, IME, or line-breaking support.
- `LICENSE-Craft.txt` retains the upstream MIT notice alongside modified attributed modules;
  `LICENSE-IBMPlex.txt` records the IBM Plex OFL, `LICENSE-Noto.txt` records the Noto OFL, and
  `LICENSE-DejaVu.txt` is kept for the DejaVu font.
  Cargo packages and Trunk output carry these notices; Faseela's MIT/Apache files remain separate.

## Compatibility

The workspace is pre-1.0. Adapted upstream algorithms may diverge from newer Craft releases;
Faseela UI does not track Craft's application architecture or its fork of egui. See the
compatibility section in [README.md](README.md) for the supported Rust, egui, and migration policy.
