# Faseela UI documentation

- [Themes and design tokens](theme.md): presets, semantic tokens, explicit foregrounds, WCAG
  contrast, and theme switching.
- [Building an application](app.md): the responsive shell, settings persistence, dialogs, and
  toasts — the frame a GUI application starts from.
- [Components](components.md): buttons, form controls, navigation, feedback, layout, tabs, and the
  responsive toolbar.
- [Accessibility](accessibility.md): roles, labels, keyboard support, focus, disabled behavior,
  contrast evidence, and platform limits.
- [Arabic and bidirectional text support](arabic-support.md): current implementation, limitations,
  tested display behavior, and the remaining roadmap.
- [Layout primitives](layout.md): split geometry, resize handle, toolbar fitting, responsive
  showcase behavior, and sizing guarantees.
- [Project README](../README.md): installation, quick start, verification, compatibility, and
  versioning.
- [Upstream attribution](../UPSTREAM.md): Craft-derived code, Faseela-owned modules, and licenses.
- [Verification and maintenance](verification.md): audit findings, architecture, reproducible
  browser captures, test scope, and release checks.

The interactive WebAssembly showcase is published at
<https://mrdevmohamed.github.io/faseela-ui/>. Its source is
[`examples/showcase/src/app`](../examples/showcase/src/app), with platform entry points in
[`startup.rs`](../examples/showcase/src/startup.rs).
