# Rules for everyone who works here

Create is a video editor and compositor for one person: Magnus. Windows, NVIDIA, dark only. He is not a programmer and
talks Norwegian; code, comments, commits and everything on screen are English.

The prototype (branch `prototype`) is a 1:1 template for how things LOOK and what they do. Its code is not: build the
logic properly here, and never copy a fault. Read its README section for your feature first, then try the feature.

## The five that matter most

1. **Backend names never show and never change.** Every command, effect, value, choice and layer type has a generic code
   name. What Magnus sees is in ONE file, `crates/app_labels/src/labels.txt`. Never save, compare or search for a
   display name. A project stores `Name::Numbered { kind: "solid", .. }`, not "Solid 1". An expression that names a
   layer stores its id. A name he types goes through `Edit::rename`.
2. **One thing, one place.** Before you build a field, row, menu, list, picker or helper: look in `COMPONENTS.md` and
   search the code. Add what is missing to the shared one, so every panel gets it. Never a second version.
3. **The project changes through `Store::edit` or `Store::drag`, nowhere else.** That is what makes undo complete.
   One action = one step. Never keep an own copy of project data; ask the project.
4. **Several layers picked = the same on all of them.** Use `App::targets()`. A layer on a locked track is never touched.
5. **No key without Magnus.** Only what is in `crates/app_commands/approved-keys.tsv`. Only he adds lines there.

## How to work

- Take rows in `reference/ledger.tsv` (how: `docs/ledger.md`). Write the test first, from what the prototype does.
- Only change crates your task owns. Something missing in another crate: make the smallest general addition there, in a
  commit of its own, and tell the thread that owns it.
- `cargo xtask rules` takes a second: run it often. `cargo xtask check` must pass before you push. Its messages say how
  to put things right. Never go around a rule; if a rule is wrong, change it for all of us and say why.
- Something on screen: `cargo test -p video_app --test window` uses the real window and writes `target/window/*.png`. LOOK
  at them beside `reference/pictures/` (`reference/compare.py` measures). Add a test there for what you build: click, drag, look.
- Then let someone who has not seen your work read the change: is every point there, and is anything built twice?
- Many push here at once. When your whole check is green, rebase and run only `cargo xtask rules`, clippy for the workspace
  and the tests of the crates you changed; then push. The build on GitHub runs the whole check again.
- Push to `experimental`, rebased, no merge commits. Never to `main`; that is his decision each time.
- First line of a commit: one plain sentence about what Magnus will notice.
- Something that differs from the prototype: write it in `docs/deviations.md` with the reason. Visible ones are rare.
- A choice that is hard to undo gets a short note in `docs/decisions/`. Accepted notes are binding.
- What needs his PC, his files or his eyes is `not_verified` in the ledger, never `verified`.

## Building

- The first `cargo xtask check` builds the video library (a few minutes, once; needs nasm and clang). `cargo xtask libs`
  does only that. `cargo xtask windows` builds everything for his PC (needs mingw-w64).
- A push to `experimental` can be built on his PC seconds later, before GitHub has tested it: be sure first
  (`docs/decisions/0021-built-on-his-pc.md`). To show him something that is not pushed: `docs/decisions/0019-quick-builds.md`.
- Who builds what: `docs/threads.md`. What fits where: `docs/architecture.md`. How things feel: `FEEL.md`. What words mean: `GLOSSARY.md`.
- A new value: one `ParamSpec` in `crates/app_project/src/schema/`. It then has a field in every panel, keys, drivers,
  undo and a place in the file by itself. Give it its true range; the range picks the control.
- A new effect, shape, animator or node: one `ItemSpec` there, one drawing function in the engine. Not one line in any panel.
- An effect has an icon of its own in `icons.txt`, the same for its node. Only what means the same may share it. Magnus
  approved the ones there on 26 December: do not change them. What Hugeicons lacks is drawn in its style, in lines, and he
  sees it first. Fill is only for light against dark or colours that mix, where that is what the effect does.
- A new command: a line in its family file in `crates/app_commands/src/`, with what it needs and what several picked
  layers mean. Search, menus, keys and the tests find it by themselves.
- A change to what is saved: `crates/app_format/src/lib.rs` says how. Files in its `tests/files/` are never
  changed, and a code name in its `tests/names.tsv` never goes away without a step there.
- Nothing in the app may panic. A file, a value or a graphics card that is wrong gives an error he can act on.
- The window never waits: decoding, saving and heavy drawing happen on other threads, with a copy of the project (`Arc`).
- No help texts, no presets, no drop shadows, no light mode. No code or looks from Imagine, Craft or others; only hidden
  parts such as video formats may come from a library, with its licence in `docs/licences.md`. One exception, by Magnus: the
  mathematics of Grade is that of Imagine (`docs/decisions/0032-grade.md`).
