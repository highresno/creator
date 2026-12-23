# The ledger

`reference/ledger.tsv` has a row for each thing the prototype can do. Nothing from it disappears in silence.

| Status | Means |
| --- | --- |
| `open` | Not begun |
| `partial` | The logic is there with a test, but it can not be used in a panel yet |
| `not_verified` | It works here and a test proves it. Magnus has not tried it on his PC |
| `verified` | Magnus has used it and is content. Only after his own words |
| `dropped` | He has said it should not come along. Write when he said it |

Every status but `open` and `dropped` names the test that proves it. `cargo xtask ledger` counts them per step.
A row covers what the prototype does with it, small details included: read the README section on branch `prototype`.
The prototype is frozen as the reference at commit `fa1509d` of branch `prototype` (24 December 2026). Pictures of it are in
`reference/pictures/`, made by `reference/pictures.js`.
Rules that are not commands, effects or nodes (feel, drags, menus) get rows of their own when you find them: `rule.<name>`.

`reference/prototype.json` holds every command, key, value, effect, node and label of the prototype, read from the running
page. Use its ranges and defaults; do not guess. `reference/command-icons.json` holds the icons.
