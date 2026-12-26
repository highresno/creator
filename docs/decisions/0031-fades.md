# 31. Fades belong to the ends of a clip

Accepted, 2026-12-26. Magnus tried it outside the app and said yes.

- **A fade is not Opacity.** `Layer::fades` has a length and a bend for each end. It is multiplied with Opacity and with the
  volume, so his own keyframes stay as they are, and it goes along when he trims. On a clip that is too short it is seen
  shorter (`Layer::fades_now`); what he set is kept.
- **A crossfade is nothing new in the file.** It is two clips on a track that lie over each other, where the later one fades in
  for at least as long (`Comp::cross_into`). To make one both are let out over the cut, as far as their films go
  (`Edit::set_cross`). Without more film on either side there is none, and the command is grey.
- **One place says how much is there**: `Comp::faded`, for picture, sound, waveforms and the timeline.
- **Picture**: between two flat layers one whole picture goes over into the other, so what is under them never shines
  through and a smaller clip does not jump away at the end. In space, and for an adjustment layer, the second only comes up
  over the first.
- **Sound**: a fade is a straight line. In a crossfade both have equal power, so it is as loud all the way.
- **Clips that are moved, trimmed, rolled, slid or rippled keep their crossfade** (`Edit::keep_crosses`); come apart, they have
  a plain cut again. A clip laid over others on a closed track cuts them where its fade is whole and not where it begins.

Hard to undo: files with fades in them. An older app says that such a file is too new.
