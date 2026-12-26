# Libraries we use for hidden parts, and their licences

Rust crates from crates.io are listed by `Cargo.lock`.

| Library | For | Licence |
| --- | --- | --- |
| `cpal` | The sound card on Windows | Apache-2.0 |
| `rtrb` | Handing sound to the sound card without waiting | MIT or Apache-2.0 |
| `egui`, `eframe`, `wgpu` | The window and the graphics card | MIT or Apache-2.0 |
| `winit` | The sign of the app on the taskbar; `eframe` has its window from it | Apache-2.0 |
| `crc32fast` | The sums in the file the Claude app installs | MIT or Apache-2.0 |
| `sha2` | Checks that an update is the file that was built | MIT or Apache-2.0 |
| `zip` | A project file with finished cutouts in it | MIT |
| `trash` | Putting files in the Recycle Bin | MIT |
| `winsafe` | Which drives Windows has, their names and free space | MIT |
| Hugeicons Free 4.5.0 | The icons (`app_ui_kit/src/icons.txt`), except what we drew ourselves in its style | MIT |
| Magnus Sans 0.1, based on Inter | The letters and numbers of the app, and what a new text begins with. Its licence is in `crates/app_text/assets/` | SIL OFL 1.1 |
| Google Sans Code | The code of a value (`app_ui_kit/assets`) | SIL OFL 1.1 |
| `kurbo` | Curves: length, cutting, strokes, dashes | Apache-2.0 or MIT |
| `openmvg-sfm`, `openmvg-ba`, `openmvg-core` | Working out how a camera moved, and where the points are | MIT or Apache-2.0 |
| `nalgebra` | Turns and equations in space for the same | Apache-2.0 |
| `rayon` | Following many points at once | MIT or Apache-2.0 |
| `i_overlay` | Adding, cutting and growing areas | MIT or Apache-2.0 |
| `ffmpeg-next` | The safe way to FFmpeg | WTFPL |
| `rquickjs`, QuickJS-NG | Running expressions | MIT |
| `oxc` | Reading the code of expressions | MIT |
| `stacker` | Room for long chains of expressions | MIT or Apache-2.0 |
| `scoped-tls-hkt` | Lending the project to a running expression | MIT or Apache-2.0 |
| FFmpeg 9.1, commit `74e4393595cf2b5857f0da925c4e0dd74ea306e5` | Reading and writing video and sound | LGPL 2.1 or later |
| nv-codec-headers | How FFmpeg asks the graphics card to pack and unpack films. Built into it | MIT |
| `skrifa` | Reading fonts: outlines, axes, names | MIT or Apache-2.0 |
| `harfrust` | Shaping text: kerning, joined letters, accents | MIT |
| `fontdb` | Finding the fonts on the computer | MIT |
| `unicode-segmentation` | What is one character, one word | MIT or Apache-2.0 |
| `unicode-bidi` | Text from right to left, also mixed | MIT or Apache-2.0 |
| `unicode-normalization` | Letters with accents written in two ways are the same in a search | MIT or Apache-2.0 |
| `unicode-linebreak` | Where a line may end | Apache-2.0 |
| Google Sans Flex | The font of a text that has none of its own. Its licence is in `crates/app_text/assets/` | SIL Open Font License 1.1 |
| `exr` | Reading the pictures Blender writes | BSD-3-Clause |
| `half` | Numbers of 16 bits | MIT or Apache-2.0 |
| `rayon` | Unpacking on all cores | MIT or Apache-2.0 |
| `ort` | The safe way to ONNX Runtime | MIT or Apache-2.0 |
| ONNX Runtime 1.24.4 | Runs the models of the roto brush. Fetched when it is first used | MIT |
| DirectML 1.15.4 | The same, on the graphics card. Fetched when it is first used | Microsoft's own: may be used and passed on with an app for Windows |
| `flate2` | Unpacks those two | MIT or Apache-2.0 |
| SAM 2.1 base+, as ONNX by `diffusionstudio` | The roto brush: follows what he painted on. Fetched when it is first used | Apache-2.0 |
| MatAnyone 2, as ONNX by `kurzemnieks` | The roto brush: hair. Fetched when it is first used | S-Lab 1.0: **NOT for paid work** |
| ViTMatte S, as ONNX by `leafwork-pbr` | The roto brush: soft edges. Fetched when it is first used | MIT. One of the sets it learned from is not for paid work |

FFmpeg is built from its source by `cargo xtask libs` without the GPL and "nonfree" parts, and is linked into the app. It
is not changed. If the app is ever given to others, they must get this list, the LGPL text and a way to link another
FFmpeg into it (our object files, or FFmpeg as DLLs instead).

The models are not in the app or in this repository. MatAnyone 2 may only be used because the roto brush is for his private use
(his words, 2026-12-26). Why and what then: `docs/decisions/0023-cutouts.md`.

The form of the file the Claude app installs is that of `github.com/anthropics/mcpb` (MIT). None of its code is used.

The mathematics of the effect Grade (tones, mixer, wheels, the tables in `crates/app_render/src/effects/grade/ends.tsv`) is that of
Magnus's own app Imagine (`github.com/highresno/photocraft`, MIT or Apache-2.0). He said yes to that, and to nothing else of it, on
2026-12-26. It is written new here.

The add-on in `crates/app_scenes/addon/` runs inside Blender and is GPL-3.0-or-later, as add-ons must be. It is a program of
its own: the app only starts it and talks to it over a line on the same computer. Blender itself is not in the app.
