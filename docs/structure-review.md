# The structure, seen with fresh eyes

24 December 2026, before anything was tried on his PC. Layers, the one door, code names, undo, saving and the tests hold.
These are what is left, most important first. None is urgent and none moves a file. Take a row out when it is done.

| # | What | Why | How |
| --- | --- | --- | --- |
| 1 | A red push can reach `experimental`, and nothing stops a push to `main` | A new version is only published when all is green, but others build on a broken branch meanwhile | Protection of `main` on GitHub (his to switch on); a hook in the repo that runs `cargo xtask rules` before a push |
| 2 | The formulas between sRGB and light, and the weights for brightness, stand in several `.wgsl` files, and as numbers in `thumbs.rs`, `carry.rs` and `blend.rs` | A correction in one place gives a picture that differs a little from the next | One shader part that the others include; the numbers from `app_color` |
| 3 | Turning a time in one frame rate into another is written out in `eval.rs`, `host.rs` in `app_expr`, `routes.rs` and `app_render/src/graph/` | Rounding that differs is a film that is one frame off | One function in `app_time` |
| 4 | The app's data folder is found in `video_app/src/main.rs` and again in `app_scenes/src/install.rs` | If one changes, Blender and the app no longer find each other | One function low down, used by both |
| 5 | `app_update/src/state.rs` writes its file in its own way | A crash in that moment loses which version he had | `write_whole` moved down a layer and used there too |
| 6 | `clippy::indexing_slicing` is off, about 96 places | A list with a missing place could close the app. Most are fixed arrays that can not | Crate by crate, `app_project` and `app_commands` first |
| 7 | A panel can keep a copy of the project that grows old. It can not change it | Shows something that is no longer true | A look at it in each review; a rule if it ever happens |
