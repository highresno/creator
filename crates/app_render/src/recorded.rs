//! What is to be drawn is written down first, and drawn when somebody looks at it. A texture has a number made from all
//! that went into it: the shader, every number, and the numbers of the pictures it was made from. Two with the same
//! number hold the same picture, so what stands still is never drawn twice, and nothing can be shown that is too old.

use crate::flare::Rays;
use crate::graph::key_of;
use crate::marks::MarkSheet;
use crate::passes::{Onto, Shader};
use crate::pool::{LIGHT, Room};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// One pass, or a few that belong together.
#[derive(Debug)]
pub(crate) enum Step {
    /// One colour all over.
    Fill([f64; 4]),
    /// This area of another picture, at the same place.
    Copy([u32; 4]),
    /// Texels that were made here and not on the card.
    Texels(Vec<u8>),
    Draw {
        shader: Shader,
        rows: Vec<[f64; 4]>,
        onto: Onto,
    },
    Marks(MarkSheet),
    Rays(Rays),
}

impl Step {
    /// What was in the target counts too.
    pub fn needs_target(&self) -> bool {
        !matches!(self, Self::Fill(_) | Self::Texels(_) | Self::Rays(_) | Self::Draw { onto: Onto::Nothing, .. })
    }
}

impl Hash for Step {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Self::Fill(color) => hash_rows(&[*color], state),
            Self::Copy(area) => area.hash(state),
            Self::Texels(bytes) => bytes.hash(state),
            Self::Draw { shader, rows, onto } => {
                (shader.name, onto).hash(state);
                hash_rows(rows, state);
            }
            Self::Marks(sheet) => sheet.hash(state),
            Self::Rays(rays) => rays.hash(state),
        }
    }
}

pub(crate) fn hash_rows<H: Hasher>(rows: &[[f64; 4]], state: &mut H) {
    rows.len().hash(state);
    rows.iter().flatten().for_each(|n| state.write_u64(n.to_bits()));
}

#[derive(Debug)]
pub(crate) struct Work {
    pub step: Step,
    /// What was in the target, when that counts.
    pub before: Option<Arc<Version>>,
    pub from: Vec<Arc<Version>>,
}

/// A texture between two passes.
#[derive(Debug)]
pub(crate) struct Version {
    pub id: u64,
    /// The same number for the same picture also tomorrow, and whether it comes from a light copy or from the film itself.
    /// For what is kept on the disk; `id` is for what is on the card.
    name: AtomicU64,
    /// It was made by a step, and not handed in or empty.
    pub is_made: bool,
    pub size: [u32; 2],
    pub format: wgpu::TextureFormat,
    /// How it is made. `None` = that is done, or there is nothing to do.
    work: Mutex<Option<Work>>,
    /// Where it is on the card. The next version takes it over when nobody else needs this one.
    room: Mutex<Option<Arc<Room>>>,
}

fn open<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Version {
    fn name(&self) -> u64 {
        self.name.load(Ordering::Relaxed)
    }

    pub fn room(&self) -> Option<Arc<Room>> {
        open(&self.room).clone()
    }

    pub fn put(&self, room: Arc<Room>) {
        *open(&self.room) = Some(room);
    }

    pub fn take_work(&self) -> Option<Work> {
        open(&self.work).take()
    }

    /// The room of this version, when it holds it alone and is itself only held by the one that asks.
    pub fn hand_over(self: &Arc<Self>) -> Option<Arc<Room>> {
        let mut room = open(&self.room);
        // The pool holds every room too.
        let is_alone = Arc::strong_count(self) == 1 && room.as_ref().is_some_and(|r| Arc::strong_count(r) == 2);
        if is_alone { room.take() } else { None }
    }
}

/// A long row of passes that was never needed is let go step by step, or it would take a stack as deep as it is long.
impl Drop for Version {
    fn drop(&mut self) {
        let mut left: Vec<_> = self.take_work().into_iter().collect();
        while let Some(work) = left.pop() {
            for version in work.from.into_iter().chain(work.before) {
                left.extend(Arc::into_inner(version).and_then(|v| v.take_work()));
            }
        }
    }
}

/// A picture on the card, or one that will be there as soon as it is needed.
#[derive(Debug)]
pub struct Texture {
    now: Mutex<Arc<Version>>,
}

impl Texture {
    fn holding(version: Version) -> Self {
        Self { now: Mutex::new(Arc::new(version)) }
    }

    /// Nothing has been drawn on it: what is in it is left over from something else.
    pub(crate) fn blank(size: [u32; 2], format: wgpu::TextureFormat) -> Self {
        let (work, room) = Default::default();
        let id = key_of(&("blank", size, format));
        Self::holding(Version { id, name: id.into(), is_made: false, size, format, work, room })
    }

    /// Something that is there already. `id` = never used for another one. `name`: see [`Texture::name`].
    pub(crate) fn outside(room: Arc<Room>, id: u64, name: u64) -> Self {
        let (size, format) = (room.size(), room.texture.format());
        let id = key_of(&("outside", id));
        let (work, room) = (Mutex::default(), Mutex::new(Some(room)));
        Self::holding(Version { id, name: name.into(), is_made: false, size, format, work, room })
    }

    /// Writes down what is done with it next, and gives the number it then has.
    pub(crate) fn record(&self, step: Step, from: &[&Self]) -> u64 {
        let from: Vec<_> = from.iter().map(|t| t.now()).collect();
        let mut now = open(&self.now);
        let (size, format) = (now.size, now.format);
        let before = step.needs_target().then(|| now.clone());
        let how = key_of(&(&step, size, format));
        let of = |number: fn(&Version) -> u64| {
            key_of(&(how, from.iter().chain(&before).map(|v| number(v)).collect::<Vec<_>>()))
        };
        let (id, name) = (of(|v| v.id), of(Version::name).into());
        let work = Mutex::new(Some(Work { step, before, from }));
        *now = Arc::new(Version { id, name, is_made: true, size, format, work, room: Mutex::default() });
        id
    }

    pub(crate) fn now(&self) -> Arc<Version> {
        open(&self.now).clone()
    }

    /// What to call this picture on the disk: made of the names of all that went into it.
    pub(crate) fn name(&self) -> u64 {
        open(&self.now).name()
    }

    /// Something else says better than the way it was made what this picture is.
    pub(crate) fn call(&self, name: u64) {
        open(&self.now).name.store(name, Ordering::Relaxed);
    }

    /// The same number = the same picture.
    pub(crate) fn id(&self) -> u64 {
        open(&self.now).id
    }

    pub(crate) fn room(&self) -> Option<Arc<Room>> {
        open(&self.now).room()
    }

    pub fn size(&self) -> [u32; 2] {
        open(&self.now).size
    }

    pub(crate) fn is_light(&self) -> bool {
        open(&self.now).format == LIGHT
    }

    /// The memory it takes on the card now.
    pub(crate) fn bytes(&self) -> u64 {
        self.room().map_or(0, |room| room.bytes())
    }

    /// For the window, which shows it as it is. `None` = it has not been drawn.
    pub fn view(&self) -> Option<wgpu::TextureView> {
        self.room().map(|room| room.view.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(texture: &Texture, light: f64) {
        texture.record(Step::Fill([light; 4]), &[]);
    }

    #[test]
    fn the_number_follows_everything_a_picture_is_made_from() {
        let new = || Texture::blank([4, 4], LIGHT);
        let (a, b, c) = (new(), new(), new());
        for (texture, light) in [(&a, 1.0), (&b, 1.0), (&c, 0.5)] {
            fill(texture, light);
        }
        assert_eq!(a.id(), b.id());
        assert_ne!(a.id(), c.id());
        let copied = |from: &Texture, onto: f64, area| {
            let to = new();
            fill(&to, onto);
            to.record(Step::Copy(area), &[from]);
            to.id()
        };
        let whole = copied(&a, 0.0, [0, 0, 4, 4]);
        assert_eq!(whole, copied(&b, 0.0, [0, 0, 4, 4]));
        assert_ne!(whole, copied(&c, 0.0, [0, 0, 4, 4]), "from something else");
        assert_ne!(whole, copied(&a, 0.0, [0, 0, 4, 2]), "another part");
        assert_ne!(whole, copied(&a, 0.1, [0, 0, 4, 4]), "onto something else");
    }

    #[test]
    fn a_long_row_that_was_never_drawn_is_let_go() {
        let (a, b) = (Texture::blank([1, 1], LIGHT), Texture::blank([1, 1], LIGHT));
        for _ in 0..200_000 {
            a.record(Step::Copy([0, 0, 1, 1]), &[&b]);
            b.record(Step::Copy([0, 0, 1, 1]), &[&a]);
        }
    }
}
