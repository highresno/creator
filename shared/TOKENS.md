# Create design tokens: rules and references

One system for every Create prototype now and the real app later. Change a value in one place, it changes everywhere.

## Files (all in `prototypes/shared/`)
- `tokens.css`: the ONLY file with raw values (hex colours, px, ms). Two layers:
  1. primitives `--p-*`: raw scales (greys, radius scale, spacing, sizes, type sizes, durations). Components never use these.
  2. semantic tokens: what a value is FOR (`--radius-control`, `--surface-raised`, `--tooltip-bg`...). Components use only these.
- `components.css`: shared components (`c-` classes): icon button, field, label, keycap, tooltip, menu, switch, panel, floating bar. Tokens only.
- `check-tokens.py`: fails (exit 1) on any raw colour, radius, font family, font size, duration or shadow outside `tokens.css`.
- `index.html`: the live reference page (every token and component, read from the CSS, so it never goes stale).

## How a prototype uses it
- `<link rel="stylesheet" href="shared/tokens.css">` then `shared/components.css`, before its own `<style>`.
- Publish the two files with the prototype at `shared/tokens.css` and `shared/components.css`.
- The prototype's own CSS only lays things out (position, grid, which component goes where).
- Canvas/WebGL code reads colours from CSS with `getComputedStyle(...).getPropertyValue('--token')`.
- Run `python3 prototypes/shared/check-tokens.py` before every publish. It must print `OK`.

## Rules
1. No raw values outside `tokens.css`. Need a new value? Add a semantic token (and a primitive if the scale lacks it), then use it.
2. Pick tokens by ROLE, not by look: a tooltip uses `--radius-popover` even if another token has the same px.
3. Reuse a `c-` component before writing a new one. A new component goes in `components.css`, not in a prototype.
4. Content is not UI: test images and demo layers may use raw colours between `tokens-ok-begin` and `tokens-ok-end` markers.
5. Dark only. No shadows (`box-shadow` only `none`). Separate by tone and hairlines.
6. One accent (`--accent`), only for on, selected, active and focus.
7. UI text is never selectable; only a field being typed in.

## Locked decisions (Magnus, 2026-12-19)
- Radius scale "Tight, like Blocks": keycap 2px (`--radius-key`), buttons/icon buttons/fields 3px (`--radius-control`), tooltips/popovers/tool box 6px (`--radius-popover`), panels/dialogs 3px like controls (`--radius-panel`, Magnus 2026-12-19), pill only for switches (`--radius-pill`).
- Tooltip look C: dark box, hairline, label in Google Sans Flex, shortcut as small mono keycaps; 350 ms delay (Imagine).
- Fonts: Google Sans Flex (UI), Google Sans Code (numbers, keys). Icons: Hugeicons Free 4.5.0, stroke 1.5, 16 px in controls.
- Pointer: Imagine's light arrow + white 28 px tool box (`--toolbox-*`).
- Color (Magnus 2026-12-19): ONE swatch (`c-swatch`, stroke = frame, none = slash, HDR = dot), color pair (`c-colorpair`, stacked or row, swap + black/white reset), color field (`c-colorfield`), color picker (`c-picker`) and ONE eyedropper loupe (`c-loupe`). Tokens: the color section of tokens.css. JS: color-picker-v1.
- Icon button (Magnus picked this look): a filled 32 px tile (`--tile`), `--tile-bg` with a hairline `--tile-border`, 3 px corners (`--radius-tile`, same as controls), 18 px icon in `--text-muted`; on = accent icon, accent tint and accent edge.

## Reference
- Live page: https://claude.ai/artifact/Cak85rKB7TWKi2Pu65vhzk
- Imagine (highresno/photocraft) is the reference for pointer, tool box, dots and tooltip delay.

## Dropdowns (Magnus 2026-12-21)
- No check marks in dropdown menus. The chosen option (or options, in a checklist menu) shows as accent text. Built into `.c-menuitem[aria-checked]` in components.css; the canvas menu (`.mi`) follows the same rule.
- Menus and dropdowns (Magnus 2026-12-22): square (`--radius-menu`), `--menu-bg` is clearly lighter than the panels under it, `--menu-hover` for the row you are on, `--menu-border` for the edge and lines. A submenu shares its edge line with the menu, never a gap.
