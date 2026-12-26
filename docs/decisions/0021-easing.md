# 21. Easing is a shape between two keys

Accepted, 2026-12-26. Magnus tried the prototype and said to build it, with presets of his own ("no presets" in AGENTS.md
is about effects).

- **Everything is a share** of the time and of the change (`ease.rs`): a key that is moved or gets another value keeps the
  shape, and any shape can be copied to any value. Handles were counted in the numbers of the value before; a step in
  `upgrade.rs` turns old files over, and they look the same.
- **Each key has its two sides** (`after`, `before`), so one that is copied or moved takes them with it. A spring or a
  bounce is one movement for the whole way to the next key and stands on the first of them (`swings`).
- **One curve for each number.** Position shows them as one until he picks X or Y. Hold is for all of them.
- **Between two equal values nothing moves**, whatever the shape is.
- **`Prop::ease` and `Prop::set_ease` are the only ones that know** how it is written down.
- **His presets are on his shelf**, for all projects. A preset is a copy: changing it later changes no keyframe.

Hard to undo: files with format 2.
