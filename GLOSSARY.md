# What the words mean

Code name first. The display names are in `crates/app_labels/src/labels.txt`; rename there and only there.

| Code name | What it is | Where |
| --- | --- | --- |
| `project` | Everything that is saved | `crates/app_project/src/project.rs` |
| `comp` | A picture with a size, a rate and layers in time | same |
| `track` | A row in the timeline. Higher = in front | same |
| `thing` | Anything with an id that can be pointed at | `crates/app_project/src/thing.rs` |
| `layer` | One thing on a track: solid, image, video, comp ... | `crates/app_project/src/layer.rs` |
| `span` | When a layer is there. `end` is the first frame without it | same |
| `item` | A part in a list on a layer, mask or graph: an effect, a shape, an animator, a node | `crates/app_project/src/item.rs` |
| `family` | Which list: effects, shapes, animators, nodes | same |
| `holder` | The layer, mask or graph a part is on | same |
| `outline` | A shape: made from numbers or from points | `crates/app_project/src/schema/shapes.rs` |
| `matte` | Another layer's alpha or brightness as a part of a mask | same |
| `animator` | Moves the letters of a text layer | `crates/app_project/src/schema/text.rs` |
| `axis` | Something a font can change by a number: weight, width | `crates/app_project/src/content/font.rs` |
| `drawing`, `brush_stroke` | What is painted, and one movement of the brush | `crates/app_project/src/content/drawing.rs` |
| `shown`, `rows` | When a value has a row, and the rows a thing has now | `crates/app_project/src/schema/shown.rs` |
| `mask` | A shape in the comp that others point at. Shared | `crates/app_project/src/project.rs` |
| `graph` | Nodes. Shared by the whole project | same |
| `prop` | A value with its keys, drivers and expression | `crates/app_project/src/animation.rs` |
| `key` | A value at one frame (never "keyboard key" in the project crates) | same |
| `driver` | Makes a value copy another one | same |
| `address` | Where a value is: owner and code name | `crates/app_project/src/thing.rs` |
| `eval` | Works out what values are at a `moment` | `crates/app_project/src/eval.rs` |
| `spec` | The description of a value or effect: default, range, unit | `crates/app_project/src/schema/mod.rs` |
| `store` | Holds the project and its one history | `crates/app_project/src/store.rs` |
| `step` | One thing undo takes back | same |
| `session` | What is open and picked. Never saved, never undone | `crates/app_commands/src/app.rs` |
| `targets` | The picked layers an action works on | same |
| `command` | Anything the app can do | `crates/app_commands/src/command.rs` |
| `need`, `reason` | When a command can run, and why it is grey | `crates/app_commands/src/needs.rs` |
| `ledger` | What the prototype can do and how far each thing is here | `docs/ledger.md` |
