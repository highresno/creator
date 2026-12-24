//! The way from the mixing thread to the sound card. The sound card takes what it needs when it needs it and may never
//! wait: its end here never waits for a lock, never allocates and only copies.

use crate::rate::{Rate, Stereo};
use rtrb::{Consumer, Producer, RingBuffer};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

pub(crate) const PIECE: usize = 256;
/// Seconds that are ready ahead. It is also how long a change made while playing takes to be heard.
const AHEAD: f64 = 0.2;
/// Sound begins when so many seconds are ready, so it does not stop again at once.
const BEFORE_START: f64 = 0.04;
/// Room for `AHEAD` at 192 kHz.
const MOST: usize = 160;
/// Sample moments in which sound fades in after a silence. Too short to hear, long enough not to click.
const FADE: f32 = 128.0;
/// Pieces of time remembered. Bluetooth plays what it got up to 0.3 s ago.
const HISTORY: usize = 512;

/// A piece of sound and where in the comp it is from.
pub(crate) struct Piece {
    /// Which start of playing it belongs to.
    pub turn: u32,
    /// The sample moment in the comp of the first one.
    pub at: i64,
    /// How many sample moments were heard before it in this turn. Goes on when the comp begins again.
    pub run: u64,
    pub length: usize,
    pub sound: [Stereo; PIECE],
}

/// Where in the comp we are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Place {
    pub at: i64,
    pub run: u64,
    pub rate: Rate,
}

/// Sound that the sound card got, and when it comes out of the loudspeakers.
#[derive(Debug, Clone, Copy)]
struct Heard {
    turn: u32,
    first: Place,
    length: usize,
    when: Instant,
}

/// What the window, the mixing thread and the sound card all see.
pub(crate) struct Clock {
    /// The turn that is wanted now. Sound of any other is thrown away, so a stop or a jump is heard at once.
    turn: AtomicU32,
    heard: Mutex<VecDeque<Heard>>,
}

impl Default for Clock {
    fn default() -> Self {
        Self { turn: AtomicU32::new(0), heard: Mutex::new(VecDeque::with_capacity(HISTORY)) }
    }
}

impl Clock {
    pub fn turn(&self) -> u32 {
        self.turn.load(Ordering::Acquire)
    }

    pub fn next_turn(&self) -> u32 {
        self.turn.fetch_add(1, Ordering::AcqRel).wrapping_add(1)
    }

    fn heard(&self) -> MutexGuard<'_, VecDeque<Heard>> {
        self.heard.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What is heard at this moment. `None` = nothing of this turn yet. Stands still while there is nothing to hear,
    /// so the picture waits for the sound.
    pub fn place(&self, now: Instant) -> Option<Place> {
        let (turn, heard) = (self.turn(), self.heard());
        let last = heard.iter().rev().find(|h| h.turn == turn && h.when <= now)?;
        let since = now.duration_since(last.when).as_secs_f64() * last.first.rate.per_second();
        let past = (since as usize).min(last.length.saturating_sub(1));
        Some(Place { at: last.first.at + past as i64, run: last.first.run + past as u64, ..last.first })
    }

    /// The sound card is gone, and with it what it had not played yet.
    pub fn forget_after(&self, now: Instant) {
        self.heard().retain(|h| h.when <= now);
    }
}

/// The mixing thread's end.
pub(crate) struct Filler {
    pieces: Producer<Piece>,
    /// How many pieces to have ready.
    ahead: usize,
}

fn pieces_in(seconds: f64, rate: Rate) -> usize {
    (seconds * rate.per_second() / PIECE as f64).ceil() as usize
}

impl Filler {
    pub fn room(&self) -> usize {
        self.ahead.saturating_sub(MOST - self.pieces.slots())
    }

    /// Known when the sound card is open.
    pub fn set_rate(&mut self, rate: Rate) {
        self.ahead = pieces_in(AHEAD, rate).clamp(16, MOST);
    }

    /// Only call it when there is room.
    pub fn push(&mut self, piece: Piece) {
        _ = self.pieces.push(piece);
    }
}

/// The sound card's end. An output calls [`Feed::fill`] each time the card asks for more.
pub struct Feed {
    pieces: Consumer<Piece>,
    clock: Arc<Clock>,
    lost: Arc<AtomicBool>,
    now: Option<(Piece, usize)>,
    /// 0 = silent, 1 = playing. In between it fades in.
    level: f32,
    /// The last sample that was played.
    last: Stereo,
    /// What is left of a sound that was cut off. It fades out under what comes next, so a stop or a jump never clicks.
    tail: Stereo,
    /// What is not yet written in the clock.
    unsaid: VecDeque<Heard>,
}

/// Tells that the sound card is gone (unplugged, turned off), so another one is found.
#[derive(Clone)]
pub struct Alarm(Arc<AtomicBool>);

impl Alarm {
    pub fn ring(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub(crate) fn rang(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

pub(crate) fn feed(clock: Arc<Clock>) -> (Filler, Feed) {
    let (filler, pieces) = RingBuffer::new(MOST);
    let feed = Feed {
        pieces,
        clock,
        lost: Arc::default(),
        now: None,
        level: 0.0,
        last: [0.0; 2],
        tail: [0.0; 2],
        unsaid: VecDeque::with_capacity(HISTORY),
    };
    (Filler { pieces: filler, ahead: MOST }, feed)
}

impl Feed {
    pub fn alarm(&self) -> Alarm {
        Alarm(Arc::clone(&self.lost))
    }

    /// Is there enough to begin with, or to go on with? Asked by who can wait for it; a sound card can not.
    pub fn is_ready(&self, rate: Rate) -> bool {
        self.pieces.slots() >= pieces_in(BEFORE_START, rate).min(MOST / 2)
    }

    /// The next sound, never above full. `when`: the moment the first of it comes out of the loudspeakers.
    pub fn fill(&mut self, out: &mut [Stereo], rate: Rate, when: Instant) {
        self.drop_old();
        let mut done = 0;
        while let Some(rest) = out.get_mut(done..).filter(|r| !r.is_empty()) {
            let Some((piece, used)) = self.take(rate) else {
                self.cut_off();
                rest.iter_mut().for_each(|to| *to = self.next_sample([0.0; 2]));
                break;
            };
            let sound = piece.sound.get(used..piece.length).unwrap_or_default();
            let count = sound.len().min(rest.len());
            for (to, sample) in rest.iter_mut().zip(sound) {
                self.level = (self.level + 1.0 / FADE).min(1.0);
                *to = self.next_sample(sample.map(|s| s * self.level));
            }
            let first = Place { at: piece.at + used as i64, run: piece.run + used as u64, rate };
            let when = when + Duration::from_secs_f64(done as f64 / rate.per_second());
            self.say(Heard { turn: piece.turn, first, length: count, when });
            if used + count < piece.length {
                self.now = Some((piece, used + count));
            }
            done += count;
        }
        self.write_clock();
    }

    /// Sound from before a stop or a jump.
    fn drop_old(&mut self) {
        let turn = self.clock.turn();
        let mut old = self.now.take_if(|(p, _)| p.turn != turn).is_some();
        while self.pieces.peek().is_ok_and(|p| p.turn != turn) {
            _ = self.pieces.pop();
            old = true;
        }
        if old {
            self.cut_off();
        }
    }

    fn take(&mut self, rate: Rate) -> Option<(Piece, usize)> {
        if let Some(now) = self.now.take() {
            return Some(now);
        }
        if self.level == 0.0 && !self.is_ready(rate) {
            return None;
        }
        self.pieces.pop().ok().map(|p| (p, 0))
    }

    fn next_sample(&mut self, [left, right]: Stereo) -> Stereo {
        self.last = [left + self.tail[0], right + self.tail[1]].map(|s| s.clamp(-1.0, 1.0));
        self.tail = self.tail.map(|t| if t.abs() < 1e-4 { 0.0 } else { t * 0.96 });
        self.last
    }

    fn cut_off(&mut self) {
        if self.level > 0.0 {
            (self.level, self.tail) = (0.0, self.last);
        }
    }

    /// Pieces that follow each other in one call are one.
    fn say(&mut self, new: Heard) {
        if let Some(last) = self.unsaid.back_mut() {
            let length = last.length as u64;
            let follows = last.turn == new.turn
                && last.first.run + length == new.first.run
                && last.first.at + length as i64 == new.first.at;
            let gap = new.when.saturating_duration_since(last.when).as_secs_f64() * new.first.rate.per_second();
            if follows && (gap - length as f64).abs() < 1.0 {
                last.length += new.length;
                return;
            }
        }
        if self.unsaid.len() < HISTORY {
            self.unsaid.push_back(new);
        }
    }

    /// Does not wait for the window when it is just looking at the clock: then it is written the next time.
    fn write_clock(&mut self) {
        let Ok(mut heard) = self.clock.heard.try_lock() else { return };
        while let Some(new) = self.unsaid.pop_front() {
            if heard.len() >= HISTORY {
                heard.pop_front();
            }
            heard.push_back(new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_lost_sound_card_had_not_played_is_not_counted() {
        let (clock, rate, now) = (Arc::new(Clock::default()), Rate::HZ_48000, Instant::now());
        let (mut filler, mut feed) = feed(Arc::clone(&clock));
        for i in 0..20 {
            let (at, run) = (i * PIECE as i64, i as u64 * PIECE as u64);
            filler.push(Piece { turn: 0, at, run, length: PIECE, sound: [[0.5; 2]; PIECE] });
        }
        feed.fill(&mut [[0.0; 2]; 480], rate, now);
        feed.fill(&mut [[0.0; 2]; 480], rate, now + Duration::from_millis(300));
        clock.forget_after(now + Duration::from_millis(100));
        let later = clock.place(now + Duration::from_secs(1)).map(|p| p.at);
        assert_eq!(later, Some(479));
    }

    #[test]
    fn as_much_time_is_ready_at_every_rate() {
        for hz in [44_100, 48_000, 96_000, 192_000] {
            let (mut filler, _feed) = feed(Arc::default());
            let rate = Rate::new(hz).unwrap();
            filler.set_rate(rate);
            let seconds = (filler.room() * PIECE) as f64 / rate.per_second();
            assert!((0.19..0.22).contains(&seconds), "{hz}: {seconds}");
        }
    }
}
