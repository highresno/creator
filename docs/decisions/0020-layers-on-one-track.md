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

Hard to undo: files with places in them.
