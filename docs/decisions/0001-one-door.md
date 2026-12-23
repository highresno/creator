# 1. One door into the project

Accepted, 2026-12-24. Decided by Claude; Magnus asked for a structure where new agents can hardly do it wrong.

`Store` hands out the only thing that can change a project (`Edit`), checks the result and keeps the old project as the
undo step. Kdenlive has undo as a habit, and code can go around it. Here such code does not compile.

A layer on a locked track can not be changed by anybody: `Store` refuses it.

Undo keeps whole projects that share their parts. A drag always starts again from the project before the drag, so nothing
adds up on the way. Measured: 3 ms for one step with 2000 layers on a slow machine, most of it the check.
