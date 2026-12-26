# 29. Clean Matte: one effect that cleans whatever cut the layer

Accepted, 2026-12-26. Magnus asked for something like Key Cleaner in After Effects "but much better" for masks, roto, keys and
other alpha, answered two cards and pressed Bygg on the summary.

## What it is for him

An effect he puts after the mask, the roto or the key: Use, Clean, Hair, Contrast, Size, Feather, Steady, Edge colour, View. All that
changes something begins at 0. Contrast, steadying and edge colour are here and not on the roto, so there is one of each.

## How

- **It gets the layer uncut.** A mask multiplies the colours away. So the effects before this one are run once more without what
  cuts (`stack::Part::Whole`). What is the same in both is drawn once, because pictures have numbers of what made them.
  A Chroma Key is asked for its colours with nothing gone, so hair that comes back has no green in it.
- **Clean:** the matte is made smaller by the size and then grows back, but only along itself. A speck has nothing to grow from. Hair
  hangs on the head and stays. The other way round for holes. In a picture of at most 2048 texels.
- **Hair:** the colours that are surely in and surely out are spread over the band between, with how much they vary. Each texel is placed
  between the two in light, and what differs no more than the background does itself is background. Where the two can not be told
  apart the matte stays as it was. Then a guided filter (He) takes the noise away.
- **Hair with AI** (`matte_hair_by` = `model`): ViTMatte, the model of the roto brush for soft edges. It gets the layer uncut as he sees it, with
  what is surely in, surely out and to be found, always at most 1920 on the longest side however he looks at it. It is found once for each
  frame and kept in `cutouts/mattes`, at most 20 GB.
  - Its name there is made of all that went into the picture (`Texture::name`, beside the number a texture has on the card). That name is
    the same for a light copy and for the film, and can be worked out without reading the film (`Renderer::no_hair`), so what is missing is
    known at once. A change above the effect gives another name, and it is found again.
  - `MatteMaker` goes through the frames as an export does, the nearest first, when he has stood still for a second and nothing plays. Until an
    edge is there the quick one shows. An export waits, and says so when it can not be made.
  - It has a helper process of its own beside that of the roto brush, so neither waits for the other.
  - Not on an adjustment layer: there it stays quick.
- **Edge colour:** the colours in front and behind that together give what is seen, each like its neighbours, from a tiny picture to the
  whole one (Germer and others, 2020; written from the paper).
- **Steady:** the two frames before and the two after are cleaned the same way, through the effects before this one. Each square of the
  picture is looked up where it lies in them (the search of Denoise). Where it looks the same there, what those frames say counts, and the
  average of the half in the middle is taken: a hole in one frame goes, what trembles rests, and an edge that moves is not pulled
  behind. It comes after Hair and before Contrast. Values are those of the frame itself. An adjustment layer has only now.
- **Brightness** is what is known as Unmult: alpha is the brightest of red, green and blue IN LIGHT, and the premultiplied colours stay
  as they are. Over black nothing changes at all, and over something bright there is no dark edge. A mask's Layer part uses
  brightness as he sees it; that would leave a dark edge here. Hair and Edge colour are hidden then: nothing lies behind.
- It is no node: a graph has no layer to ask for uncut.

## Tested

A photo with a known answer and a rough mask made from it. Error of the alpha near the edge, in percent: mask 7.5, with Clean and Hair
4.7. Five other backgrounds: 7.4 before, 3.6 to 5.9 after; best on even ones. In the tests of the app: thin hair on green, holes, a strand
of one pixel, pictures on black.

With AI on the same photo: 3.3 where the quick one has 4.7, and 3.3 where it has 5.8 when Hair looks twice as far; no patches of background. Run it
with `MATTE_TEST=<folder> cargo test -p app_cutout --test matte`, with `runtime/` and `models/` as `0023-cutouts.md` says.

Steady: a round thing on stripes that goes three texels a frame, with a roto that trembles by up to two: less than half the error is left,
and a frame where the roto is gone is filled.

## Limits

- Steady draws the layer five times. Two of them on one layer: twenty-five, less what is the same.
- Not tried on his films, nor for speed on his graphics card. The model was run on a processor and on the software card of
  Windows, not on a real one.
- The model sees one frame at a time, and may flicker: that is what Steady is for.
- A mask that is only in the Mask field of another effect is not reached: that one has no layer of its own.
- Hair farther from the matte than Hair says, or longer than some 70 texels (Clean, in a picture of 2048), may be lost.
- A background with the colours of the thing itself gives faint patches.
