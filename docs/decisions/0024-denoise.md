# 24. Denoise: our own, in time first, on the numbers of the camera

Accepted, 2026-12-26. Magnus asked for "the best version" after the research, and pressed Bygg on the summary.

## What it is for him

An effect on a film: Strength, Colour, Detail, Frames, and the Mix all effects have. It finds the noise by itself. What he sees
when he stands still is what the export gets.

## How

- **On the numbers the camera wrote,** as brightness and two colours, before the curve makes them light and before soft highlights.
  In a log picture the noise is nearly the same from dark to bright, and where it is not, that is measured. So it comes before
  all other effects (`schema::FIRST`), is no node, and only goes on layers that show a film from a file (`schema::ON_FILMS`).
- **The noise is measured** once for each film, in four places of it, with the frame after each: how much for 16 steps of brightness,
  and how it is spread over fine and coarse. Two frames laid over each other show noise where one alone also shows detail; the
  smaller answer of the two counts. It never changes from frame to frame, so the strength does not go up and down.
- **Other frames first.** Up to four each way, from the FILE, not from the comp. Each square finds where it came from, from coarse
  to fine, and only counts as much as it looks the same, measured against the noise. When only about a tenth of a whole frame fits, it is
  another take and does not count: nothing comes across a cut.
- **Then what is left,** within the frame, in four sizes, coarse to fine: similar small patches averaged, then what stands out from the
  noise kept. Detail decides how much of this there is for brightness. For colour it is always all of it.
- **Neighbours are always frames of the file as it is on the disk.** Two layers of the same film share all of it.

## So that it can be played

- 4K may be too heavy to clean live. `app_denoise` therefore makes clean copies in the background: at most 1920 on the longest side,
  ProRes 422 HQ, 48 frames in each file, in the folder `clean_copies` beside the settings. Made from the original, those near the
  playhead first, when the project has stood for two seconds, and never while he plays, drags, or makes a film.
- The numbers in a copy are divided by 1.1: cameras write brighter than white. The picture gets its curve and colours when it is read.
- The name is made of the file, the four values and `CLEANED`. **Raise `CLEANED` when the picture would look another way.** Undo finds
  the old ones again. They may take 100 GB; then those not used for longest go. When what the project uses takes all of it, or the
  drive has less than 20 GB left, no more is made, and the rest is cleaned live.
- Not made for values with keyframes or code, nor for films with something see-through in them. These are cleaned live.
- An export never uses a clean copy, nor a light one.

## When he stands still

After 150 ms at the same frame the viewer reads the film itself (`Purpose::Look`), so the noise is that of the original and not of the
light copy, which has less. It has its own part of the memory; when that is too small, as with 8K, he sees the light copy cleaned. Until all the frames are here he sees the next best.

## Instead of

- **av-denoise and other libraries:** young, or for another graphics system, and none of them knows the noise of a log picture.
- **AI models:** heavier, and most are not for paid work or change skin and fine detail. Can come later as a choice of its own.
- **Working after the curve:** the noise then differs with everything he does to the picture.

## Tested

Against films where the noise was put on by us, so that the right answer is known. Brightness, in decibels, higher is better:

| Film | With noise | Cleaned |
| --- | --- | --- |
| A face, much noise | 36.4 | 44.6 |
| Dark red and shiny metal, much noise | 33.6 | 44.0 |
| Fur, much noise | 40.3 | 47.5 |
| Dark red and shiny metal, little noise | 42.1 | 48.5 |

## Limits

- Not tried on films from his Sony, nor for speed on his graphics card.
- Not on adjustment layers, on comps inside comps or on pictures from the 3D program.
- What turns or changes size quickly is only cleaned within the frame.
