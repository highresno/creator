# 27. Paint is an effect, and a painting is a mask with colours

Accepted, 2026-12-26. Magnus asked that Paint can be muted, then that it works as Mask does in everything, "one system", and pressed
Bygg on the summary.

## What it is for him

Paint stands in the list of effects. What he paints is a drawing of its own in the comp, which several effects can show. It has
parts, a parent and a time as a mask has. The brush paints on the picked layer.

## How

- **A painting is a `Mask` with `paints` on.** It is not a kind of its own: so what a mask follows, copies, nesting, cutting, purging,
  moving in time, parts, users, names in code and the AI's references are the same code, and stay the same. `DrawnKind` in
  `app_commands` is the only place that tells which effect and which value belongs to which. `ThingKind::Painting` is there for the
  list of things a value may point at.
- **Only strokes can be in a painting.** Outlines and gradients have no colour there to paint with.
- **The picture.** `Stage::painting` puts the parts together on a clear sheet with the code masks use, in colour, and
  `effects::mixed` lays it on with the blend mode, Mix and mask every effect has. The eraser only reaches that sheet, never the layer.
- **A paint layer is an empty layer with a Paint effect.** When nothing lies below that effect and it is laid on as it is, it is drawn
  right where it is seen, as text and shapes are, and not by way of a picture: it stays sharp at every scale.
- **Masks and paintings move in time with the layer they follow** (`Edit::move_layer`), also in copies and in what is brought back.

## Left out

- **Old projects.** Format 4 takes the drawing off old paint layers and does not make an effect of it. He asked for that: he has no real
  projects yet. The files still open.
- **No node.** Mask has none either.
- **A drawing alone in Assets**, and a drawing as a part of a mask: later.
