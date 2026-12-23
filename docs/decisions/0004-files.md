# 4. The project file

Accepted, 2026-12-24.

One JSON file, readable by a person, with the format number and the app version in it. The names in it are the code
names. A new field needs a default and nothing more. Anything else raises `FORMAT`, adds one step in `upgrade.rs` and one
file in `tests/files/`. Pictures and video are never inside; the project points at them.

Saving writes beside the file, reads it back and then swaps, so a crash or a full disk can not ruin a good file.
