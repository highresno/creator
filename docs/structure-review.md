# The structure, seen with fresh eyes

24 December 2026, before anything was tried on his PC. Layers, the one door, code names, undo, saving and the tests hold.
These are what is left, most important first. None is urgent and none moves a file. Take a row out when it is done.

| # | What | Why | How |
| --- | --- | --- | --- |
| 1 | A red push can reach `experimental`, and nothing stops a push to `main` | A new version is only published when all is green, but others build on a broken branch meanwhile | Protection of `main` on GitHub (his to switch on); a hook in the repo that runs `cargo xtask rules` before a push |
| 2 | `clippy::indexing_slicing` is off, about 96 places | A list with a missing place could close the app. Most are fixed arrays that can not | Crate by crate, `app_project` and `app_commands` first |

Done the same day, most of it with a rule in `xtask/src/rules/` so it does not come back: one place for the colour formulas, for
time between frame rates and for the data folder, the updater saves as safely as the rest, and no panel can keep an old
project.
