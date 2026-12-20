# Creator prototype

Clickable prototype of Create (video editor + compositor). Still a prototype: iterate fast, then build the real app.

- `python3 build.py` writes `dist/` (open `dist/index.html`, or serve the folder). `--test` also writes `dist/test.html`.
- `src/`: Main Prototype code. `merge.py` stitches the canvas, the layouts shell and the media browser, then runs the `patch_*.py` files and injects the `*.js` / `*.css` editors.
- `vendor/`: the standalone prototypes it is built from. `vendor/media-browser` is a copy of the media browser prototype's source; change it there, not here.
- `shared/`: design tokens. `shared/check-tokens.py` must print `OK: tokens only`.
- `tests/`: throwaway puppeteer checks (serve `dist/` on port 8766). Some are outdated.
