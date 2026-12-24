# 7. FFmpeg reads and writes the video formats

Accepted, 2026-12-24.

ProRes, H.264 and HEVC with 10-bit 4:2:2 are large pieces of hidden code. FFmpeg has them, tested for twenty years. We
build it ourselves from one pinned commit with only the formats we use (`xtask/src/libs.rs`), linked into the app: nothing
to install, no DLLs, and his app can not change because something else on the PC does. There are
libraries written in Rust too, but they are young; they were not measured.

- `app_media_ffi` is the only crate with unsafe code, a few small functions. Everything else goes through safe bindings.
- `PictureStream` in `crates/app_media/src/decode.rs` is all that the rest knows of a decoder: next picture, jump. Exact
  frames, cache and light copies stand on top of it. A decoder on the graphics card becomes a second one.
- Which hardware: the RTX 4090 laptop chip has no 4:2:2 decoding. The Intel graphics in the same PC may have it for HEVC.
  Not measured; decoding on the processor comes first and is always there.
- Frame `n` of a film is what is on screen `n` frames of its rate after its first picture. Sound counts from the same
  moment. Uneven phone films and files that begin at another time than 0 then need no special care anywhere.
- Pictures come out as the decoder made them (YUV planes). Turning them into light is the engine's work on the graphics
  card. `crates/app_media/src/convert.rs` does the same on the processor and is what the engine is measured against.
- Alpha is straight in memory and in files.
