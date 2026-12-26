//! What a file most likely is, by its name alone. Only for a list of many files: what it really is, is found by looking
//! into it.

use app_project::MediaKind;

const FILMS: &[&str] = &[
    "mov", "mp4", "m4v", "mxf", "mkv", "webm", "mts", "m2ts", "m2t", "ts", "avi", "3gp", "3g2", "qt", "mpg", "mpeg",
    "vob",
];
const PICTURES: &[&str] =
    &["png", "jpg", "jpeg", "jpe", "jfif", "tif", "tiff", "webp", "bmp", "dib", "gif", "exr", "tga"];
const SOUNDS: &[&str] = &[
    "wav", "wave", "w64", "bwf", "aif", "aiff", "aifc", "caf", "mp3", "aac", "m4a", "m4b", "flac", "ogg", "oga",
    "opus", "mka",
];

/// `ending` in small letters, without the point. `None`: nothing that can be shown or heard.
pub fn kind_of_ending(ending: &str) -> Option<MediaKind> {
    let all = [(FILMS, MediaKind::Video), (PICTURES, MediaKind::Image), (SOUNDS, MediaKind::Audio)];
    all.into_iter().find(|(endings, _)| endings.contains(&ending)).map(|(_, kind)| kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_a_picture_and_a_sound_are_told_apart() {
        let kinds = ["mov", "jpg", "wav", "pdf", ""].map(kind_of_ending);
        assert_eq!(kinds, [Some(MediaKind::Video), Some(MediaKind::Image), Some(MediaKind::Audio), None, None]);
    }
}
