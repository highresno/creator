//! Film files, pictures and sound: what they are, exactly the right frame out of them, and new ones written.
//!
//! Start with [`look_into`]. For drawing, ask a [`MediaPool`]; it reads on its own threads and never keeps the window
//! waiting. [`PictureReader`] and [`SoundReader`] are for whoever has a thread of their own.

mod color_profile;
mod convert;
mod copies;
mod decode;
mod details;
mod encoders;
mod endings;
mod error;
mod files;
mod film_spec;
mod picture;
mod pool;
mod reader;
mod sequence;
mod signature;
mod small;
mod sound;
mod source;
mod still;
mod watch;
mod writer;

pub use convert::{RgbaImage, to_rgba};
pub use copies::{CopyState, LightCopies, Weight, copy_size, weigh};
pub use decode::{PictureStream, Shown};
pub use details::{Details, PictureFacts, look_into};
pub use encoders::make_small_films_without_a_card;
pub use endings::kind_of_ending;
pub use error::MediaError;
pub use files::{Files, Found, Looked, Wake};
pub use film_spec::{FilmColor, FilmKind, FilmSound, FilmSpec, Squeeze};
pub use picture::{Chroma, Coding, Layout, Matrix, Picture, Plane};
pub use pool::{MediaPool, Purpose, Want};
pub use reader::PictureReader;
pub use sequence::{files_of, holes_in, is_in_sequence, is_sequence, sequence_around, sequences_in};
pub use small::{SmallAnswer, SmallPicture, SmallPictures, SmallWant};
pub use sound::{Channel, SoundFacts, SoundReader};
pub use source::Moment;
pub use still::{read_still, straight};
pub use writer::FilmWriter;

fn thread(name: &str, work: impl FnOnce() + Send + 'static) -> Result<std::thread::JoinHandle<()>, MediaError> {
    let made = std::thread::Builder::new().name(name.to_owned()).spawn(work);
    made.map_err(|e| MediaError::Disk(format!("a thread for {name}: {e}")))
}
