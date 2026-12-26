//! The way to FFmpeg, for `app_media` alone. The only place in the app with unsafe code: what FFmpeg can do and its safe
//! bindings do not offer. Keep each function here so small that a reader can see it is right.
#![allow(unsafe_code)]

pub use ffmpeg_next as ffmpeg;

use ffmpeg::ffi::AVDiscard;
use ffmpeg::format::context::Input;

/// Reads only these streams. The others are skipped on disk, so sound beside heavy pictures costs next to nothing.
pub fn keep_streams(input: &mut Input, keep: &[usize]) {
    let count = input.nb_streams() as usize;
    for index in 0..count {
        let discard = if keep.contains(&index) { AVDiscard::AVDISCARD_DEFAULT } else { AVDiscard::AVDISCARD_ALL };
        // SAFETY: FFmpeg owns `nb_streams` valid stream pointers for as long as `input` lives, and `&mut` means that
        // nobody else reads from it now. `discard` is a plain field that is meant to be set by the caller.
        unsafe {
            let stream = *(*input.as_mut_ptr()).streams.add(index);
            (*stream).discard = discard;
        }
    }
}

/// The file does not say how long it is: FFmpeg has divided its size by how many bits its first second takes.
pub fn is_length_guessed(input: &Input) -> bool {
    use ffmpeg::ffi::AVDurationEstimationMethod::AVFMT_DURATION_FROM_BITRATE;
    // SAFETY: a plain field of a context that lives as long as `input`.
    unsafe { (*input.as_ptr()).duration_estimation_method == AVFMT_DURATION_FROM_BITRATE }
}

/// The times where a jump into this stream can land, in its own units, and the last time the file says anything about.
/// `None` when it does not say, or not yet: some files only tell after the first jump.
pub fn jump_places(stream: &ffmpeg::Stream<'_>) -> Option<(Vec<i64>, i64)> {
    use ffmpeg::ffi::{AVINDEX_KEYFRAME, avformat_index_get_entries_count, avformat_index_get_entry};
    // SAFETY: the stream belongs to an input that is borrowed for as long as this runs.
    let count = unsafe { avformat_index_get_entries_count(stream.as_ptr()) };
    let entry = |index| {
        // SAFETY: as above. FFmpeg gives null for an entry that is not there, and one that is there stays until the
        // stream is used again. Here it is copied at once.
        let entry = unsafe { avformat_index_get_entry(stream.as_ptr().cast_mut(), index).as_ref() }?;
        Some((entry.timestamp, entry.flags() & AVINDEX_KEYFRAME != 0))
    };
    let all: Vec<_> = (0..count).filter_map(entry).collect();
    let last = all.iter().map(|(time, _)| *time).max()?;
    Some((all.into_iter().filter(|(_, lands)| *lands).map(|(time, _)| time).collect(), last))
}

/// Two half pictures woven together, as the container says it.
pub fn is_interlaced(stream: &ffmpeg::Stream<'_>) -> bool {
    use ffmpeg::ffi::AVFieldOrder::{AV_FIELD_BB, AV_FIELD_BT, AV_FIELD_TB, AV_FIELD_TT};
    // SAFETY: a stream always has its parameters, and both live as long as the input that `stream` borrows from.
    let order = unsafe { (*(*stream.as_ptr()).codecpar).field_order };
    [AV_FIELD_TT, AV_FIELD_BB, AV_FIELD_TB, AV_FIELD_BT].contains(&order)
}

/// Whole pictures, not half ones woven together: written in the container, where delivery checks look. Before its head is
/// written.
pub fn say_progressive(stream: &mut ffmpeg::StreamMut<'_>) {
    use ffmpeg::ffi::AVFieldOrder::AV_FIELD_PROGRESSIVE;
    // SAFETY: a stream always has its parameters, `&mut` means that nobody else reads them now, and this is a plain field
    // that is meant to be set by the caller.
    unsafe { (*(*stream.as_mut_ptr()).codecpar).field_order = AV_FIELD_PROGRESSIVE };
}

/// The four letters that say in the file what a stream is packed with. Before its head is written.
pub fn set_tag(stream: &mut ffmpeg::StreamMut<'_>, tag: [u8; 4]) {
    // SAFETY: as in `say_progressive`.
    unsafe { (*(*stream.as_mut_ptr()).codecpar).codec_tag = u32::from_le_bytes(tag) };
}

/// FFmpeg's scaler, as something that can move to another thread with the reader that owns it.
pub struct Scaler(pub ffmpeg::software::scaling::Context);

// SAFETY: the context is a plain piece of memory with one owner, bound to no thread. It is only used through `&mut`.
unsafe impl Send for Scaler {}
