# 18. An AI works in the open app, with hands of its own

Accepted, 2026-12-24 (Magnus approved the plan, and decided that it may do everything without asking him, export too).
The wish: ask an AI to do something in the app, and it happens there at once.

## How

- The AI speaks MCP to a small program, the bridge, that it starts itself. The bridge calls the app over a line on this
  computer only, with a word that is new each time the app starts. Claude's programs start such bridges, but can not call
  an app that runs on their own.
- The bridge knows nothing about the tools. The app writes in its folder which there are, so a new version of the app
  does not need a new bridge. When it is closed, the bridge starts it.
- Ten tools instead of hundreds: `change` takes a list of changes and makes all or none; `run` runs any command. Names of
  values, effects and commands are looked up with `find`, from the same lists the panels use.
- One request is one undo step, however many calls it takes (`Store::work_for`). If he does something in between, his
  step and the AI's stand beside each other.
- It has hands of its own: what it has picked, its playhead, what it has copied. His never move.
- All calls are done by the window's thread between two pictures, so the AI and he never write at once. While he holds
  something it waits, at most ten seconds.
- Pictures for the AI come from an engine of their own, through the same code as the export.

## Rules

- Off until he turns it on in Settings. Turned off, the line is closed.
- No tool deletes or writes over a file on disk. A film always gets a free name.
- Every command says in `crates/app_ai/src/commands.tsv` whether an AI can use it, or why not. A test stops a new command
  that does not. No: what only opens something for him, waits for his pointer, or changes only how he looks at things.
- What it could not do is said in words it can act on, with what would have worked.
- He sees a line at the top while it works, and a message with Undo when it is done.

## Not now

- A field for writing to Claude inside the app.
- Bringing in new files from the disk.
