# Libraries we use for hidden parts, and their licences

Rust crates from crates.io are listed by `Cargo.lock`.

| Library | For | Licence |
| --- | --- | --- |
| `cpal` | The sound card on Windows | Apache-2.0 |
| `rtrb` | Handing sound to the sound card without waiting | MIT or Apache-2.0 |
| `kurbo` | Curves: length, cutting, strokes, dashes | Apache-2.0 or MIT |
| `i_overlay` | Adding, cutting and growing areas | MIT or Apache-2.0 |
| `ffmpeg-next` | The safe way to FFmpeg | WTFPL |
| FFmpeg 9.1, commit `74e4393595cf2b5857f0da925c4e0dd74ea306e5` | Reading and writing video and sound | LGPL 2.1 or later |

FFmpeg is built from its source by `cargo xtask libs` without the GPL and "nonfree" parts, and is linked into the app. It
is not changed. If the app is ever given to others, they must get this list, the LGPL text and a way to link another
FFmpeg into it (our object files, or FFmpeg as DLLs instead).
