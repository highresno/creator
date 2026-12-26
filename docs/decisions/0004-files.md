# 4. The project file

Accepted, 2026-12-24.

One JSON file, readable by a person, with the format number and the app version in it. The names in it are the code
names. A new field needs a default and nothing more; an older app then says that the file is too new
instead of losing the field. Anything else raises `FORMAT`, adds one step in `upgrade.rs` and one
file in `tests/files/`. Pictures and video are never inside; the project points at them.

**Changed 2026-12-26: what took long to work out may lie in it too.** Magnus wants the finished roto brushes to follow the project,
inside its file (0023). A file with any is an ordinary zip file: `project.json` is the same text as before, not packed, and the rest
lies beside it (`boxed.rs`). A project without any is only the text. What lies there can always be made again, so nothing of it, missing
or broken, keeps a project from being opened or saved. The names inside never change. The autosave, the work from last time, the
earlier copies, those from before an update and what waits to be exported are only the text. A version from before this says that such a
file is damaged.

Saving writes beside the file, reads it back and then swaps, so a crash or a full disk can not ruin a good file.
