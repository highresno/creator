# Creator prototype

Clickable prototype of Create (video editor + compositor). Still a prototype: iterate fast, then build the real app.

- `python3 build.py` writes `dist/` (open `dist/index.html`, or serve the folder). `--test` also writes `dist/test.html`.
- `src/`: Main Prototype code. `merge.py` stitches the canvas, the layouts shell and the media browser, then runs the `patch_*.py` files and injects the `*.js` / `*.css` editors.
- `vendor/`: the standalone prototypes it is built from. `vendor/media-browser` is a copy of the media browser prototype's source; change it there, not here.
- `shared/`: design tokens. `shared/check-tokens.py` must print `OK: tokens only`.
- `tests/`: throwaway puppeteer checks (serve `dist/` on port 8766). Some are outdated.

## Shortcuts: one system for every panel (rule for every agent)

`src/keymap.js` holds `KEYMAP`, the one list of every key, and the dispatcher every key goes through first. Settings > Keys is generated from it.

- One key per action, never two. Rare actions get no key: they live in Ctrl+Space search.
- A plain key means the same verb in every panel: G move, S scale, R rotate, X delete, M mute (out of the result), F focus (F F = all), Num / solo. A panel where a verb makes no sense may borrow the key. Shift/Alt/Ctrl + key are free keys.
- Keys belong to the panel type and act on the selection in the panel under the pointer.
- Every action is a command in `COMMANDS` (with `panels` where it fits), so search finds it, greys it elsewhere and shows its key.
- Never add a key without Magnus approving it. When you build something new, follow this system, add its entry to `KEYMAP`, and tell Magnus which keys and commands you added.

## Effects (rule for every agent)

- No presets. Search lists only effects that are built. Every effect: own params, then Mix (`amount`) + Blend from the shared shell.
- Black = 0, white = 1 (display values) everywhere, like Blender, so image data can drive values in nodes.
- Direct manipulation: click a graph / ramp to add a point / stop, drag it, drag it off to remove it; the picked one shows small typed fields. Plain numbers stay normal fields (keyable, exposable in Effect Nodes).
- An effect = `EFFECTS[id]` (params) + `RENDERERS[id]` (GPU pass, then `pass('shell',…)`) + `NODE_TYPES[id]` + a `nodes.add_<id>` command + icons in `gen_cmdicons.js`. A control type that needs the whole row returns `wide:true`. Blur and others that reach past the layer add `FX_GROW[id]`.
- Built: Gaussian Blur (canvas.html), Effect Nodes (effectnodes.js), Curves, Gradient Map, Map Range (fxcolor.js).

## Layer types, parenting, drivers (src/layers.js)

- Adjustment / Empty / Solid: `L.kind`, made by `lyNew(kind)` (commands `layer.new_*`, right-click on empty timeline). `L.srcRef={ly:…}` restores them.
- Parenting: `L.parent` = uid. The layer shader gets the parent chain's matrix (`pm0`, `pm1`); `localToWorld` / `unrotate` go through `lyPM`.
- Copy drivers: `L.drv={key:{u,k}}`, 1:1 on the displayed value, same comp. `drvWire` / `drvMark` on every number field (Properties + timeline value fields).

## Markers (src/markers.js)

- Marker = `{id, f, d, name, color}` (`d` = length in frames). Comp markers: `comp.markers` (comp frames, in the ruler). Layer markers: `L.markers` (frames from the clip start, move with the clip). Arrays are replaced, never changed in place, so undo keeps the old one.
- Shift+M adds (over the ruler = comp, else selected clips under the playhead, else comp; a marker already there is selected). Click selects, drag or G moves (Ctrl snaps), X/Delete deletes, F2 or double-click the name renames inline, double-click the marker = playhead, drag the end handle = length, right-click = menu.
- Commands: `marker.*` (go to…, next, previous, select all, colour, Start/End from marker, delete all). Test: `tests/wmarkers.js`.
