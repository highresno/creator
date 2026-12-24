# 9. Expressions

Accepted, 2026-12-24. Decided by Claude after the research in the prototype.

**JavaScript with the After Effects words.** It is what motion designers and every example on the web use. The engine is
QuickJS-NG through `rquickjs`: small, ready in a few milliseconds, and it can be stopped. It has no way out: no files, no
network, no clock, no `eval`.

**The code is read before it runs.** `translate.rs` rewrites it with a real parser, so `position + [10, 0]` adds lists as
in After Effects, and every step in a loop is counted. `written.rs` finds the names in it.

**Names are saved as what they point at.** `thisComp.layer("Box")` is saved as `thisComp.layer(@0)`, with the layer's id in
`refs`. A word of the app is saved by its code name: `param("Radius")` is `param(@param.radius)`. A real `@` is `@@`. A
name that is used only while the code runs, as in `["Box", "Ball"].map(n => thisComp.layer(n))`, is saved as `@=0`: a text
that is always the name of the day. So no new name, on a layer or in the app, breaks an expression. *Limits:* a name put
together while the code runs (`"Box " + i`) is looked up by the names of that moment. And a text that happens to be the
name of a layer changes with it, but only in code that looks layers up by a name that is not in the brackets.

**The same frame always gives the same answer.** Nothing his code can reach can be changed for the next run: it is all
locked, and an engine that was cut off or ran out of memory is thrown away; one that stopped by itself between two steps
goes on. `random` and `wiggle` count from the value's id and the
frame. The second half of a split clip keeps the first one's id for this (`Expression::seed`), so nothing jumps at the cut;
a copy has its own. A clock would stop code sooner on a slow PC, so work is counted in steps: 1,000,000 for a value and all it asks for.

**No hang.** Nothing inside the engine can be stopped half-way. So every function of it that goes through a list or a text
is weighed before and after, no text is longer than 100,000 and no list longer than 1,000,000, and what can not be weighed
is taken out (`Promise`, `Proxy`, `BigInt`, `Iterator` and its helpers). `language.js` has a list of what stays, so what a
newer engine brings is gone until someone puts it there. A new function on what stays must be looked at the same way. Five seconds is the last net, for what nobody thought of.

**A circle is a fault for everything in it and everything that asks for it**, whichever value was asked for first. Code can
not catch it. 128 expressions can stand on each other; more is too much. A value with a fault shows its plain value.

**What is known is kept.** Answers are kept as long as the project and the runner are the same. The first value that is too
far down a chain is worked out by itself right after, so that the others find it known and do not all go down again.

**A layer in another comp** is shown with its comp, `comp("Inner").layer("Box")`: after Pre-compose what he sees can be
changed and saved again.

**How fast.** `velocityAtTime` looks a thousandth of a frame to each side. Just before a key it is the speed into it, on a
key half of each side. `loopOut("continue")` uses the speed at the key itself.

**Long chains.** Each expression in a chain needs an engine (0.4 MB, 7 ms the first time), kept for the next frame. The
stack grows when needed: Windows gives a program 1 MB. The parser runs on a thread of its own with a large stack. On
Windows `stacker::grow` must never be the first use of `stacker` on a thread: it then takes the new stack for the thread's
own, and the program overflows later. `maybe_grow` measures first and is safe.

**Not here yet.** `toComp`, `fromComp`, `sourceRectAtTime`, `lookAt`, `content`, `marker` and `timeToCurrentFormat`.
Expressions on nodes have no test, because there were no kinds of nodes yet when this was made.
