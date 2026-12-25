# 19. A change on his PC in minutes

Accepted, 2026-12-25 (Magnus pressed "Bygg"). Beside note 14, not instead of it.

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

How to hand one over: copy the finished file to `/mnt/project-files/quick/`, then with the tools for his PC to
`C:\Personal\Github\create-quick\`. The number in the name is new each time, because Windows does not let a program that
runs be written over. Take away the thread's own older ones, and all of them when the change is in `experimental`.
