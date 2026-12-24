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
