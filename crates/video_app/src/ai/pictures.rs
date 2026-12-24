//! The pictures an AI looks at: finished frames as the film would have them, made on the side with an engine of their own.

use app_ai::Pictures;
use app_line::for_ai::Answer;
use app_media::{FilmColor, RgbaImage};
use app_render::{Gpu, Renderer, Shot, Sources};
use image::ExtendedColorType;
use image::codecs::jpeg::JpegEncoder;
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// The engine holds much of the card, so it goes when nobody has looked for so long.
const IDLE: Duration = Duration::from_secs(60);
/// All the pictures of one answer, in letters. Some programs take no more than a million.
const ROOM: usize = 800_000;
const QUALITIES: [u8; 3] = [88, 74, 58];
/// The sides of the squares behind what is see-through, and their two greys.
const SQUARE: usize = 12;
const GREYS: [f32; 2] = [96.0, 136.0];

pub(super) struct Ordered {
    pub wanted: Pictures,
    pub sources: Sources,
    pub answer: Sender<Answer>,
    pub gone: Arc<AtomicBool>,
}

#[derive(Default)]
pub(super) struct PictureMaker {
    orders: Option<Sender<Ordered>>,
}

impl PictureMaker {
    pub fn make(&mut self, order: Ordered, gpu: &dyn Fn() -> Option<Gpu>) {
        let order = match &self.orders {
            Some(orders) => match orders.send(order) {
                Ok(()) => return,
                Err(back) => back.0,
            },
            None => order,
        };
        let Some(gpu) = gpu() else {
            // The AI may have let go of it.
            _ = order.answer.send(Answer::error("There is no graphics card, so there are no pictures."));
            return;
        };
        let (send, orders) = channel();
        // It has just been made, and lives until this end is dropped.
        _ = send.send(order);
        self.orders = Some(send);
        std::thread::spawn(move || work(&mut Renderer::new(gpu), &orders));
    }
}

fn work(engine: &mut Renderer, orders: &Receiver<Ordered>) {
    loop {
        match orders.recv_timeout(IDLE) {
            Ok(order) => {
                if let Some(answer) = answer(engine, &order) {
                    _ = order.answer.send(answer);
                }
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// `None` = nobody wants it any more.
fn answer(engine: &mut Renderer, order: &Ordered) -> Option<Answer> {
    let Pictures { project, comp, layers, frames, longest } = &order.wanted;
    let mut content = Vec::new();
    let mut see_through = false;
    for wanted in frames {
        if order.gone.load(Ordering::Relaxed) {
            return None;
        }
        let shot = Shot { solo: layers.clone(), ..Shot::new(*comp, wanted.frame.0 as f64) };
        let picture = match engine.deliver(project, &shot, &order.sources, (FilmColor::Rec709, true)) {
            Ok(picture) => picture,
            Err(why) => return Some(Answer::error(format!("No picture of {}: {why}", wanted.about))),
        };
        see_through |= picture.pixels.iter().any(|p| p[3] < u16::MAX);
        let Some(jpeg) = packed(&picture, *longest, ROOM / frames.len()) else {
            return Some(Answer::error(format!("No picture of {}: it could not be packed", wanted.about)));
        };
        content.push(json!({ "type": "text", "text": wanted.about }));
        content.push(json!({ "type": "image", "data": jpeg, "mimeType": "image/jpeg" }));
    }
    if see_through {
        content.push(json!({ "type": "text", "text": "The grey squares are not in the film: nothing is there." }));
    }
    Some(Answer { content, is_error: false })
}

/// As a JPEG in letters, no longer than `room`: first with less quality, then smaller.
fn packed(picture: &RgbaImage, longest: u32, room: usize) -> Option<String> {
    let mut longest = longest;
    loop {
        let small = picture.smaller(longest);
        let colors = over_squares(&small);
        for quality in QUALITIES {
            let mut bytes = Vec::new();
            let mut encoder = JpegEncoder::new_with_quality(&mut bytes, quality);
            encoder.encode(&colors, small.size[0], small.size[1], ExtendedColorType::Rgb8).ok()?;
            let letters = in_letters(&bytes);
            if letters.len() <= room || longest < 64 {
                return Some(letters);
            }
        }
        longest = longest * 3 / 4;
    }
}

fn over_squares(picture: &RgbaImage) -> Vec<u8> {
    let width = picture.size[0] as usize;
    let mut out = Vec::with_capacity(picture.pixels.len() * 3);
    for (n, [r, g, b, a]) in picture.pixels.iter().enumerate() {
        let (x, y) = (n % width.max(1), n / width.max(1));
        let under = GREYS[(x / SQUARE + y / SQUARE) % 2];
        let covers = f32::from(*a) / 65_535.0;
        out.extend([r, g, b].map(|c| (f32::from(*c) / 257.0 * covers + under * (1.0 - covers)).round() as u8));
    }
    out
}

/// Base64, which is how pictures stand in JSON.
fn in_letters(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let number = three.iter().fold(0, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - three.len()));
        for place in 0..4 {
            let letter = LETTERS[(number >> (18 - 6 * place)) as usize & 63];
            out.push(if place <= three.len() { char::from(letter) } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_become_the_letters_everyone_else_uses() {
        let pairs = [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")];
        pairs.into_iter().for_each(|(bytes, letters)| assert_eq!(in_letters(bytes.as_bytes()), letters));
        assert_eq!(in_letters(&[0xfb, 0xff, 0xfe]), "+//+");
    }

    #[test]
    fn a_picture_never_takes_more_room_than_there_is() {
        let mut noise = RgbaImage::new([800, 600]);
        let mut n = 1_u32;
        for pixel in &mut noise.pixels {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *pixel = [n as u16, (n >> 8) as u16, (n >> 16) as u16, u16::MAX];
        }
        assert!(packed(&noise, 800, 60_000).is_some_and(|p| p.len() <= 60_000));
    }

    #[test]
    fn squares_show_where_nothing_is() {
        let mut picture = RgbaImage::new([24, 1]);
        picture.pixels[0] = [u16::MAX, 0, 0, u16::MAX];
        let seen = over_squares(&picture);
        assert_eq!((&seen[..3], seen[3], seen[36]), (&[255, 0, 0][..], 96, 136));
    }
}
