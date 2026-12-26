# 23. A window of our own for files

Accepted, 2026-12-26. Magnus pressed Bygg for it.

Everywhere he chooses files or a place for one he gets the same window, drawn with the app's own building blocks. `rfd` and
Windows' own windows are gone. He wants the same window in his other apps, each with its own look, pins and folders.

- **Three parts.** `app_browse` reads folders and drives, orders names and moves files. It knows nothing about this app and
  has no word for the screen (`Trouble::code` is a code name), so another app can take it as it is. `App::browse` holds where
  he is and what is picked. `app_panels/src/files/` draws it.
- **The window never waits for a disk.** Folders, drives, pictures and what he does with files each have their threads. A
  drive that does not answer stays at the side and is shown as away.
- **Nothing is written over and nothing is lost.** One job after the other. A name that is taken is refused. To another drive
  goes a whole copy first, under another name, and only then does the old one go. What he deletes goes to the bin, or not at
  all. Tests touch only files they made themselves.
- **The project follows what is moved** (`Store::files_moved`), in all its steps of undo, and it is no step itself: undo must
  never bring back a place where the file is not. The file of the project follows in `WorkFile::follow`.
- **Windows moves nothing that is open**, not even the folder around it. `Files::hold` and `FileSounds::hold` close what the
  app has open there until the job is done. Who opens his files in a new place must do the same.
- **Pins.** Those of the project are in the project file, as steps of undo. Those of Create, the folders used last and how the
  window stands are in `view.json`.

Hard to undo: the pinned folders in the project file. An older app leaves them out.
