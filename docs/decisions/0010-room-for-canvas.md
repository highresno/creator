# 10. Room for canvas types and workspaces later

Accepted, 2026-12-24. Magnus's long-term idea, for some time in 2027. NOTHING of it is built now.

The idea: what he makes is a still, a motion or an audio canvas, all in one project and used live inside each other, and
the type can be changed afterwards. How he works is a workspace: which panels and tools are in front. Never separate
programs: the same layers, effects, nodes, masks, keyframes, fields and undo everywhere.

Checked against what is built. Nothing stands in the way, so nothing was changed:

- A canvas is what the code calls a comp. The type becomes one field on `Comp`, with motion as what old files have.
- Size, rate and range stay in the project whatever the type is. A still shows no time, an audio canvas no picture. So
  changing the type is only that field, and going back loses nothing.
- Comps are already used live inside other comps, for picture and sound.
- The word he sees is only in `labels.txt`.
- Layouts and views are in `Shell`, never in the project. A workspace is a named layout there.

To keep it possible: do not ask "is there a timeline" or "is this for video" in the project, the commands or the engine.
Do not put what is open, zoomed or docked in the project. Do not make a tool that only one panel can use.

## One timeline, two ways of showing it

Also his thought, later the same night, and also not built now: while cutting he sees tracks with several clips each and no
keyframes; while animating he sees one layer on each row, called what the layer is called, with its keyframes. Going from
one to the other changes nothing in the project. Checked:

- **Keyframes follow the clip.** They are saved in the comp's time, and `Edit::move_layer`, the only way to move a clip,
  takes them along whether they are shown or not. Trimming leaves them alone, also those outside the edge.
- **The track belongs to the layer** (`Layer::track`), not to a row on screen. One row for each layer loses nothing.
- **What is in front is always decided** by `Comp::draw_order`: track, then time, then age. Both ways of showing it use it.
- To drag a layer in between two clips that share a track, that track becomes two: the clips above it and those below. That
  is one command on the project, and nothing moves in the picture. It is not there yet.

The last point is built since: see 0020.

So the timeline keeps two things apart: the list of rows (what is on each) and the drawing of rows. No code that draws or
hits a row may take for granted that a row is a track.
