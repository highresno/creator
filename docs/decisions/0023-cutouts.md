# 23. The roto brush: open models in a helper of their own, and the result kept on the disk

Accepted, 2026-12-26. Magnus asked for it ("Bygg den inn du") after the research, and said that it is for his private use.

## What it is for him

He paints roughly on a person or a thing. It is found, and followed forwards and backwards through the part of the clip that
is used. A stroke on another frame puts right what comes after it, away from the first stroke. It is one more kind of part in
a mask, so all that masks can do works with it: feather, expand, several of them, on any layer.

He sees it as a thing of its own (his choice, 2026-12-26): an effect called Roto brush, with its values at once and a padlock on its row.
`Project::shown_as` says when that is: the mask has cutouts of different films, what is put right by hand, and nothing else. With a
drawn shape in it too it is a mask with a list of parts. After a cut both halves of the clip share a mask with one cutout for each.

## How

- The part (`cutout`) holds the layer of the film and the strokes: frame of the film, in or out, size, points in pixels of the
  film. The result is NOT in the project. It is worked out from the film as it is on the disk, before any effect, and kept in
  the folder `cutouts` beside the settings. Its name there is made of the file, the strokes and the versions of the models, so
  undo finds the old one again. All of it may take 100 GB; then the ones not used for longest go, and can be made again. **Lock** (`frozen`) keeps
  a copy that never goes by itself, and locks the strokes.
- **Worked out again from the playhead** (`HintRun`), forward or back: it begins with what was there, put right by hand or not, and changes
  only the frames up to the nearest one where something else begins, or the end of the clip. The last run that covers a frame counts there.
  The strokes from before the first run are still followed as one line from the first stroke; as long as there is no run, names on the
  disk are as they were. After the first run, or on a frame put right by hand, a stroke is a run of its own.
- **Put right by hand** is a part of the mask of its own (`fixes`), painted with the brush and the eraser. Each stroke is there for the one
  frame he sees: two keys in the drawing, the second with what showed before. He pulls the second one to make it last. It lies over what was
  found, never in it, so it is free also when the cutout is locked, and nothing is worked out anew because of it.
- **Follow:** SAM 2.1 base+. It sees every frame at 1024 x 1024 and remembers the ones before it.
- **Edge:** `hair` = MatAnyone 2, over time, for people and what is blurred by moving. `soft` = ViTMatte, frame by frame, for other
  things. `sharp` = what was found, with nothing more.
- Worked on with at most 1920 on the longest side, and made larger with the picture. More takes more memory than 16 GB.
- **The helper** is this same program, started a second time with `--cutout-helper`. It gets jobs in lines on its standard input. When
  the card is out of memory or the driver falls over, only the helper goes; the next try gets a new one. When it has had nothing to
  do for 90 seconds it ends, and the card is free. It rests while he plays, unless an export waits for it.
- **DirectML, not CUDA:** one library of 13 MB and one of Windows, against more than 2 GB for CUDA, and no version of it to match with his
  driver. CUDA may be quicker. Then only `model/net.rs` and the list in `fetch.rs` change.
- **Fetched the first time,** about 540 MB for one kind of edge, each file with its version and its SHA-256 in `fetch.rs`. Nothing of it
  is in this repository, which anyone can read, or in the app.
- `app_frames` stores the frames. It knows nothing of cutouts: the next thing that takes long for each frame of a film uses it too.
- Before a frame is ready the layer is shown as if the part was not there while he has the tool, and an older result of the same frame
  stands until the new one comes. An export waits for the right one, and says so when it can not be made.

## Only for private use

MatAnyone 2 has the S-Lab licence: not for paid work. If that changes, `hair` must go or get another model; the two others may stay. For
ViTMatte the code and the weights are free, but one of the sets it learned from (Adobe's) is not for paid work. People do not agree on
what that means.

## Limits

- Not in it: finding by words, several things at once, taking the colour of the background out of the edge.
- The strokes are on the film, not on the layer: a clip that shows the same film with the same mask has the same cutout.
- What is put right by hand is in the time of the comp. It goes along when the clip gets another speed or is turned around
  (`edit/fixes.rs`), but what fell on one frame together is one then.
- Only what is inside the range of the comp is worked on, unless he stands outside it.
- A cut in the film itself is followed over, as if it was one take. Cut the clip there first.
- With a sharp edge, what the model is in doubt about can be half there. One more stroke settles it.

## Tested

`CUTOUT_TEST=<folder> cargo test --release -p app_cutout` and `-p video_app --test window cutouts` run the real models on Linux, on the
processor. Without it, only what needs no model is tested. The folder has:

- `runtime/libonnxruntime.so` 1.24.4, from the Python package `onnxruntime`.
- `models/`: the files named in `fetch.rs`.
- `film.mp4`: a film of 960 x 540 with 50 frames. Here it was "bed" from the examples of SAM 2.
- `follow.npy`, `hair_mask.npy`, `hair.npy`: what the originals in PyTorch give for it, as numbers of 32 bits. Follow: the first 14 frames as
  256 x 256, after two clicks at (210, 350) and (250, 220) on the first. Hair: a mask for the first frame, and the first frames after it.

Measured 2026-12-26: 98.6 to 99.8 % the same as the original in the following, 0.0003 off in the hair.

Tried on GitHub's Windows, 2026-12-26: everything is fetched, checked and unpacked, ONNX Runtime and DirectML open, and the models run on the
processor there. That machine has no graphics card, so NOT tried: the models on DirectML, how fast they are and how much memory they
take on his card, and what comes out of them there. All of that needs his PC.
