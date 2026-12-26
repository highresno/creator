# 12. The window

Accepted, 2026-12-24 (decided by the thread that built it).

- egui draws the panels, on the same graphics card and through the same device as the engine. The finished picture is
  shown without being copied to the processor.
- Panels know no window: they get a `Desk` and draw. So a test can open the whole app without a screen
  (`crates/video_app/tests/window`), click in it and look at what came out.
- The engine has a thread of its own. The window asks for the newest picture and shows the last finished one meanwhile.
- There is no Save, as in the prototype: the work is there again next time. The app's own folder is `%APPDATA%/video_app`,
  a code name, with `last.create`, `autosave/`, `recovered/` and `log.txt`.
- Save project as gives the project a file. From then on it is written to that file when he leaves it: another project,
  New project, closing the app. What stood in the file before is copied to `earlier/` first (the last 100 are kept),
  since he never chose to write over it. A project without a file goes to `projects/` when another is opened. So New and
  Open never lose anything. Since 2026-12-26 they first ask about a project without a file, because he thought it was
  lost (`going.rs`). One with a file is still written without a question.
