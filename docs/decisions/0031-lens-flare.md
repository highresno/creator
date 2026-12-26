# 31. Lens Flare: light traced through real lenses

Accepted, 2026-12-26. Magnus asked for flares that feel real and not fake. He tried a prototype, answered two cards (weak at first, as in
photos; one reflection can be changed by itself, from the first version) and pressed Bygg on the summary.

## What it is for him

One effect. He drags the light in the picture, also outside it, or lets it follow an Empty or another layer. Layers in front hide it.
A click on a reflection picks it, and then its Strength, Colour and Hidden are in Properties. Lens is a real lens, not a preset.

## How

- **Lenses** are lists of glass surfaces from expired patents (`app_lens::design`): a Double Gauss, a Sonnar and a Heliar.
  Each pair of surfaces that light can bounce between is one reflection. A bundle of rays goes through the glass for each, for nine
  colours (Hullin and others, 2011; written from the paper), and what comes out is drawn as a net. So shape, colour, cut edges
  and how each one moves come from the glass. Nothing is a drawn picture.
- **Anamorphic** puts two cylinders in front. The streak then comes out by itself.
- The rays are traced on the processor (`Flare::plan`, a few ms, kept while nothing changes) and drawn on the graphics card. A reflection
  that comes out as a thin line gets more rays, or it would jump when the light moves.
- **Place:** the middle of the layer is the middle of the lens (for an adjustment layer, the middle of the comp), and its longest side is
  36 mm. Light is added in linear light, and rolls off towards white as on film.
- **Follow** takes the place of a layer through the camera, so what is behind the camera gives no flare. Far away uses only the
  direction, for a sun. A 3D track that makes a camera and Empties works with no more code.
- **Hidden by layers:** the visible layers above it, with Normal blend, are drawn in a small picture around the light, and the share of
  the light that is left is its strength. In space, only what is between the camera and the light counts. A mask or roto
  hides it as a cut-out layer above. An Empty is not seen, so where it lies in the timeline says nothing: then it is what lies above the
  flare's own layer that hides it, and in space what stands nearer. A flare on a layer in front hides nothing.
- **Hidden by film** looks at how bright the film is where the light is. It is OFF at first: on a dark place or a black solid it would
  leave nothing, and he would think the effect was broken.
- **One reflection** is saved by the lens and its two surfaces (`reflection.gauss.3-7.strength`), so it follows the reflection as the light
  moves, and each lens keeps its own. Only what he has changed is in the project and the timeline (`Project::prop_or_new`).
- **In the viewer**, while the effect is picked: the light first, then a shape in its mask, then reflections. Shift and Ctrl add layers as always.
- It is no node: a graph has no layers above it and no place in the comp.

## Tested

Pictures beside the prototype for four setups. That nothing jumps as the light moves, that a layer half over the light takes half, layers in
space on either side of it, the film's own brightness, far away, one reflection hidden. In the window: search, drag, pick, hide.

## Limits

- It is drawn where its layer is. On letters or a shape it is only on them; for the whole picture it goes on the film or an adjustment layer.
- Speed in 4K and the look on his own films need his PC.
- Layers with another blend than Normal, and adjustment layers, do not hide the light.
- It does not find lamps in the film by itself. That was left for later.
