# 14. New versions come by themselves

Accepted, 2026-12-24 (decided by the thread that built it).

- Two channels, one branch each: Stable = `main`, Experimental = `experimental`. No list of versions.
- `.github/workflows/windows.yml` builds the program and puts it in the release `build-<channel>` when the tests have
  passed on Windows. A build that fails a test never reaches him. Beside it lies `build.json`: commit, size, SHA-256 and the
  first lines of the commits, which are the release notes.
- Changed by note 21 for Experimental, 2026-12-26. The usual rule is that his PC builds the app itself. Not here: he would need a compiler, the video library takes minutes
  to build, and every change would take longer than fetching 60 MB. The repo is public, so nothing needs a login.
- The app fetches with `curl`, which is part of Windows, so it needs no network library.
- A running program can not write over itself. A copy of it does the change: it waits for the app to end, keeps the old one,
  puts the new one in its place and starts it. When the new one has not said "I am up" and is gone, the old one is put
  back, and that commit never comes by itself again.
- "I am up" comes when the app has lived for 4 seconds and has drawn his last project, or after 25 seconds when the
  picture is only slow. Before 2026-12-25 it was 4 seconds alone, so one that broke on his project was kept.
- Before the app closes everything is written, as when he closes it, so nothing is asked.
- Experimental has a folder of its own, `%APPDATA%/video_app_experimental`. The first time it gets a copy of what Stable has.
- Only a program built with `APP_CHANNEL` and `APP_COMMIT` has the button. One built by hand never replaces itself.
- `setup.ps1` puts the first one in place, with shortcuts.
