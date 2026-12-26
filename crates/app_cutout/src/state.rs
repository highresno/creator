//! What the app knows about its cutouts, and which one is made next. No disk and no helper: only the choices, so they
//! can be tested.

use crate::fault::CutoutFault;
use crate::films::Marked;
use crate::order::{Order, Plan};
use crate::run::Job;
use crate::wants::Want;
use app_project::ItemId;
use app_render::Cover;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// So much memory for those that were last seen.
const MOST_BYTES: usize = 512 << 20;
/// Without a net it is tried again after this long.
const TRY_AGAIN: Duration = Duration::from_secs(30);
/// An export asks for one frame after the other. So many are made ready at once.
const AHEAD: i64 = 48;

/// What the helper is doing with one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Waits for its turn.
    Waiting,
    /// The models are fetched, the first time. In percent.
    Fetching(u8),
    /// The models are being read into the card.
    Loading,
    Making,
}

/// How far a cutout is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CutoutState {
    /// Frames made, and how many it needs.
    Working {
        stage: Stage,
        done: usize,
        all: usize,
    },
    Ready,
    Failed(CutoutFault),
}

/// What has been found out about an order.
pub(crate) struct Known {
    pub plan: Arc<Plan>,
    pub mark: Marked,
    /// Those that are on the disk.
    pub made: BTreeSet<i64>,
    pub fault: Option<(CutoutFault, Instant)>,
    /// How often the helper has died over it.
    pub crashes: u32,
    /// Those that lie in the store of the frozen ones too.
    pub frozen: BTreeSet<i64>,
}

impl Known {
    fn missing(&self, [first, last]: [i64; 2]) -> usize {
        let all = (last - first + 1).max(0) as usize;
        all - self.made.range(first..=last).count().min(all)
    }

    fn is_open(&self) -> bool {
        let again =
            |(fault, since): &(CutoutFault, Instant)| *fault == CutoutFault::Offline && since.elapsed() > TRY_AGAIN;
        self.fault.as_ref().is_none_or(again)
    }
}

/// The film that is being made waits for this.
#[derive(Debug, Clone)]
pub(crate) struct Urgent {
    pub name: String,
    pub order: Order,
    pub frame: i64,
}

pub(crate) struct Doing {
    pub job: u64,
    pub name: String,
    pub frames: [i64; 2],
    /// It began with the line this frame is on.
    near: i64,
    pub stage: Stage,
}

#[derive(Default)]
pub(crate) struct State {
    pub wants: Vec<(String, Want)>,
    pub known: HashMap<String, Known>,
    pub urgent: Vec<Urgent>,
    pub doing: Option<Doing>,
    jobs: u64,
    /// Frames made since the app began.
    pub count: u64,
    /// The card is needed for something else.
    pub hold: bool,
    /// Another number: the films may have changed on the disk.
    pub media_round: u64,
    pub interrupts: u64,
    /// The helper is not to be trusted with the card any more: a new one is started.
    pub is_spent: bool,
    /// Another number: what went wrong is tried again, so a picture that was told so may ask once more.
    pub round: u64,
    pub is_closing: bool,
    /// Something has happened since the keeper looked last.
    pub is_new: bool,
    /// What he has not been told yet.
    pub news: Vec<CutoutFault>,
    /// What went wrong last with each, so he is told once.
    said: HashMap<String, String>,
    covers: HashMap<(String, i64), (Arc<Cover>, u64)>,
    clock: u64,
}

impl State {
    pub fn cover(&mut self, name: &str, frame: i64) -> Option<Arc<Cover>> {
        self.clock += 1;
        let (cover, used) = self.covers.get_mut(&(name.to_owned(), frame))?;
        *used = self.clock;
        Some(cover.clone())
    }

    pub fn keep(&mut self, name: &str, frame: i64, cover: Arc<Cover>) {
        self.clock += 1;
        self.covers.insert((name.to_owned(), frame), (cover, self.clock));
        let mut bytes: usize = self.covers.values().map(|(c, _)| c.alpha.len()).sum();
        while bytes > MOST_BYTES {
            let Some(oldest) = self.covers.iter().min_by_key(|(_, (_, used))| *used).map(|(k, _)| k.clone()) else {
                break;
            };
            bytes -= self.covers.remove(&oldest).map_or(0, |(c, _)| c.alpha.len());
        }
    }

    /// The films may be other ones now, so all of it is looked up again. What went wrong is tried again too.
    pub fn forget(&mut self) {
        self.known.clear();
        self.covers.clear();
        // It would tell of the film as it was.
        self.doing = None;
    }

    /// Those that went wrong are looked up again.
    pub fn retry(&mut self) {
        self.known.retain(|_, known| known.fault.is_none());
        if self.doing.as_ref().is_some_and(|doing| !self.known.contains_key(&doing.name)) {
            self.doing = None;
        }
        // When it goes wrong once more he is told once more.
        self.said.clear();
        self.round += 1;
    }

    /// It was made, but what is on the disk is broken or gone.
    pub fn lost(&mut self, name: &str, frame: i64) {
        let Some(known) = self.known.get_mut(name) else { return };
        if known.made.remove(&frame) {
            known.frozen.remove(&frame);
            self.doing.take_if(|doing| doing.name == name);
            self.is_new = true;
        }
    }

    /// Orders nothing is known about yet.
    pub fn unknown(&self) -> Vec<(String, Order)> {
        let wanted = self.wants.iter().map(|(name, want)| (name, &want.order));
        let all = self.urgent.iter().map(|u| (&u.name, &u.order)).chain(wanted);
        all.filter(|(name, _)| !self.known.contains_key(*name)).map(|(n, o)| (n.clone(), o.clone())).collect()
    }

    /// What the helper is to do now, when it is not what it does already. `Some(None)` = nothing.
    pub fn next(&mut self) -> Option<Option<Job>> {
        let Some((name, order, frames, near)) = self.first() else {
            return self.doing.take().map(|_| None);
        };
        let line = |frame| self.known.get(&name).map(|known| known.plan.place(frame).0);
        let is_same = self.doing.as_ref().is_some_and(|doing| {
            // He looks at another line, as the other side of where he painted: that one first, then.
            let is_side = line(doing.near) == line(near) || self.is_made(&name, near);
            doing.name == name && doing.frames == frames && is_side
        });
        if is_same {
            return None;
        }
        if self.known.get_mut(&name).is_some_and(|known| known.fault.take().is_some()) {
            self.round += 1;
        }
        let mark = self.known.get(&name).map(|known| known.mark.clone()).unwrap_or_default();
        self.jobs += 1;
        self.doing = Some(Doing { job: self.jobs, name, frames, near, stage: Stage::Waiting });
        Some(Some(Job { id: self.jobs, order, frames, near, mark }))
    }

    pub fn is_made(&self, name: &str, frame: i64) -> bool {
        self.known.get(name).is_some_and(|known| known.made.contains(&frame))
    }

    fn first(&self) -> Option<(String, Order, [i64; 2], i64)> {
        let is_open = |name: &str| self.known.get(name).filter(|known| known.is_open());
        for urgent in &self.urgent {
            if is_open(&urgent.name).is_none_or(|known| known.made.contains(&urgent.frame)) {
                continue;
            }
            let of = |(name, want): &&(String, Want)| *name == urgent.name && holds(want.frames, urgent.frame);
            let frames = self.wants.iter().find(of).map(|(_, want)| want.frames);
            let block = urgent.frame.div_euclid(AHEAD) * AHEAD;
            let frames = frames.unwrap_or([block, block + AHEAD - 1]);
            return Some((urgent.name.clone(), urgent.order.clone(), frames, urgent.frame));
        }
        let open = self.wants.iter().filter(|(name, _)| is_open(name).is_some());
        let mut open = open.filter(|(name, want)| self.known.get(name).is_some_and(|k| k.missing(want.frames) > 0));
        open.next()
            .map(|(name, want)| (name.clone(), want.order.clone(), want.frames, want.near.unwrap_or(want.frames[0])))
    }

    /// The job that is being done, when it is this one. News of others is old.
    pub fn doing(&mut self, job: u64) -> Option<(&mut Doing, &mut Known)> {
        let doing = self.doing.as_mut().filter(|doing| doing.job == job)?;
        let known = self.known.get_mut(&doing.name)?;
        Some((doing, known))
    }

    /// It could not be done.
    pub fn failed(&mut self, job: u64, fault: CutoutFault) {
        let Some((doing, known)) = self.doing(job) else { return };
        let name = doing.name.clone();
        known.fault = Some((fault.clone(), Instant::now()));
        self.doing = None;
        self.is_spent |= matches!(fault, CutoutFault::Memory | CutoutFault::Runtime(_));
        self.say(&name, &fault);
    }

    /// Only of what is in the project: whoever makes a film is told in another way.
    pub fn say(&mut self, name: &str, fault: &CutoutFault) {
        let is_new = self.said.insert(name.to_owned(), fault.code().to_owned()).is_none_or(|was| was != fault.code());
        if is_new && *fault != CutoutFault::Canceled && self.wants.iter().any(|(n, _)| n == name) {
            self.news.push(fault.clone());
        }
    }

    pub fn has_failed(&self) -> bool {
        self.wants.iter().any(|(name, _)| self.known.get(name).is_some_and(|known| known.fault.is_some()))
    }

    pub fn made(&self, item: ItemId) -> Vec<[i64; 2]> {
        let want = self.wants.iter().find(|(_, want)| want.item == item);
        let Some((known, [first, last])) = want.and_then(|(name, want)| Some((self.known.get(name)?, want.frames)))
        else {
            return Vec::new();
        };
        let mut out: Vec<[i64; 2]> = Vec::new();
        for frame in known.made.range(first..=last.max(first)) {
            match out.last_mut().filter(|[_, end]| end + 1 == *frame) {
                Some([_, end]) => *end = *frame,
                None => out.push([*frame; 2]),
            }
        }
        out
    }

    pub fn of_item(&self, item: ItemId) -> Option<CutoutState> {
        let (name, want) = self.wants.iter().find(|(_, want)| want.item == item)?;
        let all = (want.frames[1] - want.frames[0] + 1).max(0) as usize;
        let known = self.known.get(name);
        if let Some((fault, _)) = known.and_then(|k| k.fault.as_ref()) {
            return Some(CutoutState::Failed(fault.clone()));
        }
        let missing = known.map_or(all, |known| known.missing(want.frames));
        if missing == 0 {
            return Some(CutoutState::Ready);
        }
        let stage = self.doing.as_ref().filter(|doing| doing.name == *name).map_or(Stage::Waiting, |doing| doing.stage);
        Some(CutoutState::Working { stage, done: all - missing, all })
    }
}

fn holds([first, last]: [i64; 2], frame: i64) -> bool {
    (first..=last).contains(&frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::order::Edge;
    use crate::order::tests::{order, stroke};
    use app_frames::FileMark;

    fn with(wants: &[(&str, [i64; 2], Option<i64>)]) -> State {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mark = FileMark::of(file.path()).unwrap();
        let mut state = State::default();
        for (name, frames, near) in wants {
            let order = order(file.path(), vec![stroke(50, false, &[[1.0, 1.0]])], Edge::Hair);
            let plan = Plan::new(&order, &mark).unwrap().into();
            let (made, frozen, mark) = (BTreeSet::new(), BTreeSet::new(), Marked::default());
            let known = Known { plan, mark, made, fault: None, crashes: 0, frozen };
            state.known.insert((*name).to_owned(), known);
            let item = serde_json::from_value(state.wants.len().into()).unwrap();
            let want = Want { item, order, frames: *frames, near: *near, frozen: false };
            state.wants.push(((*name).to_owned(), want));
        }
        state
    }

    #[test]
    fn it_goes_on_with_what_it_does_until_something_else_is_more_wanted() {
        let mut state = with(&[("a", [0, 99], Some(70)), ("b", [0, 9], None)]);
        let first = state.next().unwrap().unwrap();
        assert_eq!((first.frames, first.near), ([0, 99], 70));
        assert!(state.next().is_none());
        // He goes to before where he painted.
        state.wants[0].1.near = Some(20);
        assert_eq!(state.next().unwrap().unwrap().near, 20);
        state.known.get_mut("a").unwrap().made.extend(0..100);
        assert_eq!(state.next().unwrap().unwrap().frames, [0, 9]);
        let film = state.wants[0].1.order.clone();
        state.urgent.push(Urgent { name: "a".to_owned(), order: film, frame: 120 });
        assert_eq!(state.next().unwrap().unwrap().frames, [96, 143]);
        state.urgent.clear();
        state.wants.clear();
        assert_eq!(state.next(), Some(None));
        assert!(state.next().is_none());
    }

    #[test]
    fn what_could_not_be_done_is_left_alone() {
        let mut state = with(&[("a", [0, 9], None), ("b", [0, 9], None)]);
        let job = state.next().unwrap().unwrap().id;
        state.failed(job, CutoutFault::Memory);
        assert_eq!(state.of_item(state.wants[0].1.item), Some(CutoutState::Failed(CutoutFault::Memory)));
        state.next().unwrap().unwrap();
        assert_eq!(state.doing.as_ref().unwrap().name, "b");
        state.failed(job, CutoutFault::Offline);
        assert!(state.doing.is_some(), "news of an old job counts for nothing");
        assert!(state.is_spent);
    }

    #[test]
    fn without_a_net_it_is_tried_again_and_then_it_is_as_if_nothing_was_wrong() {
        let mut state = with(&[("a", [0, 9], None)]);
        let job = state.next().unwrap().unwrap().id;
        state.failed(job, CutoutFault::Offline);
        assert_eq!((state.next(), state.has_failed()), (None, true));
        let before = Instant::now().checked_sub(TRY_AGAIN * 2).unwrap();
        state.known.get_mut("a").unwrap().fault.as_mut().unwrap().1 = before;
        assert!(state.next().unwrap().unwrap().id > job);
        assert_eq!((state.has_failed(), state.round), (false, 1));
    }

    #[test]
    fn a_frame_that_is_lost_is_made_again_and_a_film_that_was_changed_too() {
        let mut state = with(&[("a", [0, 9], None)]);
        let first = state.next().unwrap().unwrap().id;
        state.known.get_mut("a").unwrap().made.extend(0..10);
        assert_eq!(state.next(), Some(None));
        state.lost("a", 3);
        let again = state.next().unwrap().unwrap().id;
        assert!(again > first && state.is_new);
        state.forget();
        assert!(state.doing(again).is_none() && state.doing.is_none());
    }
}
