//! How fast films are read on this PC: `cargo run --release -p app_media --example measure -- <film> ...`
//! For each: what it is, pictures a second straight on, and how long one jump takes.

use app_media::{PictureReader, look_into};
use app_time::{Fps, Frame};
use std::error::Error;
use std::path::PathBuf;
use std::time::Instant;

fn main() -> Result<(), Box<dyn Error>> {
    for path in std::env::args_os().skip(1).map(PathBuf::from) {
        let details = look_into(&path)?;
        let Some(picture) = details.picture else { continue };
        let fps = details.facts.fps.unwrap_or(Fps::FPS_25);
        let mut reader = PictureReader::open(&path, fps)?;
        let count = picture.frames.min(150);
        let start = Instant::now();
        for n in 0..count {
            reader.picture(Frame(n))?;
        }
        let forwards = count as f64 / start.elapsed().as_secs_f64();
        let start = Instant::now();
        const JUMPS: i64 = 12;
        for n in 0..JUMPS {
            reader.picture(Frame(n * 7919 % picture.frames))?;
        }
        let jump = start.elapsed().as_secs_f64() / JUMPS as f64 * 1000.0;
        println!(
            "{}: {} {:?} {} bits {:?}, {:.2} pictures a second, a jump {jump:.0} ms (the film itself: {:.2})",
            path.display(),
            picture.format,
            picture.stored_size,
            picture.bits,
            picture.chroma,
            forwards,
            fps.per_second()
        );
    }
    Ok(())
}
