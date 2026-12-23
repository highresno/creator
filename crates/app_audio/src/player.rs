//! Plays a comp. The sound card's own clock is the time: the picture asks which frame is heard now and shows that one.

use crate::feed::{Alarm, Clock, Filler, PIECE, Piece, Place, feed};
use crate::mixer::{BLOCK, Faults, MixInput, Mixer};
use crate::output::{Opened, SilentOutput, SoundOutput};
use crate::rate::Rate;
use crate::reader::SoundReader;
use app_time::Frame;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How often the mixing thread looks for room while playing.
const LOOK: Duration = Duration::from_millis(4);
/// The sound card is kept for a while after a stop, so the next start is quick.
const KEEP_OPEN: Duration = Duration::from_secs(10);

enum Ask {
    Play { turn: u32, input: MixInput, from: Frame },
    Change(MixInput),
    Stop,
}

/// The one that plays. All of it can be called from the window: nothing here waits.
pub struct Player {
    asks: Sender<Ask>,
    clock: Arc<Clock>,
    faults: Arc<Mutex<Faults>>,
    playing: Option<Playing>,
}

struct Playing {
    input: MixInput,
    from: Frame,
    /// What was answered last. A clock may tremble; the picture never goes back because of it.
    last: Option<Place>,
}

impl Player {
    pub fn new(reader: Arc<dyn SoundReader>, output: Box<dyn SoundOutput>) -> Self {
        let (asks, inbox) = channel();
        let (clock, faults) = (Arc::new(Clock::default()), Arc::new(Mutex::new(Faults::new())));
        let (their_clock, their_faults) = (Arc::clone(&clock), Arc::clone(&faults));
        // It ends by itself: when the player is gone, so is the sender.
        std::thread::spawn(move || {
            Engine { reader, output, clock: their_clock, faults: their_faults, card: None, going: None }.run(&inbox);
        });
        Self { asks, clock, faults, playing: None }
    }

    /// Plays from a frame, round and round in the range of the comp. From outside the range it begins at its start.
    /// Also for a jump while it plays.
    pub fn play(&mut self, input: MixInput, from: Frame) {
        let Some(comp) = input.project.comp(input.comp) else {
            self.stop();
            return;
        };
        let from = if comp.range.contains(from) { from } else { comp.range.start };
        let turn = self.clock.next_turn();
        self.playing = Some(Playing { input: input.clone(), from, last: None });
        _ = self.asks.send(Ask::Play { turn, input, from });
    }

    /// Something was edited while it plays: a volume, a layer, solo. Heard within 0.2 s, without a gap.
    /// Does nothing when it does not play. Another comp is a new `play`.
    pub fn change(&mut self, input: MixInput) {
        let Some(playing) = &mut self.playing else { return };
        if input.project.comp(input.comp).is_none() || input.comp != playing.input.comp {
            self.stop();
            return;
        }
        playing.input = input.clone();
        _ = self.asks.send(Ask::Change(input));
    }

    pub fn stop(&mut self) {
        if self.playing.take().is_some() {
            self.clock.next_turn();
            _ = self.asks.send(Ask::Stop);
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playing.is_some()
    }

    /// The frame to show now: the one that is heard. Stays on the first frame until the sound comes out, and waits
    /// when the sound has to wait. `None` when it does not play.
    pub fn frame(&mut self) -> Option<Frame> {
        self.frame_at(Instant::now())
    }

    /// The same at another moment, such as when the next picture will be on the screen.
    pub fn frame_at(&mut self, now: Instant) -> Option<Frame> {
        let playing = self.playing.as_mut()?;
        let fps = playing.input.project.comp(playing.input.comp)?.fps;
        if let Some(new) = self.clock.place(now)
            && playing.last.is_none_or(|last| new.rate != last.rate || new.run > last.run)
        {
            playing.last = Some(new);
        }
        Some(playing.last.map_or(playing.from, |place| place.rate.frame_at(place.at, fps)))
    }

    /// Files that could not be heard since playing began.
    pub fn faults(&self) -> Faults {
        self.faults.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// The mixing thread.
struct Engine {
    reader: Arc<dyn SoundReader>,
    output: Box<dyn SoundOutput>,
    clock: Arc<Clock>,
    faults: Arc<Mutex<Faults>>,
    card: Option<Card>,
    going: Option<Going>,
}

struct Card {
    mixer: Mixer,
    filler: Filler,
    alarm: Alarm,
    /// Only keeps time, because the real one would not open.
    instead: bool,
    /// Dropped = closed.
    _open: Opened,
}

/// What is mixed next.
struct Going {
    turn: u32,
    input: MixInput,
    from: Frame,
    /// `None` until there is a sound card: only then the rate is known.
    next: Option<Place>,
}

impl Engine {
    fn run(mut self, inbox: &Receiver<Ask>) {
        while let Ok(ask) = self.next_ask(inbox) {
            match ask {
                Some(Ask::Play { turn, input, from }) => {
                    self.set_faults(|f| f.clear());
                    // Perhaps there is a sound card again.
                    self.card.take_if(|c| c.instead);
                    self.going = Some(Going { turn, input, from, next: None });
                }
                Some(Ask::Change(input)) => {
                    if let Some(going) = &mut self.going {
                        going.input = input;
                    }
                }
                Some(Ask::Stop) => self.going = None,
                None => {}
            }
            self.work();
        }
    }

    /// Waits as long as there is nothing to do. `Ok(None)` = nothing was asked, go on. `Err` = the player is gone.
    fn next_ask(&mut self, inbox: &Receiver<Ask>) -> Result<Option<Ask>, TryRecvError> {
        let has_room = self.card.as_ref().is_some_and(|c| c.filler.room() >= BLOCK / PIECE);
        let wait = match (&self.going, &self.card) {
            (Some(_), _) if has_room => Duration::ZERO,
            (Some(_), _) => LOOK,
            (None, Some(_)) => KEEP_OPEN,
            (None, None) => return inbox.recv().map(Some).map_err(|_| TryRecvError::Disconnected),
        };
        match inbox.recv_timeout(wait) {
            Ok(ask) => Ok(Some(ask)),
            Err(RecvTimeoutError::Disconnected) => Err(TryRecvError::Disconnected),
            Err(RecvTimeoutError::Timeout) => {
                if self.going.is_none() {
                    self.card = None;
                }
                Ok(None)
            }
        }
    }

    fn work(&mut self) {
        if self.card.as_ref().is_some_and(|c| c.alarm.rang()) {
            self.card = None;
            let now = Instant::now();
            self.clock.forget_after(now);
            // On the next card it goes on where he heard it last.
            if let Some(going) = self.going.as_mut().filter(|g| g.turn == self.clock.turn()) {
                going.next = self.clock.place(now);
            }
        }
        // One from before a newer start or a stop is not worth mixing: that ask is on its way.
        let Some(going) = self.going.as_mut().filter(|g| g.turn == self.clock.turn()) else { return };
        if self.card.is_none() {
            self.card = open(&*self.output, &self.reader, &self.clock);
        }
        let Some(card) = &mut self.card else { return };
        let pieces = BLOCK / PIECE;
        if card.filler.room() < pieces {
            return;
        }
        let faults = going.mix(card, pieces);
        if !faults.is_empty() {
            self.set_faults(|f| f.extend(faults));
        }
    }

    fn set_faults(&self, change: impl FnOnce(&mut Faults)) {
        change(&mut self.faults.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

fn open(output: &dyn SoundOutput, reader: &Arc<dyn SoundReader>, clock: &Arc<Clock>) -> Option<Card> {
    let start = |output: &dyn SoundOutput, instead: bool| {
        let (filler, feed) = feed(Arc::clone(clock));
        let alarm = feed.alarm();
        output.open(feed).map(|open| Card {
            mixer: Mixer::new(Arc::clone(reader), open.rate),
            filler,
            alarm,
            instead,
            _open: open,
        })
    };
    // Without a sound card the picture still plays.
    start(output, false).or_else(|_| start(&SilentOutput, true)).ok()
}

impl Going {
    /// Mixes up to the end of a block of the mixer, or to the end of the range, and hands it over.
    fn mix(&mut self, card: &mut Card, pieces: usize) -> Faults {
        let Some(comp) = self.input.project.comp(self.input.comp) else { return Faults::new() };
        let rate = card.mixer.rate();
        let edge = |frame| rate.first_sample(frame, comp.fps);
        let (start, end) = (edge(comp.range.start), edge(comp.range.end));
        let mut place = match self.next {
            Some(place) if place.rate == rate => place,
            Some(place) => moved(place, rate),
            None => Place { at: edge(self.from), run: 0, rate },
        };
        if !(start..end).contains(&place.at) {
            place.at = start;
        }
        let to_grid = BLOCK - place.at.rem_euclid(BLOCK as i64) as usize;
        let left = usize::try_from(end - place.at).unwrap_or(0);
        let mut sound = [[0.0; 2]; BLOCK];
        let count = to_grid.min(left).min(pieces * PIECE);
        let sound = sound.get_mut(..count).unwrap_or_default();
        let faults = card.mixer.mix(&self.input, place.at, sound);
        for part in sound.chunks(PIECE) {
            let mut piece =
                Piece { turn: self.turn, at: place.at, run: place.run, length: part.len(), sound: [[0.0; 2]; PIECE] };
            piece.sound.iter_mut().zip(part).for_each(|(to, from)| *to = *from);
            card.filler.push(piece);
            place.at += part.len() as i64;
            place.run += part.len() as u64;
        }
        self.next = Some(place);
        faults
    }
}

/// The same place on a sound card with another rate.
fn moved(place: Place, rate: Rate) -> Place {
    let by = rate.per_second() / place.rate.per_second();
    Place { at: (place.at as f64 * by).round() as i64, run: (place.run as f64 * by).round() as u64, rate }
}
