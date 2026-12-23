# 3. One kind of value

Accepted, 2026-12-24.

Transform, effects, nodes, text, shapes, masks and cameras all use `Prop` for a value and `ParamSpec` to describe it. One
address type points at any of them. So a field, a keyframe, a driver, copy, reset and undo are each written once.

`Prop` holds a list of animation layers although only one is used now. Blender had to rebuild its animation system, and
convert everybody's files, to get this later.

Positions in time are whole frames of the comp. Where a clip starts in its source is in seconds, because the source has
its own rate. Two comps with different rates meet through `Fps::convert`, which uses whole numbers and never drifts.
