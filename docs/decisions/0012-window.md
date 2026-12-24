# 12. The window

Accepted, 2026-12-24 (decided by the thread that built it).

- egui draws the panels, on the same graphics card and through the same device as the engine. The finished picture is
  shown without being copied to the processor.
- Panels know no window: they get a `Desk` and draw. So a test can open the whole app without a screen
  (`crates/video_app/tests/window`), click in it and look at what came out.
- The engine has a thread of its own. The window asks for the newest picture and shows the last finished one meanwhile.
- There is no Save yet, as in the prototype: the work is there again next time. The app's own folder is
  `%APPDATA%/video_app`, a code name, with `last.create`, `autosave/`, `recovered/` and `log.txt`.
