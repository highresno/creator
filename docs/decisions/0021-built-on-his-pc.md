# 21. Experimental is built on his PC

Accepted, 2026-12-26 (Magnus pressed "Bygg"). It changes the third point of note 14 and takes the place of note 19 when he
has run `setup.ps1`.

- He sits at the PC and waits for a change. Through GitHub it takes a quarter of an hour, most of it tests. On his PC only
  what changed is built, as in his app Reference: in the ordinary app, on his own work, from the same button.
- `setup.ps1` puts the project beside the program: `build\src`, with `build\tools`, the video library and `build\target`
  (about 10 GB in all). The app builds here when that folder is there and the channel is Experimental. Stable, and a PC
  without it, get the finished program from GitHub as before.
- The app asks `git ls-remote` every 15 seconds. The button lights as soon as something is pushed, before GitHub has tested it.
- How it is built lies in the project (`xtask/local.ps1`, then `cargo xtask local`), never in the app: a new Rust or a new
  library comes with the change that needs it. The profile is `quick`, the same as for quick builds.
- The tools are one packed file with its sum written down (gcc and clang for Windows). Nothing is installed in Windows and
  nothing asks for administrator rights. Rust gets one more toolchain beside those he has; his default stays.
- The video library can not be built there. `local_build.yml` puts it in the release `build-experimental` when
  its recipe is new. A push that changes the recipe can not be built on his PC until that is done, some minutes later.
- The commit is read in `video_app` only (`this_build.rs`). In a crate further down, every update would build all above it.
- When it does not build, he keeps his version, and can take the finished one from GitHub as soon as that has something new.
  A commit that did not build is never tried again by itself.
- Before every update the helper copies his work, when the old app has let go of it: `updates\before`, the last ten. No copy, no update. If the
  new version does not come up, the old one and that work come back together. An older version can not open a project with
  fields it does not know. What the new one wrote is kept in `after`.
- What he made in quick builds comes to the folder `projects` as projects of their own. Nothing of his is written over.
- `.github/try_local.ps1` does all of it on a real Windows: the setup, an update, one that does not build, one that falls over.

## What it asks of everyone who pushes

He has it seconds later, so nothing on GitHub stands between a push and him. The whole `cargo xtask check` is green before
the push, not after. A push that only GitHub's Windows can judge (paths, files that are open, the helper) is tried with
`cargo xtask windows` first.
