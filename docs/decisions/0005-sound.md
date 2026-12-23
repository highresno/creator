# 5. Sound

Accepted, 2026-12-24. Decided by Claude; the prototype has no real sound to copy.

**What is heard decides which frame is shown.** The sound card has a clock of its own that is never quite ours. Moving
the sound after the picture is heard as clicks; showing a picture a few milliseconds later is not seen. So the picture
asks `Player::frame`, also at the start and after a jump, and waits when the sound has to wait. Never count frames with
a timer. Without a sound card time goes on the same way, in silence, and one is looked for every second.

**One mixer.** Playing, export and the waveform of a comp use `Mixer`, always in blocks that begin at the same places, so
an export sounds exactly like what was played, wherever he started.

**One change of rate.** A file is read at its own rate and mixed at the rate of the sound card or the written file. A
48 kHz file in a 48 kHz mix comes out untouched when it starts on a whole sample.

**Places are whole samples from frame 0.** `Rate` goes both ways between them and frames with whole numbers. Tested to
ten hours in 23.976, 25 and 29.97.

**Volume** is in dB, and the lowest one (-60) is silence. Between two keys it goes evenly in dB. A layer's own value is
worked out every 128 samples, evenly in between, so a jump in volume does not click. An edit while it plays goes over
into the new sound in 20 ms, for the same reason.

**Above full is kept** while mixing and cut where the sound leaves the app. No hidden limiter: he hears what he made.

**A cut is a cut.** No fade is added at the ends of a clip, so a clip that is split sounds as before. Only playing itself
fades, 3 ms, at a start, stop and jump.

**Channels.** 5.1 and 7.1 become stereo in the standard way (ITU-R BS.775, without the bass channel). Of the separate
microphones of a film camera the first two are heard. Picking others needs a choice on the layer, which nobody has asked
for yet.

**Solo** is about the layers of the comp that is open, as in the prototype: comps inside a solo layer are heard whole.
