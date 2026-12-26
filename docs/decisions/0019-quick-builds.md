# 19. A change on his PC in minutes

Accepted, 2026-12-25 (Magnus pressed "Bygg"). Beside note 14, not instead of it.

- Note 21 takes its place for changes that are pushed: the app itself is then built on his PC. A quick build is still the way to
  show something that should not go to `experimental` yet.
- When he sits at the PC and says what should be different, the way through GitHub is too slow: the tests take most of it.
  `cargo xtask quick <name>` builds the program in the thread's own machine. The first time takes some minutes, a change
  after that under a minute. The thread puts the file on his PC, and he opens it.
- `<name>` is short and says what is new (`trim-edges`). One name for each thread, the same all the way.
- It never harms his work: a folder of its own, `%APPDATA%/video_app_quick_<name>`, that begins with a copy of what he has
  in Experimental, and a project he opens is a copy too. Only "Save as" writes where he says. What he does in it does not
  come back to Experimental.
- It has no update button and never replaces the app. It does not start or close by itself: he does that.
- Before it is handed over: `cargo xtask rules` (part of the command), and the tests of what was changed. The full
  check comes after he is content, and then the change goes to `experimental` as always. A quick build is never a reason to skip it.
- When he is away, there is no use for one.
- Not built on his PC: he would need a compiler, and the work is in the thread's machine already.

## How to hand one over

1. Copy the packed file (`<name>.tar.xz`) to `/mnt/project-files/quick/`.
2. `device_commit_files` puts it in `C:\Personal\Github\create-quick\`, in about 3 seconds. The limit is 25 MB a file.
3. `device_bash`, which is a Linux with his folder in `~/mnt/Github`: `tar -xf <name>.tar.xz` in `create-quick`. 7 seconds.
4. Check its SHA-256, then tell him which file to open. He closes the app or the quick build that is open first.

The number in the name of the program is new each time, because Windows does not let one that runs be written over.
Old ones stay there until he deletes them: do not ask for the right to delete, it covers his whole folder. A thread that
began while his PC was off may have no way to it, and then asks another thread to do 2 to 4.
