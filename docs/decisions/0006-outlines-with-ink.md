# 6. Text, shapes and paint are outlines with ink

Accepted, 2026-12-24.

`app_text`, `app_path` and `app_paint` never make pixels. They give a list of `Drawn`: an outline, how it is filled or
stroked, a colour or gradient, and where it goes. The engine has one function that draws such a list, so text, a star and
a brush stroke are equally sharp at any zoom and in any export size. A soft brush is the exception: it gives round dabs
with a softness, because no outline has that.

Paths are one block, `app_path`, for vector layers and masks. A form (rectangle, star) stays numbers until he moves a
point. A path keeps the same points in all its keyframes, so a shape can never jump between two of them.

A text is one string with runs of style on top, counted in bytes. A run only holds what differs from the layer, so a change
to the layer reaches every letter that has no value of its own. Letters are shaped by `harfrust` and read by `skrifa`,
both plain Rust: the same text looks the same on every computer, with no Windows text system in between. The built-in font
is a file in the app.

Animators change letters before anything is drawn. How much each letter changes is counted from whole numbers only (no
random generator of a library), and a test holds one number of the prototype, so old projects keep their look.

Left out: joining all letters into one outline (each needs its own colour, blur and opacity), and text along a path (the
prototype has none).
