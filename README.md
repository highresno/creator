# Creator prototype

Clickable prototype of Create (video editor + compositor). Still a prototype: iterate fast, then build the real app.

- `python3 build.py` writes `dist/` (open `dist/index.html`, or serve the folder). `--test` also writes `dist/test.html`.
- `src/`: Main Prototype code. `merge.py` stitches the canvas, the layouts shell and the media browser, then runs the `patch_*.py` files and injects the `*.js` / `*.css` editors.
- `vendor/`: the standalone prototypes it is built from. `vendor/media-browser` is a copy of the media browser prototype's source; change it there, not here.
- `shared/`: design tokens. `shared/check-tokens.py` must print `OK: tokens only`.
- `tests/`: throwaway puppeteer checks (serve `dist/` on port 8766). Some are outdated.

## Shortcuts: one system for every panel (rule for every agent)

`src/keymap.js` holds `KEYMAP`, the one list of every key, and the dispatcher every key goes through first. Settings > Keys is generated from it.

- One key per action, never two. Rare actions get no key: they live in Ctrl+Space search.
- A plain key means the same verb in every panel: G move, S scale, R rotate, X delete, M mute (out of the result), F focus (F F = all), Num / solo. A panel where a verb makes no sense may borrow the key. Shift/Alt/Ctrl + key are free keys.
- Keys belong to the panel type and act on the selection in the panel under the pointer.
- Every action is a command in `COMMANDS` (with `panels` where it fits), so search finds it, greys it elsewhere and shows its key.
- Never add a key without Magnus approving it. When you build something new, follow this system, add its entry to `KEYMAP`, and tell Magnus which keys and commands you added.
