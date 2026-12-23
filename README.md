# Creator prototype

Clickable prototype of Create (video editor + compositor). Still a prototype: iterate fast, then build the real app.

- `python3 build.py` writes `dist/` (open `dist/index.html`, or serve the folder). `--test` also writes `dist/test.html`.
- `src/`: Main Prototype code. `merge.py` stitches the canvas, the layouts shell and the media browser, then runs the `patch_*.py` files and injects the `*.js` / `*.css` editors.
- `vendor/`: the standalone prototypes it is built from. `vendor/media-browser` is a copy of the media browser prototype's source; change it there, not here.
- `assets/icon/`: the app icon. `create.svg` = 32 px and up, `create-small.svg` = browser tab and the tile at the top left (merged in with `--brand-*` tokens). Every other icon is Hugeicons.
- `shared/`: design tokens. `shared/check-tokens.py` must print `OK: tokens only`.
- `tests/`: run `node --test tests/prototype-core.cjs` after building for the core regression suite (Node 20+). Browser checks such as `wnodes4.js` use Playwright with `build.py --test` and `dist/` served on port 8766. A new check ends in a verdict (ok, PASS or FAIL per line); some older ones only print values and page errors, so read what they print.

## Undo: one history (rule for every agent)
- Ctrl+Z / Ctrl+Shift+Z follow the order things were done in, across every panel and comp. The pointer's panel does not matter. `src/history.js` (`AppHistory`) is the ONLY history: never keep an own undo stack, never listen for Ctrl+Z.
- Everything that changes the project is a step. Record it with what fits, after the change:
  - layers in the comp: `pushUndo`, `pushMulti`, or `pushStruct` when layers or tracks come and go
  - Nodes: `ngEdit(label, fn)` (any graph, also graphs added or removed), `ngLib` for a new or deleted graph
  - Media Browser: `doit(label, fn)` in vendor/media-browser/src.html
  - anything else: `AppHistory.push({label, run(k)})`; `k==='from'` undoes, `k==='to'` redoes
- One action = one step: wrap several records in `AppHistory.group(label, fn)`. One drag = one step. A cancelled action (right-click, Esc) or one that changed nothing leaves none.
- `run` first opens the place the step belongs to (comp, graph, group), so what changes is always on screen. The helpers above do this.
- NOT steps: selection, search text, zoom and scroll, playhead, open rows, panels and layout, settings, saved swatches.
- Ctrl+Z in a text field undoes the typing there. A search field gets `data-app-undo`, which passes the key on to the app.
- Test: `tests/wundo.js` (`mix`, `comps`, `nodes`, `text`, `media`). Add the new action to it.

## Several layers selected: the same on all of them (src/follow.js, rule for every agent, Magnus 2026-12-23)
- What is done to one selected layer happens to every selected layer: timeline, viewer and Properties, live while dragging, one undo step. A layer that is not selected, or whose track is locked, is never touched. Pressing a layer outside the selection works on that one.
- Dragging changes every layer by the same amount; typing, a list or a colour gives all the same value; Backspace gives each its own default. A value of an effect reaches the layers that have the same effect (`fwTwin`).
- A new value built with `valueFields` / `makeRow`, and a change recorded with `pushUndo`, `pChange` or `stepPush` on the active layer, get this by themselves. Something worked out per layer: `fwEach(L, label, fn)`. Keyframes: `keyEach`. `pushMulti` names its layers itself: start from `fwAll(L)`.
- Tracks: the selected ones (`tlTrkOn`) are those with selected clips, and locked or empty ones picked by their header (`tlTrkHold`). Clips on a locked track stay untouched. Switches, colour, name and moving go for all of them (`tlTrkAll(tr)`). Selected markers follow the same rule.
- Something that really is for one layer (typing text, drawing, single points) gives its reason as `one` to `pushUndo` / `stepPush`.
- A command that needs the active layer has a line in `CMD_ACTIVE` (src/cmdneeds.js): `'all'`, or why it is for one. The build stops without it.
- Test: `tests/wselall.js` (`0/3`, `1/3`, `2/3` side by side). It runs every layer command with three of four layers selected. Add new drags and fields to it.

## A clip edge being dragged: dark part and one dashed line (src/tltools.js, Magnus 2026-12-23)
- Trim, Ripple, Rolling, Slide and Slip: the layers and the viewer stand still until the release, only the drawing changes. The part that goes away OR is added is dark (`.tl-lost`), and one dashed line (`.tl-was`) stands where the clip ended or started. No ghost frame. Ripple and Rolling: the clips beside it are drawn where they will be. Slide: a line at each old end. Slip: no line. One way in: `tlToolDrag`; `tlBecomes` works out the look, `tlAsShown` draws with it.
- MOVING a clip is the other way round: the clip follows the pointer and the ghost stays where it was. Do not change that.

## Open comps are tabs (src/comptabs.js, Magnus 2026-12-22)
- The top bar is one line: the app icon (its menu holds File and Edit), the open comps, and the layouts at the far right. A tab is only a view: closing it never removes the comp, and tabs are not undo steps.
- `compCur` is -1 when every tab is closed, also when `COMPS` is not empty. "Is a comp open?" is `COMPS[compCur]`, never `COMPS.length`.
- Open a comp with `compShow(id)`, close with `compTabClose(ids)`. `compLoad` gives the comp you are in a tab. Order and open tabs are saved with the project (`tabs`).
- Each comp keeps its zoom, timeline view and selection while the app is open (`compView`).
- Sorted with `sortDrag` and `axis:'x'` (sideways). Test: `tests/wcomptabs.js`.
- Layout tabs: the chosen one is a violet field, the open comp a grey card. No arrow and no mark for unsaved changes; right-click a tab has the whole menu. Test: `tests/wltabs.js`.

## A comp inside a comp (src/nestcomp.js, src/patch_nest.py, test: `tests/wnest.js`, Magnus 2026-12-22)
- A comp layer is an ordinary layer `{kind:'Comp', comp:<comp id>, mid}`. The same comp may lie in many places: one edit shows everywhere. A comp never holds itself, also not through others: ask `ncFits(item)` before a comp goes in anywhere.
- `drawStack(c,ox,oy)` is the ONE layer loop. It draws the comp that is in place now (the globals `layers`, `comp`, `T`, `tlTrk`, `W`, `H`) to the screen, or to `ncFB`. `ncSwap(data,list,frame,target,fn)` puts another comp in place while fn runs. `ncDraw(L,frame,need)` does both for a comp layer. Never write a second loop.
- The inner layers are not touched while drawing: stand-ins (`ncStand`) copy `LAYER_FIELDS`. A new layer field that shows in the picture must be in `LAYER_FIELDS` (persist.js), and in the signature in `ncDraw` when it is not part of the values already there; a new global the drawing reads must be in `ncSwap`.
- Time follows seconds: `ncIn` (outer frame to inner) and `ncOut` (back). The picture is cropped at the inner frame and never sharper than the comp's own size.
- Pre-compose (`ncPrecompose`, Ctrl+G over the timeline and the viewer) moves the same layer objects into a new comp, one undo step, and the picture stays the same. A comp removed in the media browser takes its layers along everywhere (`ncDrop`).
- The path row under the ruler (src/nestpath.js) is static: `npRoute` stays while you move along it, only the mark moves. It is a view, never an undo step.
## Layer groups (src/layergroups.js, test: `tests/wlayergroups.js`, Magnus 2026-12-22)
- N over the timeline opens a panel with saved groups of layers and the list of all layers. Click a group = exactly its layers in solo, again = off, Ctrl+click = one more group. It is the SAME solo as Num / (`tlSolo`); `tgSync` drops the marks when solo changes elsewhere.
- A group is only a choice of layers: `comp.tgroups = [{id,name,l:[uids]}]`, replaced and never changed in place, every change one undo step (`tgSet`). Nothing moves; a layer may be in several groups. Not the same as pre-compose.
- A layer that solo hides is deselected, so X and G never hit something you can't see. A greyed layer in the list has a + that puts it in the group in solo; dragging it onto a group works too. Over the groups X / Delete and F2 act on the group last clicked (`tgCur`).

## Adjustment layers (src/layers.js, Magnus 2026-12-23)
- Effects act only inside the layer's own shape (its transform and parents), with a sharp edge (a blur with Clip to layer off softens the shape, see Effects). The effects see the comp's frame as one layer: Edges, Crop, Gradient and so on count from the comp, the same at every zoom.
- Zoomed in, `lyAdjustAhead` first draws the layers up to the last Adjustment as a whole comp. `ly_adjust` mixes the result with what lies below; a mask belongs in that mix. Test: `tests/wadjust.js`.

## Tools in the viewer: one registry (src/tools.js, rule for every agent)
- `ViewTools.add({id, label, icon, key, cmd, group, on, off, changed, down, right, hover, leave, dbl, menu, keydown, overlay, quiet})`; `key` is the letter, `keydown(ev)` the handler. The comment at the top of the file says what each does. Never add own pointer listeners to the canvas for a tool. The timeline has its own list (`TL_TOOLS`).
- The active tool gets the pointer (with Alt, Ctrl and the right button) before handles, layers and menus. `down` / `right` return `{move, up, cancel}` to follow a drag; right-click and Esc cancel it. Esc without a drag, and V, go back to Selection.
- `ViewTools.list()`, `.cur`, `.set(id)`, `.onChange(fn)` are for whatever shows the tools. How the pointer looks is not the tool's job.
- Test: `tests/wtools.js`.

## Q = the tool pie (src/toolpie.js, test: `tests/wpie.js`, Magnus 2026-12-23)
- One pie for every panel that has tools: `ToolPie.open({slots, cur, pick, x, y, code})`. Hold Q, point, let go; a quick tap leaves it open for a click. The timeline's slots are `TL_TOOLS` (src/tltools.js), the viewer's `VIEW_PIE` (src/tools.js); a slot with several tools opens them as an outer arc. A new `ViewTools` tool shows up by itself, before Text: give it an `icon`. Never move a tool that is there, the hand remembers the direction.
- The tool button in a panel's header is `toolBtn(openAt)`. While the pie is open it gets every key.

## One pointer (rule for every agent, Magnus 2026-12-23)
- Over the viewer and the timeline the pointer is always the same arrow (`--cur-arrow`) and hits at its tip. The box beside it (`#toolbox`, `updToolBox` in vendor/canvas/canvas.html) shows the active tool; Selection has none, and neither has anything that moves, scales, rotates or places the anchor (G, R, S, the handles, Alt on the anchor): their numbers stand there. No tool sets a cursor. What a press will take lights up instead (`tlHover`). Only the handles that scale and rotate a layer, and text being typed in, have their own pointer.
- With an edit tool (Razor, Ripple, Rolling, Slip, Slide) the clip under it shows a ruler with its own SOURCE time instead of its name (`tlClipRuler`), drawn by the same `tlTicks` as the timeline's ruler.

## Editing keys in the timeline (src/tledit.js, test: `tests/wtledit.js`, Magnus 2026-12-23)
- As in Premiere; the keys are in `KEYMAP`. V = Selection in every panel.
- Split and trim act on the selected clips at the playhead, else on the clip at the playhead on the track under the pointer (`tlCutTargets`), never on another track. Locked tracks are left alone.
- A held arrow key is one undo step (`tlStep`). Nudging stops at the next clip, a move to another track takes the nearest one with room.

## Submenus (src/submenu.js, Magnus 2026-12-22)
- A menu row that holds more choices opens them beside it on hover, through `SubMenu.attach`. Never write hover handling for a menu yourself.
- In the layouts script: `{label, sub:[rows]}`. In the media browser: the same `sub`. The app icon's menu is `MENUS` in `src/patch_layoutmenu.py`.
- It shares its edge line with the menu: no gap. Colours and square corners of every menu are the `--menu-*` and `--radius-menu` tokens.
- Test: `tests/wsubmenu.js`.

## Media search and smart bins (rule for every agent, Magnus 2026-12-22)
- One rule `{q, chips}` for the search field and for smart bins (`ruleTest`). What the field shows is exactly what a smart bin saves; a picked smart bin loads its rule into the field.
- Typed text is ALWAYS a text search. An exact filter is a chip `{k, v}` (`.c-chip`), made only by picking a suggestion in the search field (typing "type" offers the types; the type button is gone, Magnus 2026-12-22). New filter = a line in `FIELD`, `CHIP_TEST` and `allChips`.
- Chips of the same field = or, different fields = and. Edits with a smart bin picked are a trial until the save button (`saveSmart`); Esc puts the rule back.
- Typed words are marked in every cell that shows them (`hl`). Test: `tests/wsmartrule.js`.

## Shortcuts: one system for every panel (rule for every agent)

`src/keymap.js` holds `KEYMAP`, the one list of every key, and the dispatcher every key goes through first. Settings > Keys is generated from it.

- One key per action, never two. Rare actions get no key: they live in Ctrl+Space search.
- A plain key means the same verb in every panel: G move, S scale, R rotate, X delete, M mute (out of the result), F focus (F F = all), Num / solo. A panel where a verb makes no sense may borrow the key. Shift/Alt/Ctrl + key are free keys.
- Keys belong to the panel type and act on the selection in the panel under the pointer.
- Every action is a command in `COMMANDS` (with `panels` where it fits), so search finds it, greys it elsewhere and shows its key, and a line in `CMD_NEEDS` (next section).
- Never add a key without Magnus approving it. When you build something new, follow this system, add its entry to `KEYMAP`, and tell Magnus which keys and commands you added.

## Grey when it would do nothing (rule for every agent, Magnus 2026-12-22)

Nothing in the UI may look usable and then do nothing. `src/cmdneeds.js` is the one place that says when a command can run.

- Every command has a line in `CMD_NEEDS`: its id (or a prefix ending in `_` or `._`) and the conditions from `NEEDS` it needs, such as `selected` or `keys`. `'always'` is only for commands that always do something. Need a new condition? Add it to `NEEDS`; it returns `true` or a short reason ("No layer selected").
- State what the command really needs, not which panel it belongs to: `layer.rename` needs a selected layer, `layer.new_solid` does not.
- Search (Recent and Pinned too), the key, right-click menus and the File / Edit menus all ask the same `kmWhy(id)`. Grey rows show the reason, sit below every usable row, and never run. A key that cannot run shows the same reason.
- In a menu, write `{cmd:'layer.rename'}` instead of a label and an action: name, key, run and grey come along. A menu row that is not a command sets `disabled` itself.
- A new command also needs its own icon in `src/gen_cmdicons.js`.
- `build.py` runs `src/check-commands.py` and stops on a command without a condition or an icon, or with an id that exists twice.
- Test: `tests/wneeds.js [scene ...]` runs EVERY command in 21 projects (empty, unselected, selected, locked, graph ...). A white one must change something, a grey one must change nothing. New commands are covered by themselves; a new kind of state gets a scene.

## Values: one component (rule for every agent)
Every value field, in Properties, the timeline value rows and Nodes, is built by `valueFields(ctxs, o)` in
vendor/canvas/canvas.html (makeRow uses it for Properties and Nodes; tlValFields uses it for the timeline). It owns the
controls, pairs and their units rule, the link toggle (`XF_LINK` by key group), drivers, expressions, hover + Backspace reset
and the right-click value menu. Transform values (Blend, Opacity, Anchor, Position, Scale, Rotation, Volume) are defined ONCE in
`XF_VALS`; Properties and the timeline both read it. Never build a value field, a pair or a link button anywhere else: add the
feature to valueFields or XF_VALS so it shows in every panel at once. Blend mode and Opacity are the first rows of Transform
(there is no Layer section).

Rotation is ONE angle; rounds + degrees are two views of it (`rotTurns`, `rotDeg`). While a field is dragged the setters count from the angle the
drag began with (`rotFrom`), and R / the corners in the viewer count whole rounds with `rotSpin`. Test: `tests/wrotate.js`.

### Slider or number field (rule for every agent, Magnus 2026-12-22)
`isSlider(p)` in canvas.html decides, from the param's own `min` and `hardMax`. Never choose it per value: give a new value its true
range and it gets the right control in every panel.
- Slider: both ends are known. A range of at most 256 (0..100 %, 0..1, -60..12 dB, 1..256 steps), a font axis (`axis:true`), or a Min / Max
  set by hand on an input in Nodes (`own:true`).
- Number field: everything else (px, degrees, counts, time, free numbers). Looks like the timeline's value box (`--val-w`), drag sideways.
- A slider shows the truth: straight from `min` to `hardMax`, halfway is the middle value. No curves, no softer max on the ruler.
- `hardMax` is where the value stops having an effect in the renderer. Min / Max of an input cannot go past what it drives (`ngInputLimit`).
- Name column (Magnus 2026-12-23): the names of a block share one column, as wide as the longest name and at most half the row (`--name-max`), so
  every slider starts at the same place. One line; too narrow = "…". In a block with two-number rows a slider starts where the first box starts.
  The rule is `:has(>.prow>.plabel)` in canvas.html; Settings uses the same one with `.set-group`. Never give a label a fixed width.
  The timeline has its own fixed name column. Test: `tests/wsetmove.js`.
- Timeline rows are always number fields (`field:true`). Test: `tests/wslider.js`.
- Value columns: rows line up at any width. The first box, the link icon and the second box each have their own column, shared by every row of
  the block; no link = that column stays empty; a single number box sits in the second box's column. Too narrow: the boxes get narrower
  together, then the name gets "…", never a digit. The rule is `:has(>.prow>.pair)` in canvas.html, so rows must be direct children of their
  block; a new kind of block says how much room it has with `--val-room` or is inside a size container. The timeline's rows have no shared
  parent: there `tlFitVals` gives every box one width. Test: `tests/wvalcols.js`.

## Searching: one matcher (rule for every agent, src/match.js)
- Every search field and searchable dropdown matches through `SearchMatch`: `list(text, items, nameOf, aliasesOf)` for a dropdown (best first,
  exact name on top), `score` where weak hits count too (Ctrl+Space, Shift+A), `norm` for own fields. Never compare search text with
  `toLowerCase().includes` or `startsWith` yourself.
- A hit never disappears because the word was typed to its end, and what fits is never cut off by a maximum. Case, extra spaces and word order do not matter.
- `ngSearchMenu(…, items)`: `items()` returns every row, the menu filters.
- Media Browser (`parse`): typed words are text only; what they could mean as a filter stays in the dropdown, also when the word is complete (see Media search and smart bins).
- Test: `tests/wsearch.js` types every word letter by letter. Add a new search field to it.

## Thumbnail size in the Media Browser
Ctrl+wheel over the panel steps the tile size (`TILE_STEPS`), and below the smallest the list opens; there is no slider or grid/list button.
This is the one exception to "Ctrl+wheel = sideways in every panel": sideways is Shift+wheel here. `media.grid` / `media.list` switch from search. Test: `tests/wmbzoom.js`.

## Deleting in the Media Browser
X / Delete, the right-click menu and `media.delete_bin` go through `delSide`. X acts on what was picked last (left column or media). Media in a deleted bin moves up, it is never deleted.

## Finding values in the timeline (src/tlsearch.js)
Shift+A over the timeline (command `timeline.search_values`) opens the shared `openSearch` popup with every value and effect of
the selected layers (nothing selected = all layers, plus the layers). The field shows what is open as chips. A pick opens the row, purple = already open, a new pick
closes it; Shift+Enter / Shift+click keeps the list open (`stay` on the item). The timeline has no search field of its own.
Test: `tests/wtlsearch.js`.

## Saved searches in the timeline header (src/savedsearch.js, Magnus 2026-12-23)
- After the tool button: a search icon (no visible search field, Magnus chose that), then the saved searches; what does not fit is behind an arrow.
- `{id, name, items, q}`: the chips (open values, by effect type, never by layer) and the text, exactly what the field shows. The bookmark
  in the field saves it, command `timeline.save_search` saves what is open. Shared by all projects (localStorage).
- Press = show only this on the selected layers (none = all), Shift+press = add, press an active one = close. Grey = the layers lack it.
- The list changes only through `ssChange` (one undo step). Test: `tests/wsavedsearch.js`.

## Row height in the timeline (`rowHeight` in src/timeline.js, test: `tests/wrowzoom.js`, Magnus 2026-12-23)
- No setting. Clip rows are `--tl-row` tall and get lower as you zoom out, always down to `--tl-sub`, also with few tracks. With many tracks it starts earlier, so F F shows as many as possible.
- Long films follow the time you see as well: tallest up to 1 minute across the panel, lowest from 10 minutes. The lower of the two rules counts.
- `RH` is the height now. World y is px: read it through `vTop`, `vH`, `wy2px`, never scale it yourself. Value rows, text and icons never change size with the zoom.
- The number of tracks is held while something is dragged (`body.tl-drag`), so a new track never moves the rows under the pointer.

## Timeline value rows (src/tlrows.js; rule for every agent, Magnus 2026-12-22)
- U over the timeline opens / closes the keyed values of the selected layers (plus the Audio row of a clip with sound, always first).
  Everything else is opened with Shift+A. Open rows stay until U closes them; they do not close on deselect.
- DROPPED, do not bring back: U U (all values as closed groups), the timeline/track PIN, double-click on a clip to open rows.
- Small keys drawn on a clip bar are display only. I with auto key off keys every value changed on this frame on the selected layers.

## Your own files (`src/mediastore.js`, test: `tests/wkeepmedia.js`, Magnus 2026-12-23)
- An imported, dropped or relinked file is copied to the browser's IndexedDB with `MediaFiles.keep(file)`. Everything that uses it saves its `fid` beside the url: a media item (`real.fid`), a layer (`srcRef.fid`, through `projKeep`), an Image node (`im_src.fid`). A `blob:` url alone is dead after a reload.
- The media list and the bins are saved in `create.proto.media.items`, without comps (the project adds them). New project starts it over.
- A copy no saved text mentions is deleted a day later, so a new place that holds a file must save the fid in localStorage.

## Sorting a list: one component (rule for every agent)

`sortDrag(ev, o)` in `src/reorder.js` (look: `reorder.css`) is the only way a list is reordered. Never use HTML5 drag for it.

- The whole row is the handle (not its value fields or buttons). It lifts after 4 px, follows the pointer, the others slide aside, a dashed ghost shows the landing place. A row gives way when half of it is covered.
- Right-click or Esc puts everything back; other keys do nothing during the drag. One drag = one undo step. Lists scroll near their edges. Picked rows travel together (`moved`).
- A fixed row is simply not in `items()`: it can't be dragged and nothing lands above it (Layer, Transform, Text).
- `sortApply(list, keyOf, order)` puts the new order back; `out` = a second drop place (an input dropped on the node canvas).
- `axis:'x'` = sideways, `axis:'xy'` = a grid of equal tiles that wraps (one tile at a time).
- Used by: effects in Properties, effect rows and tracks in the timeline, Nodes inputs, outputs and sections, comp and layout tabs, swatches in the colour picker, columns in Media (its shadow root gets `reorder.css` from `patch_media.py`). Speed = token `--sort-ms`. Tests: `tests/wsort.js`, `tests/wsortgrid.js`.

## Effects (rule for every agent)

- No presets. Search lists only effects that are built. Every effect: own params, then Mix (`amount`) + Blend from the shared shell.
- Blend modes = `BLENDS` in canvas.html: ONE list and ONE formula per mode for layers, effects and the Blend node (After Effects' names and order; no Dissolve, no stencils). Light modes mix linear light; the ones built around middle grey (Overlay, Burn, Hue ...) mix display values. A new mode is one line there. The GPU mixes Normal, Add, Screen and Multiply on layers itself, the rest read a copy of what lies below (`layerQuad`). Normal: an effect replaces the layer, a layer and the Blend node lie over. Test `tests/wblend.js`.
- Black = 0, white = 1 (display values) everywhere, like Blender, so image data can drive values in nodes.
- Direct manipulation: click a graph / ramp to add a point / stop, drag it, drag it off to remove it; the picked one shows small typed fields. Plain numbers stay normal fields (keyable, exposable in Nodes).
- For a standard effect call `registerEffect(id, {params, aliases, version, category, render, grow, ...})` after installing its labels. This also registers its renderer, optional growth, node and search command. Add its icon to gen_cmdicons.js (requires @hugeicons/core-free-icons 4.5.0). New control types that need the whole row return `wide:true`.
- Built: Gaussian Blur (canvas.html), Nodes (effectnodes.js), Curves, Gradient Map, Map Range (fxcolor.js); colour, blur and light (fxlook.js), keying (fxkey.js), distort (fxwarp.js), pictures from nothing and Grain (fxgen.js).
- Clip to layer (`clip`, on by default) in Gaussian, Directional, Radial and Lens Blur: on = cut where the layer ends, off = the blur runs on until it has faded and Edges does nothing (its row is grey: an effect's `idle(values, layer)` names such values, for every panel). On an Adjustment layer Edges always counts, at the comp's edge, and off blurs the layer's shape the same way (`lyCover` in layers.js); a blur inside Nodes keeps the sharp shape there. Projects from before it look the same: Transparent gets it off (`fxClipOld`). Test: tests/wclip.js.
- A new effect is ONE `fxAdd(id, {name, category, aliases, labels, enums, params, main, render, grow, timed})` (fxlook.js): the effect on a layer, the node, its sockets, keys, search entry and command follow. Param helpers: `fxNum`, `fxPct`, `fxPx`, `fxDeg`, `fxEnum`, `fxBool`, `fxColor`. Edges outside the picture: `FX_EDGE` + `fxEdgeU`. Icon: one line in `FX_ICONS` (gen_cmdicons.js), used for both. Add a line in `tests/wfx.js`, which tests every effect the same way (fails for one without a line).
- An effect that makes a picture from nothing: `fxGen` (fxgen.js). It covers the layer as an effect; as a node it has no picture going in. `timed` = the picture depends on the frame too (Grain).
- A shader is compiled the first time it is used, so more effects do not make the start slower.

## Nodes (src/effectnodes.js, src/nodetools.js)

- Graph `g = {nodes, inputs}`. A link is a string: `'n3'` (node output) or `'n5:i2'` (socket `i2` of Inputs node `n5`). Image links in `n.inp`, value links in `n.vin[paramId]`.
- Inputs: `g.inputs[] = {id, pid, name, type, p, def, mode}`. Every value row has a socket; drag it to empty board (or right-click > Expose) = new input. On the layer the value is `e.values[pid]`; untouched = `def`. Type `layer` = another layer as an image (`mode` comp | source).
- Node types: Input, Output, effects, Blend, Inputs, Math (numbers, or per pixel when Image is linked), Reroute, Frame.
- Drop a free node on a noodle = inserted (lit noodle), what follows moves right. X deletes and joins the chain. Commands: `nodes.arrange`, `nodes.pull_out`, `nodes.add_*`, `nodes.new_graph`, `nodes.duplicate_graph`, `nodes.pin`. Keys (approved): Ctrl+right drag = knife, Shift+right drag = reroutes.
- Nodes panel header: the graph picker (same component as in Properties); its New (and command nodes.new_graph) puts the new graph on every selected layer. No preview window in the panel (Magnus). UI says "Nodes" for a graph; code keeps ng/graph ids (Output Nodes come later). Tests: `tests/wnodes3.js`, `tests/wnodes4.js`, `tests/wnodes5.js`.

### Building blocks (src/nodeshell.js, src/nodeshell.css)

- RULE (Magnus 2026-12-22): every node, in every panel that has nodes, is made of the same blocks, so a visual change is made in ONE place and shows on all of them. A node type only declares what it is: `NODE_TYPES.x = {label, icon, ins, inLabel, out / outs(n), params(n), kind, value, draw, off, blocks}`. It never makes its own elements, classes or CSS.
- Blocks: `ngShellBox`, `ngShellHead` (icon, name, main picture in and out), `ngPortRow` (name + socket), `ngValueRow` (value, the row from Properties), `ngBlockRow`. `ngNodeEl` puts them together.
- `blocks(n,g,t)` = rows of a type's own, made from shared parts: `{text()}`, `{text(),run(),icon}` = a button, `{progress()}` = a bar from 0 to 1 (null hides it). They refresh with the fields.
- All sizes and colours of a node are the `--node-*` values at the top of nodeshell.css. JS reads them with `ngToken`. Something new that a node must show is a new block here, for all types.

### Like Geometry Nodes (src/nodeedit.js, test: `tests/wnodeedit.js`)

- Group outputs `g.outputs[] = {id,kind,name}`: listed under Inputs at the side (rename, drag to sort, right-click > Delete output). The empty socket (`NG_NEW`) at the end of Inputs and of a group's Output makes a new input / output (`ngMakePorts`).
- Keys (approved): Shift+D duplicate (follows the pointer, groups stay shared), Ctrl+X / C / V (also between graphs: used inputs come along or join the one with the same name and type), H fold (`n.fold`), Ctrl+H hide unused sockets (`n.tidy`; Inputs keeps its own), Ctrl+A all, Ctrl+Alt+G ungroup, Ctrl+J frame, Shift+S swap type. No key: `nodes.link_picked`, `nodes.select_linked`.
- Double-click a group = enter, empty board inside a group = leave. A name still renames, a cable still gets a reroute.
- `fold`, `tidy` and positions are layout only: they are left out of `ngKey`. Nodes from inside a group carry `_src` / `_in` (graph:node) when rendered, so solo works on both levels.
- Everything placed with the pointer goes through `ngPlace(g,{create,ids,label})`. Lists at the pointer go through `ngListSearch`.
- The graph picker in the panel head also lists groups (user count, delete when unused); the one in Properties lists only Nodes.

### Utility nodes and kinds (src/nodeutils.js, test: `tests/wnodeutils.js`)

- A node type may have `outs(n)` (several outputs, link `'n5:r'`), `kind(g,n,sock,d)` (`'image'` or `'value:<type>'`), `value(val,sock)` and `draw(c)` (`c.keep(key,draw)`: everything the picture depends on goes in the key), `off(n)` (rows that do nothing now), `numKey` (the value a number cable goes into when the node is dropped on it).
- Value, Color, Switch, Compare, Combine / Separate Color (with Alpha), Set Alpha (src/nodealpha.js), Scene Time (`T` is in frames), Noise. Math and Map Range work on numbers, or per pixel when a picture is linked.
- Any value in an image socket fills the picture. A picture on one of a node's numbers makes the node draw a picture (`ngOutKind`): `c.px(pid)` is that picture or the plain number.
- Ctrl+Shift+click a node (or command `nodes.show`) = its result in the viewer (`ngShown`, not saved); again = next output, then off.

### One number logic (src/nodevalues.js, test: `tests/wnodevalues.js`)

- RULE (Magnus 2026-12-22): everything is a number, black 0, white 1, and every output fits every value. A new effect or node follows this by itself; do not write own conversions. `ngFlow` = a value as it leaves its field, `ngConv` = as the next value reads it: 1 = 100 %, on above 0.5, a dropdown = its index (0 = top, rounded, clamped), a colour from a number = grey. Only curves and gradients are not numbers.
- A picture holds any number, also below 0 and above 1 (`toLin` / `toSrgb` are straight lines there). Never clamp in a node shader; only the last pass to the screen does (`sceneShow`, src/color.js).
- A picture on a number counts per pixel. A renderer that reads its numbers from pictures sets `render.pics=true`, or a list of the ids it reads (Displace), and gets `e.pics` (Map Range); any other effect is drawn at some levels of the value and mixed per pixel (`ngSweep`), so it needs nothing. `spatial:true` on a size in px picks finer levels.
- On/off, dropdown and colour are one for the whole picture: the average of what is visible (`ngPicNum`, read back once per picture). The panel shows the last one drawn. Average is the same as a node.
- `free:true` on a param = a linked number is not held to its range (Math, Value, Compare).

### Numbers and logic (src/nodenumbers.js, test: `tests/wnodenumbers.js`)

- Coordinates (0 to 1, -1 to 1, or pixels from the middle), Number Curve, Random (same ID and Seed = same number), Boolean Math, Menu Switch.
- `px:true` on an on/off value = a picture on it counts per pixel (Boolean Math), instead of its average.
- `names:{option: text}` on a dropdown = names of its own (`enumName` reads them everywhere). Menu Switch keeps them in `n.items`; a dropdown exposed from it follows new items and names (`ngMenuLive`). `mark:[kind,id]` on a param = its name can be renamed, `menu()` = extra lines in its right-click menu.
- `value(v,sock,pic,raw)`: `raw(pid)` = what comes in before it is turned into a number (so a colour stays a colour).

### Media and time (src/nodemedia.js, test: `tests/wnodemedia.js`)

- Image = a picture or video from Media on the layer (Fit, Fill, Stretch, Original). A video has Start, Speed, Loop and starts with the clip. Media dropped on the board makes Image nodes. Param type `media` + `CONTROLS.media`.
- `ngPlayer(key, media)` = a file open for one purpose, `ngPlayerAt(p, seconds, rate)` puts it at a moment. The same file can stand at several moments at once.
- Time Offset works out everything before it at another frame (`ngAtFrame`, `ngOffset`): keys, Scene Time, Grain, videos, comps, and the effects above on the layer. Other layers stay at now. `ngWalk` draws any link of a graph; its `tag` keeps the pictures of another moment apart.

### Transform node (src/nodetransform.js, test: `tests/wnodetransform.js`)

- A transform of its own on top of the layer's (Magnus 2026-12-22); never reads or writes the layer. Position 0, 0 = not moved, Anchor 0, 0 = the middle (a pure pivot), in layer pixels. No Blend mode.
- Several values in one row: give the params the same `row`. The fields come from `NG_XF` = `XF_VALS` of Properties, read and written through `ngXfView`, the link is kept in `n.links`. `one:true` = a picture counts as its average, not per pixel.
- Nothing is cut: `FX_GROW.effect_nodes` follows the graph and grows the buffer as far as the comp can show (`ngSeenPast`). After a Transform an effect's edge is the end of the buffer (`ngMoved`).

### Inputs and sections (src/nodesections.js, test: `tests/wnodesections.js`)

- One Inputs node, type `in`, placed as many times as you like: the layer's picture (header socket, link `'n1'`; not in a group) and every input (`'n1:i2'`). What a copy hides is its own: `compact` (unused hidden), `onlyInput` (that input stays; `'src'` = the picture). Never make a second type for it. Old `inputs` nodes become `in` on load (`ngMergeInputs`).
- `g.sections = [{id,name,closed,toggle}]`, `input.sec`. Shown in the list, in Properties (`ngSecBody`) and on group nodes (`ngSecOnNode`). `toggle` = an on/off input in the header; off dims the rows, what it switches is up to the links. Keep the order with `ngSecOrder` / `ngSecSort`.
- `input.hide` = not in Properties or the timeline rows, `input.tip` = its tooltip.

### Transform as an effect (src/nodetransform.js, test: `tests/wfxtransform.js`)

- `EFFECTS.transform` IS the Transform node: the effect draws a tiny graph (`ngXfGraph`) and its rows come from `ngXfRow`, so a change to the node changes both. No Mix, no Blend mode.
- After it the picture is no longer the layer's rectangle: `FXR.past`, and `FXR.rect` = the whole buffer (`FXR.layer` stays where the layer is). On an Adjustment layer the frame is the comp, so it moves and fades everything below, seen inside the layer's shape.

### The board is measured once per drawing
`ngDraw` puts the nodes in, reads the place of every socket, and only then draws the cables. Do not measure (`getBoundingClientRect`, `offsetHeight`) and write in turns: the browser then lays out the whole board each time (80 nodes took 1.8 s, now 0.1 s). Test: `tests/wnodelayers.js`, which also covers Nodes on comp layers, 3D layers and an Image node with a log profile.

### Repeat (src/nodezone.js, test: `tests/wnoderepeat.js`)
`repeat_in` and `repeat_out` are a pair (Blender's repeat zone): what lies between them is done `rep_count` times, and what reaches the end of a round starts the next. `Iteration` counts from 0.
- What goes round is `n.items` (picture, number, on/off, colour), the same list on both nodes; a link on the empty socket adds one. The pair is the wire `end.inp.zone` (never drawn), so copying, grouping and "what comes before" need no special case; `ngZonePairs` makes the two go together.
- A round is `ngWalk` with a `Z`: its own memory, pictures under the name of the round (even / odd, so memory does not grow with the count). `ngZoneRun` keeps the result until something in it or into it changes. Numbers read the round from `ngRounds`.
- Seen from outside (small picture, viewer) a node in the zone is as it is in the last round. Muting either node = no rounds.
- New code that draws or reads a node must go through `ev` / `ngVal`, never keep something per node id alone: in a zone a node is many.

### What you can set on a node (src/nodelook.js)
All of it sits on the node, is drawn by the shell and never changes the result (`NG_LOOK` is left out of `ngKey`).
- **Name** `n.name`: double-click it (`InlineName` kind `node`); empty or the type's name = no own name. A group shows the group's name.
  `ngNodeName(n)` is the name to show. Expressions with `node("Old")` or `nodes("Old")` follow a rename (`ngExFollow`).
- **Colour** `n.col`: the app's label colours, also on frames. `labelItems` / `labelPick` (timeline.js) are the one colour menu for clips, tracks, markers and nodes.
- **Width** `n.w`: drag the edge; every picked node gets the same.
- **Picture** `n.pic` and **time** `n.time`: off until switched on. A picture is a hidden reroute after the node (`ngPicProbes`), made small on
  the graphics card and fetched when it is ready. Time is the node alone, the last time it was drawn; it waits for the card, so only while it is on.
- `ngLimits`: after every edit, an input's own Min / Max stop where the values it drives stop.

### Drivers and expressions inside a graph (src/nodedrive.js, test: `tests/wnodedrive.js`)

- The same code as on a layer (layers.js, expr.js) with the same right-click menu (`paramMenu`; a node adds Expose / Unlink through `ctx.more`, a control its own lines through `ctx.own`). The graph's key holder stands in for the layer: a value's address is `{u:'ng:<graph>', k:'fx.<node>.<param>'}` (`ctx.ng`).
- Stored on the node: `n.drv={pid:address}`, `n.exp={pid:{src,on}}`. Copies, groups and the library keep them; nodes that move to another graph take along what points at them (`ngDrvFollow`).
- A driver writes `n.values`. An expression is worked out when the value is read (`ngVal`), once per layer that uses the graph: `thisLayer` is that layer. `ngRaw(fn)` reads without expressions. `node("Blur")("Radius")` = a value in the same graph, `nodes("Nodes 1").node(...)` from anywhere.
- What can have keys = `canKey(p)` (canvas.html): numbers, colours, curves and ramps. A curve or a ramp is ONE value, its whole shape sits in the key; `fxcMix` mixes two of them. On a timeline row it is a small picture that opens the control.

### Keyframes inside a graph (src/nodekeys.js, test: `tests/wnodekeys.js`)

- `n.keys = {pid:[{f,v:{v}}]}` on the node, in COMP frames, shared by every layer that uses the graph. `ngKeysEval(T)` writes the value at the playhead into `n.values`, so the renderer and the fields know nothing about keys.
- Key group `'ng.<graph>.<node>.<pid>'`. `kOwn(layer, group)` gives who holds the keys: the layer, or the graph's key holder (`ngKeyHolder`, stands in for a layer: `uid`, `keys`). `keyAt`, `animated`, `setKey`, `delKey`, `keyGroup`, `clearKeys`, `kid` all go through it. New code that reads `L.keys[g]` must too.
- Rows: `ngKeyRows(effect)` under every layer using the graph, with the mark `ngKeyMark`. They do not move with a clip.

### Counts and toggles

- How many places use a graph = `ngCountEl(n, run)`, one round badge in the list, the picker and on group nodes. Never put a count or a source as text beside a name: `ngSearchMenu` rows take `count` and `note`.
- A toggle on several nodes goes through `ngToggle` and gives all of them the same state (on for all if one is off).

### In and out of groups, library (src/nodegroupedit.js, test: `tests/wnodegroupedit.js`)

- A node's `group` can also be a whole Nodes (no `outputs`). Its layer picture is then the image input `src`, its result the output `in`. Always read a group's outputs with `ngOutsOf(graph)`.
- `ngInsertIntoGroup` (selected nodes into the selected group) and `ngSeparate` (out again, beside every use of the group) keep the picture. No keys: commands `nodes.insert_group`, `nodes.separate`.
- Library = `localStorage['create.proto.nodes.library.v1']`: `[{id,name,graphs}]`, not part of the project or of undo. Commands `nodes.library_save` (again = update, by `g.lib`), `nodes.library_remove`. Entries show in Shift+A and in the graph picker with the word Library.

### Speed (test: `tests/wsmooth.js`)

- A node keeps its picture (`ngKept`) and is drawn again only when its values or an input picture changed. The key must hold everything the picture depends on. Kept per layer and size; `ngTrim` caps the memory.
- While a value is dragged, the effects it changes render at half resolution (`runEffects`), full on release.
- Fields on nodes are refreshed by `ngFieldsRefresh`, never through `live`. A playing video uploads per video frame (`vidFresh`).

### Node canvas

- Drag a node header or a group to snap to the 16-unit canvas. Nearby connected sockets align before grid snapping. Arrange nodes aligns actual ports.
- Drag empty space to box-select. Shift or Ctrl adds to the selection. Drag a frame header to move its contents.
- Drag a value or image input into empty space to expose it on a dedicated Inputs view. Drag an existing name from the Inputs sidebar onto the canvas to reuse it.
- Right-click Inputs for Duplicate Inputs and Hide unused inputs / Show all inputs. Right-click an output row for Copy as single input. These views share the same graph input IDs and layer overrides.
- Double-click a cable for a reroute. Shift + right drag adds reroutes across cables and Ctrl + right drag cuts them. Drop a cable near a compatible socket to connect. Escape cancels a drag.

## Layer types, parenting, drivers (src/layers.js)

- Adjustment / Empty / Solid: `L.kind`, made by `lyNew(kind)` (commands `layer.new_*`, right-click on empty timeline). `L.srcRef={ly:…}` restores them.
- Solid and fill colour: `lyPickSolid(L, anchor)` is the one way in from a thumbnail (Properties, double-click in the timeline) and from Solid's Colour row. `lyInk(L)` says which colour a layer has: a Solid its own, a Vector layer the picked shapes' fill, else the top fill and every shape that shares it (a layer of lines only: the line's colour), null for the rest. Every selected Solid and Vector layer gets it, one undo step. Tests: `tests/wsolidthumb.js`, `tests/wvectorthumb.js`.
- Copies: `lyCopyName(L, N)`. A default name (`Solid 1`) takes the lowest free number, a name the user wrote stays. A split keeps the name on both halves.
- Parenting: `L.parent` = uid. The layer shader gets the parent chain's matrix (`pm0`, `pm1`); `localToWorld` / `unrotate` go through `lyPM`.
- Copy drivers: `L.drv={key:{u,k}}`, 1:1 on the displayed value, same comp. `drvWire` / `drvMark` on every number field (Properties + timeline value fields).

## Vector shapes (src/vecpath.js, src/vector.js, src/vectorui.js, src/vectortool.js, src/patch_vector.py, test: `tests/wvector.js`, Magnus 2026-12-22)

- `L.kind='Vector'`. Every shape is an entry in `L.effects` with effect id `vshape` (above the effects, never mixed with them: `vcFixed(e)`), so keys, drivers, expressions, undo and saving work as for any effect value. `vshape` is not an effect: it has no renderer and is not in search.
- Any object with `effects`, `keys` and the transform fields can hold shapes ("host", `H`). Masks use the same tools and the same editor through `vcHost()`; never write a second pen or point editor.
- `vcW(H)` / `vcSM(H,e)` are perspective on a 3D layer: use `vcAp` (point), `vcInv`, `vcMul` and `vcBy` (a move on the screen as a move in the shape), never the six numbers.
- A path is `{c: closed, p: [[x, y, inX, inY, outX, outY, feather], ...]}` (vecpath.js) and is never changed in place. One keyframe holds the whole path (type `vpath`). An edit that adds or removes points goes through `vcPathAll`, which does it in every key.
- Order for a shape: form, round corners, Combine, Offset path, Trim path, Repeater (`vcGeo`, cached). Add, cut and offset use Clipper (`assets/vector/`), fills are non-zero.
- `vcUpdate` draws each changed Vector layer at screen size into `L.tex` before a paint; `boxOf(L)` is what the handles, the outline and snapping follow. Use it instead of `0,0,L.w,L.h`.
- Scale handles (Magnus 2026-12-23): a corner follows the pointer, X and Y each by itself; an edge changes one axis; Alt (before or during the drag) scales both by the same factor. Shift does nothing. An axis the anchor lies in line with stands still. The anchor moves only with Alt held and the pointer on it (`gizmoAt(x,y,alt)`); there it wins over a handle, and Alt anywhere else is an ordinary press. Test: `tests/whandles.js`.
- Small on screen (Magnus 2026-12-23): `gzFit(corners)` says how much of the handles a box has room for; drawing and `gizmoAt` both ask it, so nothing hidden can be grabbed. Tiny = only `gzFrame`, at least 16 px, and `hit` catches the layer in that frame.
- `gizSel()` is what the transform handles act on: the layer, or a stand-in for the picked shape(s) or points.
- Keys (approved): P = Pen, A = Direct selection, V = Selection, all in the viewer. Commands: `tool.*`, `shape.*`, `layer.new_vector`.

## Masks (src/mask.js, src/maskui.js, src/patch_mask.py, tests: `tests/wmask.js`, `tests/wmask2.js`, Magnus 2026-12-20 and 2026-12-22)

- `comp.masks = [M]`. A mask is its own data and shared: any effect points at it with `values.mask = M.uid`. The Mask effect cuts its layer at its place in the list; every other effect works only inside the mask in its Mask field.
- `M` is built like a layer (parent, transform, `effects` = its sources, `keys`), so the shape editor, keys, parenting and undo take it as they take a Vector layer. Shared: the sources, their mode and their keys. Local, on each user: `mask_feather`, `mask_expand`, `mask_invert`, `mask_op`.
- Never change `comp.masks` in place: make a new array. The next undo step takes the difference along by itself (`mskTake` in `stepPush`). A change that only touches masks: `mskStep(label, fn)`.
- Drawing: an effect in a layer's list is rendered through `mskRender`, never `RENDERERS[...]` directly. `mskSig` belongs in every key that caches the result. A new effect gets the Mask field without doing anything.
- A new kind of source: a `sh_form` in `VC_SRC` (vector.js), its values in `vcParams`, and its picture in `mskItem` (canvas) or `mskTex` (GPU). A source that reads another layer goes in `mskSrcOf`, so that layer is drawn first, also when it is hidden.
- Painting (`tests/wmask3.js`): while a mask is active, Brush and Eraser (brushtool.js) paint in it, through `mskPaintAt/In/Done`. The source is `sh_form:'brush'`, its strokes are ids in `sh_ids`, Trim start / end say how much is painted. In mode Add the eraser also takes away what lies below in the list (`mskWipes`). Code that collects stroke ids must count `mskPaintIds()` too, or the clean-up deletes them.
- Adjustment layers have no picture to cut: their Mask effects go into the mix with what lies below (`mskAdjust`).
- Drawing on a picked layer = a new mask that follows it. While an effect with a mask is picked, drawing adds to that mask. Copies of a layer get copies of the masks that follow it. No keys. Commands: `mask.*`.

## 3D layers and cameras (src/space3d.js, src/patch_space.py, test: `tests/wspace3d.js`, Magnus 2026-12-23)

- 2.5D: a 3D layer is a flat picture that stands in space. `L.d3` = the 3D switch in Transform; it adds `az pz sz rx ry`. Off keeps the values. Adjustment layers and sound are never 3D. x right, y down, z away from you, in comp px.
- A camera is a layer: `kind:'Camera'` with `focal` (mm on 36 mm film), `lookAt` / `focusOn` (layer uid), `dof`, `focus`, `dofAmt`. The topmost camera at the playhead is the view (`c3Active`); none = a still 50 mm camera in front, where depth 0 is exactly the 2D picture. An inner comp uses its own camera.
- Every 3D layer has one 3x3 matrix, `c3H(L)`: layer px to the picture, in perspective. Use `localToWorld`, `worldToLocal`, `cornersOf`, `aabb`, `inside`, `hit` as for any layer: they answer in the picture for 3D layers too. `c3Anc(L)` = the anchor on screen, `c3World(L)` = where it stands in space, `c3Mag(L)` = how large it is drawn.
- A new layer value that is only for some layers: say so in `c3Has(L,group)`. It decides the rows in Properties, the timeline and the value search. Z has key groups of its own (`position_z`, `rotation_x` ...); keying Position, Scale or Rotation as a whole takes them along (`c3KeyAll`).
- Drawing: `c3Stack(zoom)` gives `drawStack` its order. 3D layers next to each other are sorted by distance and cut where they cross; a 2D or Adjustment layer between them starts a new group. New drawing code for a layer must work for a piece of it (`it.pts`).
- Only part of the layers (`lyAdjustAhead`): set `lyCut`, never shorten `layers`, or the camera above goes missing.
- Depth of field is one Gaussian blur per layer, last in its effects (`c3Fx`).
- The free 3D view (`c3FreeNow()`) is a way of looking: not saved, never an undo step. It shows only 3D layers and cameras. What belongs to the flat picture (guides, rulers, drawing tools) is off there: need `flatView` in cmdneeds.js.
- Moving: `c3Begin` / `c3Op`. X, Y, Z are the comp's axes; an axis that points straight at you is dragged up and to the right.
- Paint on a 3D layer (brush) makes a 3D paint layer in the same plane, with the layer as parent. `c3Warp` puts a flat canvas over the viewer in perspective (onion skin).
- A mask that follows a 3D layer lies in its plane (`c3On(M)`, `vcW(M)`). On the layer it follows its picture is made flat, with `vcFlat`.
- One layer seen on another (a layer input in Nodes, a layer as a mask source, a mask on another layer than the one it follows): `c3Rel(A,B)` gives A's px on B's, in perspective through the camera, or null when neither is 3D. Draw with `ng_layer` + `ngOnto(m)`, which takes 6 or 9 numbers. A mask from another plane is drawn flat first and laid on (`mskPlane`).
- Keys (approved): Num 0, Shift+middle drag, Ctrl+Alt+Num 0, Z during G, R and S. Commands: `layer.new_camera`, `layer.three_d`, `view.free_3d`, `view.camera_here`.

## Markers (src/markers.js)

- Marker = `{id, f, d, name, color}` (`d` = length in frames). Comp markers: `comp.markers` (comp frames, in the ruler). Layer markers: `L.markers` (frames from the clip start, move with the clip). Arrays are replaced, never changed in place, so undo keeps the old one.
- Shift+M adds (over the ruler = comp, else selected clips under the playhead, else comp; a marker already there is selected). Click selects, drag or G moves (Ctrl snaps), X/Delete deletes, F2 or double-click the name renames inline, double-click the marker = playhead, drag the end handle = length, right-click = menu.
- Commands: `marker.*` (go to…, next, previous, select all, colour, Start/End from marker, delete all). Test: `tests/wmarkers.js`.

## Renaming (src/rename.js): one inline field for every name (rule for every agent)

- Double-click a NAME = rename it where the text stands, left aligned. Double-click the rest of the thing keeps its own meaning. Enter, Tab or a press outside keeps, Esc cancels. Never a dialog, never your own input.
- New thing with a name: `InlineName.kind('thing', {get(id), set(id, name)})` and `InlineName.mark(el, 'thing', id)` on the element that shows only the name (or `data-rn="thing:id"` in an HTML string). F2, menus and commands call `InlineName.open('thing', id)`. `get` returning null = cannot be renamed now.
- Several selected: renaming one of them renames them all (same name; `#` = a number, `Sky ##` = Sky 01, Sky 02), Backspace resets each to its own original, always ONE undo step. A kind where several can be selected gives `picked()`; menus put `...InlineName.numberItem('thing')` after Rename…, the command is `name.number`. Renaming a name that is not selected changes only that one. Test: `tests/wseveral.js`.
- Reset: hover a renamed name + Backspace = the original again (`InlineName.reset`, command `name.reset`). A new kind gives `obj(id)` (its first name is kept there as `name0`) or `orig(id)` when the original is known (effect type, `T1`). A name on a value row's label in Properties resets the value, not the name.
- Kinds: layer, fx, track, marker, comp, media, bin, smart, graph (also a group), input, output, frame, layout, folder, swatch. A comp and its media item share one name (`compNamesSync`).
- Tests: `tests/wreset.js` (Backspace) and `tests/wrename.js` (`node wrename.js timeline props comp media nodes text shell`).

## Colour (src/colorprofiles.js, src/color.js, test: `tests/wcolorprofiles.js`; rule for every agent, Magnus 2026-12-22)
- ONE list of profiles, `ColorProfiles` (names, curves, matrices, what a file says about itself). Every panel reads it; never write a second list or an own conversion.
- The whole project is linear light with Rec.709 primaries, unbounded: no choice per comp. Layers go into `SCENE`, an RGBA16F picture, linear and PREMULTIPLIED, transparent where the comp is empty. `sceneBegin()`, then `drawStack`, then `sceneShow()` = the only pass that turns it into screen colours.
- New drawing code (masks, brush, 3D) writes linear premultiplied light into `SCENE` and never to the screen before `sceneShow()`. Handles, outlines and guides are drawn after it, in plain screen colours. Nested comps draw the same way: `SCENE` is their own picture meanwhile. `L.fxOut` is linear and premultiplied too.
- `drawStack` runs with the layer shader and its corner array bound: a pass inside it that needs other state puts it back, or copies with `blitFramebuffer`.
- A layer's own texture says how it is stored: straight sRGB by default, `L.txPre` = premultiplied sRGB, `L.linTex` = linear premultiplied. `L.cp` = the profile of its media ({pick, file, tag, soft}); replace it, never change it in place, undo compares it.
- A picked profile (`pick`) beats the one read from the file. A log clip gets normal colours at once, and its light above white rolls off softly unless Soft highlights is off or the comp's view is HDR.
- The view (Standard, AgX, HDR PQ, HDR HLG) is `viewTransform` on the comp; the viewer header names it only when it is not Standard. The comps inside keep out of it. HDR in the browser is a dimmed preview, not real HDR.
- The profile of an output file is chosen in Render, which comes after the real app is built (Magnus 2026-12-23). Nothing for it is in the code yet.

## Expressions (src/expr.js, src/exprlang.js, src/patch_expr.py)

- A value row (the same groups as keyframes: position, scale, rotation, `fx.<uid>.<pid>`…) can have code: `L.exp={group:{src,on}}`. Replaced, never changed in place, so undo keeps the old one.
- The layer always holds the values WITHOUT the expression. The result is put on only while painting (`exSwapIn` / `exSwapOut`). Ask for the shown value with `exVals(L,group,frame)`, `exView(L)` (a whole layer) or `exGet({u,k})`. Never write a result back to the layer.
- Language: JavaScript with After Effects names, read by the small interpreter in `exprlang.js` (no page globals, step limit). Has time, value, wiggle, loopIn/loopOut, valueAtTime, key, ease, linear, random, thisComp.layer("…"), effect("…")(…). The real app gets a real engine; keep the names.
- An error or a circle shows the plain value and the message on hover of the code line. Renaming a layer follows into the code. An expression replaces a driver on the same row, and the other way round.
- Commands: `value.expression`, `value.expression_toggle`, `value.expression_bake`, `value.expression_remove`. No keys. `=` typed first in a number field opens the code line. Test: `tests/wexpr.js`.

## Text layers (src/textfont.js, src/textanim.js, src/text.js, src/patch_text.py)

- `L.kind='Text'`. The text and its values are `L.effects[0]` = effect id `text`, always first, never listed or removed. A Text Animator is the effect `text_animator`. Neither has a renderer, so keys, drivers, expressions, undo and saving work as for any effect value. `noShell` = no Blend; the animator has only Amount.
- `textfont.js`: fonts (built-in Google Sans Flex, installed fonts, font files), shaping with HarfBuzz (`assets/text/`), lines, caret. A project stores family + style + PostScript name + axes, not the file. Used font files are cached in this browser (IndexedDB). A missing font keeps its name and is marked. Font axes are the values `ax_<tag>`.
- `v.spans` = `{a,b,k,v}`: a value on part of the text. Set through `txPut`, read through `txGet` / `txStyleAt`.
- Every paint `txUpdate` lays out, animates and draws changed text layers at screen size into `L.tex` (premultiplied sRGB, `L.txPre`), with a margin `L.txg` for letters outside the box. Effects run on top. `L.tw` = the width the anchor belongs to; `ax` and `tw` always change together.
- `textanim.js`: values (`TXA_VALS` + font axes) and a timing (`stagger`, `range`, `wave`, `wiggle`) that gives each unit a weight. New value: add it to `TXA_VALS`, use it in `txAnimate`, add an icon.
- Key: T (approved). Commands: `text.new`, `text.tool`, `text.edit`, `text.load_font`, `text.animate_*`, effect Text Animator. Tests: `tests/wtext.js` to `wtext5.js` (`TXFONT` = a variable font file for wtext3).

## Paint layers and the brush (src/paintstroke.js, src/paintlayer.js, src/brushtool.js, src/patch_paint.py)
- `L.kind='Paint'`, built like Text: `L.effects[0]` = effect id `paint`, `fixed` (never removed, copied, moved or listed; ask `EFFECTS[id].fixed`, never compare with `'text'`). `start` / `end` (0-100 %) are ordinary keyed values: how much of the drawing is painted, strokes in painted order.
- A stroke is data and never changes: `{id, erase, size, hard, op, flow, color, pts}`. It lives in the browser's IndexedDB (`create.paint`); the project holds only ids in `values.drawings`. Undo, copies, split clips and nested comps therefore share strokes. Strokes no project uses are cleared when a project opens, a day after they were made.
- Drawings in time: `values.drawing` is keyed as `fx.<uid>.drawing` with `'@n'` values, which `keyValue` holds instead of blending. Its keys are the marks on the clip (`.tl-key.drw`), and the timeline's own key code moves, snaps, deletes and undoes them. `pdAt(L)` = the drawing that shows, `pdWhere` = the one a new stroke goes on (auto key on: a new empty one per frame; the eraser takes a copy).
- To draw strokes anywhere else (a mask, a thumbnail): `Strokes.pic().draw({ids, w, h, k, gx, gy, start, end})` gives a canvas. Keep one `pic` per place.
- A stroke goes through `pdStep`, one undo step with the layer or drawing it started. The layer is taken in the viewer only on its paint (`lyHit`).
- Keys (approved): B, E, and while one of them is the tool Shift, Alt+click, Alt+right-drag, Ctrl+right-drag, right-click. Commands: `paint.*`. Test: `tests/wpaint.js`.
