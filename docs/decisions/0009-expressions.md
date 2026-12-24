# 9. Expressions

Accepted, 2026-12-24. Decided by Claude after the research in the prototype.

**JavaScript with the After Effects words.** It is what motion designers and every example on the web use. The engine is
QuickJS-NG through `rquickjs`: small, ready in a few milliseconds, and it can be stopped. It has no way out: no files, no
network, no clock, no `eval`.

**The code is read before it runs.** `translate.rs` rewrites it with a real parser, so `position + [10, 0]` adds lists as
in After Effects, and every step in a loop is counted. `written.rs` finds the names in it.

**Names are saved as what they point at.** `thisComp.layer("Box")` is saved as `thisComp.layer(@0)`, with the layer's id in
`refs`. A word of the app is saved by its code name: `param("Radius")` is `param(@param.radius)`. A real `@` is `@@`. So no
new name, on a layer or in the app, breaks an expression. *Limit:* a name put together while the code runs (`"Box " + i`)
is looked up by the names of that moment, and can not follow.

**The same frame always gives the same answer.** Nothing survives from one run to the next: everything the code can reach
is frozen. `random` and `wiggle` count from the value's id and the frame. A clock would stop code sooner on a slow PC, so
work is counted in steps: 1,000,000 for a value and all it asks for. Five seconds is the last net, for a hang nobody
thought of.

**A circle is a fault for everything in it and everything that asks for it**, whichever value was asked for first. Code can
not catch it. 128 expressions can stand on each other; more is too much. A value with a fault shows its plain value.

**Long chains.** Each expression in a chain needs an engine (0.4 MB, 7 ms the first time), kept for the next frame. The
stack grows when needed: Windows gives a program 1 MB. `stacker` has to be asked for the size of a thread's stack before
it makes a new one, or it takes the new one for the thread's own; see `parse.rs`.

**Not here yet.** `toComp`, `fromComp` and `sourceRectAtTime`. Expressions on nodes have no test, because there were no
kinds of nodes yet when this was made.
