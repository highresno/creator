# 20. Layers that lie over each other on one track

Accepted, 2026-12-25. Magnus pressed Bygg for it.

A track is a folder of layers. Closed it is one row, as in Premiere; open it has a row for each layer, as in After
Effects. It is one timeline and one project: open or closed is only how he looks at it (`Session`), never saved with the
project and never a step in undo.

- **`Layer::place` says who is in front on a track.** The order is track, place, start, age. All are 0 as long as the order
  follows from time, so files from before look the same, and a project without overlap has nothing new in it. An older app
  says that a file with places is too new.
- **How a track is shown decides what a drop does** (`Lands`). Closed: the clip takes its time from all others there, as an
  overwrite in Premiere. Open: they overlap. Steps, copies and cuts by command go beside others on a closed track.
- **Closing never changes anything.** What is covered shows as a striped edge.
- **A place changes only when he moves a row.** Moving, trimming and cutting in time go through `Edit::keep_places`.
- **What is dropped between rows and would cover something splits the track** (`Edit::put_between`), so that every cut stays
  in sight when the track is closed.

## Edit and Composite

`Mode` (`app_commands/src/mode.rs`) only says what he sees from the start: which tracks are open, which rows of values
and the accent colour (`tokens::accent()`). The layouts are the same in all modes: Magnus tried a set for each and did not
want it. It is never in the project, and no command does something else because
of it: what a drop does follows from whether the track is open. The one exception is keyframes in the timeline. He cuts in
Edit and wants none of them there but those of the volume (`App::shows_value`), so what works on them is grey
(`mode::in_composite`) and those he had picked are let go. An AI has hands of its own, always in Composite. A third mode later, for sound or stills, is one more
variant with its colour in `tokens/accents.rs`; `Timeline::away` then needs
one place for each mode.

Hard to undo: files with places in them.
