# 3. One kind of value

Accepted, 2026-12-24.

Transform, effects, nodes, text, shapes, masks and cameras all use `Prop` for a value and `ParamSpec` to describe it. One
address type points at any of them. So a field, a keyframe, a driver, copy, reset and undo are each written once.

Effects, shapes, text animators and nodes are all an `Item`: a kind from a table and values. Pointers from one thing to
another are always a typed id in a value, a driver or a field that `refs.rs` knows, so deleting and copying can not miss
one. An address does not name the comp, so a layer can move to another one.

A key has an id, so picked keys stay picked while they move, and one curve handle per number. Values with several mixed
animations (Blender's layers) were left out: nobody can make them yet, and one upgrade step can add them.

`Eval` is the only place that works a value out. Expressions plug into it, so the engine and the fields can not disagree.

Positions in time are whole frames of the comp. Where a clip starts in its source is in seconds, because the source has
its own rate. Two comps with different rates meet through `Fps::convert`, which uses whole numbers and never drifts.
