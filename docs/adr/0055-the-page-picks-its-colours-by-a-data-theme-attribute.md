# 55. The page picks its colours by a data-theme attribute

## Context

SAW followed macOS's light or dark appearance through a
`prefers-color-scheme` media query in `ui/theme.css`. ui-ux 19 lets the
user pick System, Light or Dark in Settings ▸ Appearance, kept in
`settings.json` for SAW as a whole, and lets Claude and outside apps set
it through set_view's `theme`. The piano roll and ruler are canvases that
read the colour tokens with `getComputedStyle`.

## Decision

- The page always sets `data-theme="light"` or `"dark"` on `<html>`
  (`ui/useTheme.ts`). With System it resolves macOS's look itself and
  follows its changes. The light tokens live under
  `:root[data-theme="light"]`; dark is the plain `:root`, so a page with
  no attribute is dark. Each block sets its own `color-scheme`.
- Not a media query beside the attribute, which would write the light
  tokens twice, and not `light-dark()`, which a custom property read by
  `getComputedStyle` returns unresolved.
- The canvases repaint when `data-theme` changes (a MutationObserver), so
  a theme set from Settings or by Claude repaints them as a macOS change
  does.
- The Rust side holds the native window's appearance to the choice
  (`AppHandle::set_theme`, none for System), at start-up and on each
  change, so the title bar and WebKit's own controls match.

## Consequences

- A colours panel later sets tokens on top of a data-theme, not instead
  of it.
- Until the kept theme is read at launch, the page shows System's look.
