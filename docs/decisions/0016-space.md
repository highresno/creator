# 16. Layers in space

Status: Accepted (2026-12-24, decided by the thread that built it, from what Magnus decided about cameras and 3D layers)

**Decision.** A layer in space is a flat picture that stands somewhere: x to the right, y down, z away from who looks, all
in pixels of the comp. It turns around its own z first, then x, then y. Without a camera a comp is seen with a 50 mm lens
from where depth 0 is exactly the flat picture. The topmost camera at the playhead that is not muted films.

Where a layer ends up in the picture is still ONE `Mat3`, now with perspective (`Eval::layer_matrix`). The viewer asks
`App::seen_matrix`, which is the same or, when space is looked at from outside, as seen from there. That look is never
saved and never an undo step.

Neighbours in space are put in order by distance, and cut where they cross, with a tree of planes (`sorting.rs`). A flat
layer or an adjustment layer between them divides them. A comp inside a comp films with its own camera and is flat outside.

**Why.** Turning 3D on or adding a camera must not move anything by a hair, so nothing he made changes. One matrix means
that masks, effects, handles and hits need not know about cameras. Cutting real planes gives the right picture where
layers go through each other; a depth buffer would give hard edges and wrong see-through ones.

**So.** Never read `position` to find out where something is on screen; ask for the matrix. `Mat3::point`, `scale_at` and
`depth` are right in perspective, `turn_and_scale` and `flat` only without. Something behind who looks has no corners:
`App::layer_corners` gives `None` then, and `layer_outline` what is left of it. Cuts are drawn four times and averaged, so
a seam never shows; do not make a cut smooth by itself.
