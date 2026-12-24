//! Film files, pictures and sound: what they are, exactly the right frame out of them, and new ones written.
//!
//! Start with [`look_into`]. For drawing, ask a [`MediaPool`]; it reads on its own threads and never keeps the window
//! waiting. [`PictureReader`] and [`SoundReader`] are for whoever has a thread of their own.

mod color_profile;
mod convert;
mod copies;
mod decode;
mod details;
mod error;
mod picture;
mod pool;
mod reader;
mod sound;
mod source;
mod still;
mod writer;

pub use convert::{RgbaImage, to_rgba};
pub use copies::{CopyState, LightCopies, Weight, weigh};
pub use decode::{PictureStream, Shown};
pub use details::{Details, PictureFacts, look_into};
pub use error::MediaError;
pub use picture::{Chroma, Coding, Layout, Matrix, Picture, Plane};
pub use pool::{MediaPool, Purpose, Want};
pub use reader::PictureReader;
pub use sound::{Channel, SoundFacts, SoundReader};
pub use source::Moment;
pub use still::read_still;
pub use writer::{FilmColor, FilmKind, FilmSound, FilmSpec, FilmWriter};
