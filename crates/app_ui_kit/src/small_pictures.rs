//! The small picture of a file at any moment, on a clip, in the media, in a value. It is made on another thread; until
//! then the last one of the same file stands there.

use crate::Desk;
use crate::tokens;
use app_media::{Picture, SmallPicture, SmallWant};
use app_project::{MediaItem, MediaKind};
use app_time::Frame;
use egui::{Color32, ColorImage, Context, Id, Painter, Rect, TextureHandle, TextureOptions, pos2, vec2};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

/// What became of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    Drawn,
    /// Not made yet: nothing or an older one was drawn.
    Coming,
    /// The file has no picture.
    Nothing,
    /// It has one, but it can not be read.
    Broken,
}

/// A picture is made in one of these sizes, so that zooming a little does not make it again.
const SIZES: [u32; 5] = [64, 128, 256, 512, 1024];
/// The memory on the graphics card for them.
const MOST_BYTES: usize = 256 << 20;

#[derive(Default)]
struct Shown {
    ready: HashMap<SmallWant, Ready>,
    /// The newest that was drawn of each file, in the same colours.
    newest: HashMap<Arc<Path>, SmallWant>,
    bytes: usize,
    /// The colour of films, and the round of the file it is of.
    colors: HashMap<Arc<Path>, (u64, Option<Color32>)>,
}

struct Ready {
    texture: TextureHandle,
    drawn: u64,
    /// Another one than the file has now: it was changed on the disk since.
    round: u64,
}

fn shown(ctx: &Context) -> Arc<Mutex<Shown>> {
    ctx.data_mut(|d| Arc::clone(d.get_temp_mut_or_default::<Arc<Mutex<Shown>>>(Id::unique("small_pictures"))))
}

/// The moment that says what a film is: not the very first, that is often black.
pub fn poster(item: &MediaItem) -> Frame {
    let seconds = 0.1_f64.min(item.facts.seconds / 2.0);
    at(item, seconds)
}

/// The frame of a file at this many seconds.
pub fn at(item: &MediaItem, seconds: f64) -> Frame {
    item.frame_at(seconds).unwrap_or_default()
}

/// What there is most of in the middle of a film, as a label colour. `None` = it is grey, or not known yet.
pub fn film_color(ctx: &Context, desk: &Desk, item: &MediaItem) -> Option<Color32> {
    let small = desk.app.files.small().filter(|_| item.scene.is_none())?;
    let all = shown(ctx);
    let mut all = all.lock().unwrap_or_else(PoisonError::into_inner);
    let round = desk.app.files.round_of(Path::new(&item.path));
    if let Some((_, color)) = all.colors.get(Path::new(&item.path)).filter(|(of, _)| *of == round) {
        return *color;
    }
    let (profile, soft) = item.color();
    let (path, frame) = (Path::new(&item.path).into(), at(item, item.facts.seconds / 2.0));
    let want = SmallWant { path, frame, longest: SIZES[0], profile: profile.code, soft };
    let color = small.peek(&want)?.ok().and_then(|picture| tokens::label_of(picture.pixels.as_flattened()));
    all.colors.insert(want.path, (round, color));
    color
}

enum Glance {
    /// Its pictures are asked for like those of any file.
    Film,
    /// What it goes under here, for a file holds many scenes, and the picture when it is made.
    Scene(Arc<Path>, Option<Arc<Picture>>),
    Nothing,
}

fn glance(desk: &Desk, item: &MediaItem, frame: Frame) -> Glance {
    let Some(source) = &item.scene else { return Glance::Film };
    let Some(link) = desk.app.scenes.link() else { return Glance::Nothing };
    let camera = source.camera.as_deref().unwrap_or_default();
    let name = Path::new(&item.path).join(&source.scene).join(camera).join(source.pass.code());
    match link.glance(item, frame) {
        Some(Ok(picture)) => Glance::Scene(name.into(), Some(picture)),
        Some(Err(_)) => Glance::Nothing,
        None => Glance::Scene(name.into(), None),
    }
}

/// Fills `rect` with it; what does not fit is cut off. `tint` = `tokens::AS_IT_IS`, or fainter.
pub fn draw(painter: &Painter, desk: &Desk, item: &MediaItem, frame: Frame, rect: Rect, tint: Color32) -> Seen {
    let Some(small) = desk.app.files.small().filter(|_| item.facts.kind != MediaKind::Audio) else {
        return Seen::Nothing;
    };
    let ctx = painter.ctx();
    let all = shown(ctx);
    let mut all = all.lock().unwrap_or_else(PoisonError::into_inner);
    let (profile, soft) = item.color();
    let [width, height] = item.facts.size.map(|n| n.max(1) as f32);
    // As large as the picture is when it covers the place, and not only as the place.
    let scale = (rect.width() / width).max(rect.height() / height) * ctx.pixels_per_point();
    let needed = (width.max(height) * scale).ceil() as u32;
    let longest = SIZES.into_iter().find(|s| *s >= needed).unwrap_or(1024);
    // Each frame of a scene is made on purpose: one says what it is.
    let frame = if item.scene.is_some() { poster(item) } else { frame };
    let mut want = SmallWant { path: Path::new(&item.path).into(), frame, longest, profile: profile.code, soft };
    let glance = match glance(desk, item, frame) {
        Glance::Film => None,
        Glance::Scene(name, picture) => {
            want.path = name;
            picture
        }
        Glance::Nothing => return Seen::Nothing,
    };
    // Another picture has another place in the memory, and is as good as another round.
    let round = glance.as_ref().map_or_else(|| desk.app.files.round_of(&want.path), |p| Arc::as_ptr(p) as usize as u64);
    let mut seen = Seen::Drawn;
    if item.scene.is_some() {
        match glance {
            Some(picture) if all.ready.get(&want).is_none_or(|r| r.round != round) => {
                all.add(ctx, &want, &SmallPicture::of(&picture, longest, (profile, soft)), round);
            }
            Some(_) => {}
            None => seen = Seen::Coming,
        }
    } else if all.ready.get(&want).is_none_or(|r| r.round != round) {
        match small.peek(&want) {
            Some(Ok(picture)) => all.add(ctx, &want, &picture, round),
            Some(Err(_)) => return Seen::Broken,
            None => seen = Seen::Coming,
        }
    }
    let now = ctx.cumulative_pass_nr();
    let key = if seen == Seen::Drawn { Some(want) } else { all.newest.get(&want.path).cloned() };
    if let Some(ready) = key.and_then(|k| all.ready.get_mut(&k)) {
        ready.drawn = now;
        painter.image(ready.texture.id(), rect, covering(ready.texture.resolution_vec2(), rect.size()), tint);
    }
    seen
}

impl Ready {
    fn bytes(&self) -> usize {
        self.texture.resolution().iter().product::<usize>() * 4
    }
}

impl Shown {
    fn add(&mut self, ctx: &Context, want: &SmallWant, picture: &SmallPicture, round: u64) {
        let size = picture.size.map(|n| n as usize);
        let image = ColorImage::from_rgba_unmultiplied(size, picture.pixels.as_flattened());
        self.bytes += picture.pixels.len() * 4;
        let texture = ctx.load_texture("small_picture", image, TextureOptions::LINEAR);
        self.newest.insert(want.path.clone(), want.clone());
        let new = Ready { texture, drawn: ctx.cumulative_pass_nr(), round };
        if let Some(old) = self.ready.insert(want.clone(), new) {
            self.bytes = self.bytes.saturating_sub(old.bytes());
        }
        self.make_room(ctx.cumulative_pass_nr());
    }

    /// Those that have not been on screen for longest go first.
    fn make_room(&mut self, now: u64) {
        while self.bytes > MOST_BYTES {
            let oldest = self.ready.iter().filter(|(_, r)| r.drawn + 1 < now).min_by_key(|(_, r)| r.drawn);
            let Some(want) = oldest.map(|(want, _)| want.clone()) else { return };
            if let Some(gone) = self.ready.remove(&want) {
                self.bytes = self.bytes.saturating_sub(gone.bytes());
            }
        }
    }
}

/// The middle of a picture that has the shape of the place.
pub fn covering(picture: egui::Vec2, place: egui::Vec2) -> Rect {
    let scale = (place.x / picture.x).max(place.y / picture.y);
    let part = vec2(place.x / (picture.x * scale), place.y / (picture.y * scale));
    Rect::from_center_size(pos2(0.5, 0.5), part)
}

/// Fainter, for a file that is not there.
pub fn faint() -> Color32 {
    tokens::faded(tokens::AS_IT_IS, tokens::MISSING_PICTURE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_cut_and_never_pulled_out_of_shape() {
        let part = covering(vec2(100.0, 200.0), vec2(160.0, 90.0));
        assert_eq!(part.width(), 1.0);
        assert!((part.height() - 0.28125).abs() < 1e-6 && part.center() == pos2(0.5, 0.5));
    }
}
