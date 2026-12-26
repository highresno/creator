# 17. Films come out of a panel of nodes

Accepted, 2026-12-24 (decided by the thread that built it). Changed 2026-12-26 by `0025-export-workflows.md`: what is said there
counts where the two differ. Magnus asked for a panel of its own called Render, built of
the same blocks as Nodes. The rest here is our choice, for him to look over.

- A setup is a `Graph` with `makes_files`. It is edited, drawn, copied and saved as every other graph. Nodes and Render are
  one canvas, `app_panels/src/nodes/`, shown twice; `NodeViews` keeps what each of them looks at.
- One Output (`file_output`) = one film. A comp comes in through `comp_source`. All picture nodes work between them.
- The first comp before an Output gives the length, range, frame rate, sound and colour view. Other comps begin together
  with it and are empty when they are over. The last frame of a range is part of the film.
- Another frame rate asks the comp for the moments between its frames. The sound keeps its speed.
- Another size draws the comp again at that size, it does not blow up a finished picture.
- Colour `auto` is Rec.709. HDR is chosen by hand.
- A film that exists is never written over unless that Output says so: the next one is `name_v002`. Two Outputs in the same
  queue never get the same file, whatever they say.
- A film is made from the project as it was when he asked. One is made at a time, the export window's before the waiting ones.
- Only ProRes, with alpha in 4444. A new format is one line in `FILM_KINDS` and a writer in `app_export`; until it
  has a writer it is not in the list.
- Render uses the keys of Nodes that he has approved, as it is the same canvas with the same commands. It has none of its own.
- No ready-made Outputs, as he wants no presets. An Output is duplicated instead.
- Comps dragged from Media to the canvas become Comp nodes, as films become Image nodes.
- Grey in Render: solo, showing a node in the viewer, pictures and times on nodes, pin, inputs and the library.
