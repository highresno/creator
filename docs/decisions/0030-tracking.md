# 30. Tracking: a layer that hangs on the film, and what is flat is followed beside fixed pictures

Accepted, 2026-12-26. Magnus tried the sketch and said "ser bra ut, vi bygger vi".

## What it is for him

He draws any shape on something flat in a film, and it is followed in both directions. Where it has slid away he pulls it into place, and
only what lies between that frame and the nearest good ones is followed again. Masks and layers hang on the track with their usual Parent.
Several shapes and places of his own are on the same track. What goes past is left out with any mask, also one that has a track.

## In the project

- In code it is a **trace**; "track" is already a row of the timeline. On screen it is called Track.
- It is a layer, `LayerKind::Trace`, whose parent is the film. So names, eyes, undo, copies and Parent work as for all layers. What is
  drawn on it are ordinary shapes (`Family::Shape`), and `spot` = one place of his own.
- Its value `trace` holds a `content::Trace`: the frame it was drawn in (`base`), the frames he has put right (`anchors`), what was found
  in the others (`found`, with how sure), and the four corners he has laid on it (`surface`). Frames are counted in the film's own rate, and
  places in its own pixels. A trace is therefore the same when the clip is trimmed, moved, slowed down or scaled.
- What was found IS in the project: it is a few numbers for each frame, and working out a picture then needs nothing from outside.
- The matrix of the layer is that of the film, and then from `base` to the frame that is seen. What is tied to it remembers the frame it was
  tied in (`tied_at`), and lies there as its own numbers say. So nothing jumps, and a Position on a layer that follows is still in pixels.
- Results that come later belong to the step that asked for them: `Store::fill_in`. They are no steps of their own, and undo of that step
  stops the work.

## How it is followed (`app_trace`)

- Nothing is compared with the frame before, so nothing adds up. Each frame is laid beside the nearest vouched for picture on each side,
  and the two answers are weighed by how near and how sure they are.
- The picture is straightened out first, and slow changes of light are taken out. Then about 260 small places are found again, forwards and
  back, and the movement that most of them agree on is taken (RANSAC). A place of his own counts as eight.
- `auto` takes the simplest movement that explains what is seen. A small thing that only drifts then does not begin to lean.
- When it is lost it goes straight across to where it is found again. A small picture of all of it is then laid everywhere around.
- A place he has nudged with the keys is exact and is never moved. One he has dragged is laid exactly after he lets go, when what is seen
  is close by.
- It runs on the processor. No model, nothing to fetch, and nothing with a licence.

Measured on films made here, at 640 x 360 with noise and a light that slides: middle 0.03, at most 0.08 pixels off over 40 frames. Real
films are not tried yet.

## Not in it

Several shapes that bend, the inside of a face, a camera in space (that has its own), a picture that is stabilised, and taking things away.
