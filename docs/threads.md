# Who builds what

Each thread owns its files. Everyone may add rows to the shared lists (`labels.txt`, `COMPONENTS.md`, `deviations.md`:
git keeps both sides) and command families of their own. Small commits, rebased and pushed often.

A thread is done when every ledger row it owns has a test and is `not_verified` (or `open` with the reason), its pictures
have been held up against `reference/pictures/`, a pair of fresh eyes has read the change, and `cargo xtask check` passes.
Then it says in one message to thread 0 what others need to know.

## Second round, all at once

| # | Thread | Owns | Ledger rows |
| --- | --- | --- | --- |
| 0 | Window (the plan's own thread) | `video_app`, `app_panels/src/{shell,top_bar,search,playback}.rs`, new `settings`, `xtask`, the Windows build | `app.*`, `comp.*`, `area.*`, `edit.*`: comp tabs, comp in comp, docking and moving panels, layouts, clean view, settings, sound while playing, export window, messages, updates |
| 1 | Pictures of every layer | `app_render` except `effects/` and `graph*` | `blend.*`, `mask.*` in the engine, `rule.*` about pictures: text, vector, paint, films and images (YUV on the card, light copies, a cache that never waits), masks from every source, clip to layer, `thumb` with real pictures |
| 2 | Effects | `app_render/src/effects/`, `schema/effects.rs` | `effect.*`: every effect, its mix, blend and mask, each measured against numbers and looked at beside the prototype |
| 3 | Timeline | `app_panels/src/timeline/`, `time_cmds`, `key_cmds`, new `timeline_cmds`, `marker_cmds` | `timeline.*`, `time.*`, `key.*`, `km.*`, `marker.*`, `track.*`, timeline part of `tool.*`: trims, all edit tools, snapping, rows of values and keys, waveforms, value search, saved searches, layer groups, solo, markers, copy and paste, track order |
| 4 | Viewer | `app_panels/src/viewer*` except `viewer_tools/`, new `view_cmds`, `guide_cmds` | `view.*`, `guide.*`, `rguide.*`, `layer.*` that move layers: the gizmo, move, scale and rotate with G S R, anchor, snapping, rulers, guides, zoom keys, pointer and the round tool menu |
| 5 | Drawing in the viewer | new `app_panels/src/viewer_tools/`, `text_cmds`, `shape_cmds`, `paint_cmds`, new `mask_cmds` | `text.*`, `shape.*`, `paint.*`, `mask.*`, drawing part of `tool.*`: typing in the picture, pen, single points, shapes, brush, eraser, masks |
| 6 | Properties and every field | `app_panels/src/properties*`, `app_ui_kit/src/{fields*,rows,numbers,text_input,menu}`, `values.rs`, new `value_cmds` | `value.*`, `name.*`, `effect_name.*`, the rest of `layer.*`: colour picker, ramps, curves, fonts, pickers, drivers, the expression editor, renaming in place, dragging to a new order, right-click menus, sections, parent |
| 7 | Nodes | new `app_panels/src/nodes/`, `schema/nodes*`, `app_render/src/graph*`, new `node_cmds` | `nodes.*`, `node.*` |
| 8 | Media | new `app_panels/src/media/`, `app_media`, new `media_cmds`, `file_cmds` | `media.*`, `file.*`: import, drag in, bins, smart bins, thumbnails, missing files, light copies, colour profiles (`MediaItem` needs a place for them) |

Who needs whom: 4 and 5 agree on one list of tools (4 owns it, 5 adds its own). 5 draws with what 1 makes. 7 uses the
fields of 6 and the effects of 2, and may start with the graph and the engine. 3 uses names, reorder and fields from 6: until they are
there, leave a plain one and do not build a second. 0 is asked when something in `shell.rs` or `video_app` is missing.

## Third round, when the second stands

Camera and 3D layers (done; how: `docs/decisions/0016-space.md`). The Render panel (done; how:
`docs/decisions/0017-render.md`). The link to Blender (done; how:
`docs/decisions/0015-scenes.md`). The clean-up for duplicates (done 24 December).

All of it is built. What is left needs his PC, his films or his eyes: the `open` rows in `reference/ledger.tsv`, and every
`not_verified` row until he has used it. From here on a change is made by whoever he asks, in the files of its area above.
What the review of the structure left to do, in order: `docs/structure-review.md`.
