# 28. The time of a clip is points between the clip and its film

Accepted, 2026-12-26. Magnus asked for the best way to change the time of clips and sound, tried a prototype five times over and
said to build it as it is. (M) = decided by him, the rest is ours.

## What it is for him

One row called Time under the clip, and no other view (M). Up is later in the film. Each part has its speed as a number in the middle
(M). Slower, faster, still, backwards and jumps are the same line lying in another way, so there is nothing to choose between.

## How

- `Layer::time` is a list of points, each with a time in the clip and a moment of the film, both in seconds. No points = as it was
  filmed, and nothing is saved. `Layer::source_time` is the one place that asks it; picture, sound, waveform, cutouts and expressions go
  through that, so what is seen is what is exported.
- A point can be soft: the speed goes over from one part to the next around it. It never moves anything outside its own piece, so a clip
  is as long with it as without. Handles as on easing were tried in words and dropped (M).
- A trim changes only `span` and `source_start`. Points outside the clip are kept, so it can be let out again.
- When the time changes, keyframes, markers and volume stay on their moment of the film (M). Masks and drawings go along when they
  follow the clip, as when it is moved. Graphs go along when only this clip uses them.
- Selection stops at the next clip on the track, Ripple moves what comes after (M).
- A picture is found by `Layer::picture_time`, not `source_time`: backwards, the moment where a stretch begins is the end of its first
  picture, so without it one is shown that was never in the clip.
- Points that are new get numbers the clip has not had (`ClipTime::unlike`): keyframes find their place by those numbers.
- A picture between two of the film is the nearest one. Making new ones between is for later.

## Sound

The pitch follows the speed. He wants to choose per clip between that and a kept pitch (M); the second needs a library and his ears,
and is a part of its own. What stands still, or goes faster than 16 times, is silent.

## What to know

- "The first frame that shows this moment" has several answers when a film goes back and forth: `ClipTime::first_time` takes the first.
- Expressions still get `startTime` as if the clip was played as it was filmed.
