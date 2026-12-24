//! How fast films are read on this PC: `cargo run --release -p app_media --example measure -- <film> ...`
//! For each: what it is, pictures a second straight on, and how long one jump takes.

use app_media::{look_into, weigh};
use app_time::Fps;
use std::error::Error;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn Error>> {
    for path in std::env::args_os().skip(1).map(PathBuf::from) {
        let details = look_into(&path)?;
        let Some(picture) = &details.picture else { continue };
        let fps = details.facts.fps.unwrap_or(Fps::FPS_25);
        let weight = weigh(&path, &details, || true)?;
        println!(
            "{}: {} {:?} {} bits {:?}, {:.2} pictures a second, a jump {:.0} ms (the film itself: {:.2}). Light copy: {}",
            path.display(),
            picture.format,
            picture.stored_size,
            picture.bits,
            picture.chroma,
            1.0 / weight.picture,
            weight.jump * 1000.0,
            fps.per_second(),
            weight.is_heavy(fps)
        );
    }
    Ok(())
}
