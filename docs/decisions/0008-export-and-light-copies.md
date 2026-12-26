# 8. The export makes the whole film or none, and light copies are only for looking

Accepted, 2026-12-24.

- **The export reads the original files.** A copy is for the viewer only: `Purpose` in `crates/app_media/src/pool.rs`.
- **A fault stops it.** A picture, a sound or a file that fails gives no film, and an answer that says which. A film with
  a hole in it would be found by the one he sent it to. Files that are gone are all named before it begins.
- **Damaged and cut-off files count as faults.** The viewer shows what it can of them; the export reads strictly
  (`PictureReader::open_strict`, `FileSounds::strict`). A lost, hidden or missing picture is found. What nobody can find
  is damage that still makes sense to the decoder: in a trial 30 of 2000 films with one changed bit got through.
- **It is written beside its place and read back before it takes it.** A film that was there stays until then. It is
  replaced only when he has said so, and a file that the project uses never is.
- **It works on the project as it was when he pressed the button.** He can go on working.
- **Solo is not exported**, mute is. Solo is for looking while he works, and is not saved in the project.
- **Sound is 48 000 Hz, stereo, 24 bits, without compression.** No sound track when nothing in the comp has sound.
- **ProRes only** in the first version, all six kinds. Alpha is stored straight in the two 4444 kinds.
- **When he stands still the viewer reads the original too** (`Purpose::Look`, since 2026-12-26), when there is room in the
  memory for all originals in the picture. A light copy is for playing and dragging the playhead.
- **What is heavy is measured** on his PC, not guessed from the format: more than half of real time to play, or more than
  0.15 s to jump. A copy is ProRes Proxy, at most 1920 pixels on the longest side.

- **A film nobody looked at for 20 seconds is closed**, to free its memory. An open one can still be
  renamed, moved and deleted in Windows, because we open it and not FFmpeg.

## Not in the first version

Pictures go to the encoder with 10 bits, alpha too. Interlaced film is shown as it is. Of an animated GIF only the first
picture is read. HEIC and AV1 are not read, and of a Sony film's eight microphones the first two are heard.
A film whose sound we can not read is taken in as a film without sound.
