//! Draws what was written down, but only what is needed for the picture somebody looks at, and nothing that is there
//! already from the pictures before.

use crate::passes::Passes;
use crate::pool::Room;
use crate::recorded::{Step, Texture, Version, Work};
use std::collections::HashMap;
use std::sync::Arc;

/// The memory on the card for pictures that stand still.
const MOST_BYTES: u64 = 1 << 30;
/// So many pictures it may lie unused.
const KEEP_FOR: u64 = 8;

/// Pictures that were the same twice, and are likely to be so again.
///
/// Only the last picture of a row of passes is held: as long as that one is the same, nobody asks for those before it.
#[derive(Default)]
pub(crate) struct Still {
    kept: HashMap<u64, (Arc<Room>, u64)>,
    bytes: u64,
    /// Everything asked for in this picture and how often.
    asked: HashMap<u64, u32>,
    /// The same in the one before in the viewer, and in the small one beside it.
    asked_before: [HashMap<u64, u32>; 2],
    is_beside: bool,
    round: u64,
    /// How many steps have been done.
    done: u64,
}

impl Still {
    fn is_known(&self, id: u64) -> bool {
        self.asked_before.iter().any(|a| a.contains_key(&id)) || self.asked.get(&id).is_some_and(|times| *times > 1)
    }

    fn find(&mut self, id: u64) -> Option<Arc<Room>> {
        let (room, used) = self.kept.get_mut(&id)?;
        *used = self.round;
        Some(room.clone())
    }

    fn keep(&mut self, version: &Version) {
        let Some(room) = version.room() else { return };
        let bytes = room.bytes();
        if self.bytes + bytes > MOST_BYTES || self.kept.contains_key(&version.id) {
            return;
        }
        self.bytes += bytes;
        self.kept.insert(version.id, (room, self.round));
    }

    fn next_round(&mut self, is_beside: bool) {
        self.round += 1;
        self.asked_before[usize::from(self.is_beside)] = std::mem::take(&mut self.asked);
        self.is_beside = is_beside;
        let oldest = self.round.saturating_sub(KEEP_FOR);
        self.kept.retain(|_, (_, used)| *used >= oldest);
        self.bytes = self.kept.values().map(|(room, _)| room.bytes()).sum();
    }
}

#[derive(Clone, Copy)]
struct Use {
    /// It is drawn on next, so its room goes to another one.
    is_drawn_on: bool,
    /// Something that is made from it is kept, so nobody will ask for it again.
    is_behind: bool,
}

enum Next {
    /// Must be there.
    Need(Arc<Version>, Use),
    /// All it is made from is there. `true` = it is kept.
    Do(Arc<Version>, Box<Work>, bool),
}

impl Passes {
    /// A new picture begins.
    pub fn begin(&mut self, is_beside: bool) {
        self.still.next_round(is_beside);
    }

    pub fn record(&mut self, target: &Texture, step: Step, from: &[&Texture]) {
        *self.still.asked.entry(target.record(step, from)).or_default() += 1;
    }

    pub fn steps_done(&self) -> u64 {
        self.still.done
    }

    /// Where it is on the card. It is drawn now if it is not there yet.
    pub fn made(&mut self, texture: &Texture) -> Arc<Room> {
        self.make(texture, false)
    }

    /// Draws it whatever has been kept. What it is made from is not drawn again if it is there.
    pub fn made_again(&mut self, texture: &Texture) -> Arc<Room> {
        self.make(texture, true)
    }

    fn make(&mut self, texture: &Texture, again: bool) -> Arc<Room> {
        let wanted = texture.now();
        // A list of its own instead of functions that call themselves: a row of passes has no longest length.
        let mut left = vec![Next::Need(wanted.clone(), Use { is_drawn_on: false, is_behind: false })];
        while let Some(next) = left.pop() {
            match next {
                Next::Need(version, Use { is_drawn_on, is_behind }) => {
                    let is_last = !is_drawn_on && !is_behind;
                    let keep = is_last && version.is_made && self.still.is_known(version.id);
                    if version.room().is_some() {
                        if keep {
                            self.still.keep(&version);
                        }
                        continue;
                    }
                    let known = if again || !version.is_made { None } else { self.still.find(version.id) };
                    if let Some(room) = known {
                        // Its work is not needed any more.
                        let _ = version.take_work();
                        version.put(room);
                        continue;
                    }
                    let Some(work) = version.take_work() else {
                        version.put(self.pool.take(&self.gpu, version.size, version.format));
                        continue;
                    };
                    let is_behind = is_behind || keep;
                    let need = |v: &Arc<Version>, is_drawn_on| Next::Need(v.clone(), Use { is_drawn_on, is_behind });
                    let from: Vec<_> = work.from.iter().map(|v| need(v, false)).collect();
                    // What was in the target comes first: the others may be made from it.
                    let before = work.before.as_ref().map(|v| need(v, true));
                    left.push(Next::Do(version, Box::new(work), keep));
                    left.extend(from.into_iter().chain(before));
                }
                Next::Do(version, work, keep) => {
                    self.do_it(&version, *work);
                    if keep {
                        self.still.keep(&version);
                    }
                }
            }
        }
        wanted.room().unwrap_or_else(|| self.pool.take(&self.gpu, wanted.size, wanted.format))
    }

    fn do_it(&mut self, version: &Version, Work { step, before, from }: Work) {
        self.still.done += 1;
        let room = before.as_ref().and_then(Version::hand_over).unwrap_or_else(|| {
            let room = self.pool.take(&self.gpu, version.size, version.format);
            // Somebody else needs it as it was.
            if let Some(before) = before.as_ref().filter(|b| b.is_made).and_then(|b| b.room()) {
                let [width, height] = version.size;
                self.copy_on_card(&before, &room, [0, 0, width, height]);
            }
            room
        });
        let from: Vec<_> = from.iter().filter_map(|v| v.room()).collect();
        match (&step, from.first()) {
            (Step::Fill(color), _) => self.fill_on_card(&room, *color),
            (Step::Copy(area), Some(from)) => self.copy_on_card(from, &room, *area),
            (Step::Copy(_), None) => {}
            (Step::Texels(bytes), _) => self.texels_on_card(bytes, &room),
            (Step::Draw { shader, rows, onto }, _) => self.draw_on_card(*shader, rows, &from, *onto, &room),
            (Step::Marks(sheet), _) => self.marks_on_card(sheet, &room),
            (Step::Rays(rays), _) => self.rays_on_card(rays, &room),
        }
        version.put(room);
    }
}
