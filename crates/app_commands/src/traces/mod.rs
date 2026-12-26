//! Tracks: what is flat in a film and is followed through it. The way to the tracker, how far it is, and the commands.
//!
//! In code it is a trace, since a track is already a row of the timeline.

mod close;
mod laid;
mod reach;
mod repair;
mod runs;
mod view;

pub use close::{CloseLook, CloseShot};
pub(crate) use repair::{TraceDrag, begin_trace};
pub(crate) use runs::first_frame_of;
pub use runs::{TraceLook, TracePart};
pub use view::{Grip, Reference, TraceSettings, TraceView};

use crate::add_cmds::{NewLayer, add_new_layer};
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Notice, Reason, ViewTool};
use app_cutout::is_film;
use app_project::content::{FoundPose, HintWay, Trace};
use app_project::schema::TRACED;
use app_project::{Address, EditError, LayerId, LayerKind, Value};
use app_trace::{Leg, News, Told, TraceLink, What};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// So long after the last key it is followed again. He presses it many times on end.
const PATIENCE: Duration = Duration::from_millis(900);

/// The default has no way, as on a computer where it could not be made: then nothing is followed.
#[derive(Default)]
pub struct Traces {
    link: Option<Arc<TraceLink>>,
    busy: BTreeMap<LayerId, Busy>,
    /// Frames he has nudged with the keys, when they are followed again, and the step that was.
    waits: BTreeMap<LayerId, (i64, Instant, u64)>,
}

struct Busy {
    job: u64,
    /// What is found belongs to this step of his.
    step: u64,
    /// What is left of it.
    legs: Vec<Leg>,
}

impl Traces {
    pub fn start(&mut self, link: Arc<TraceLink>) {
        self.link = Some(link);
    }

    /// It is followed now, or will be in a moment.
    pub fn is_busy(&self, trace: LayerId) -> bool {
        self.busy.contains_key(&trace) || self.waits.contains_key(&trace)
    }

    /// Something is to begin by itself after so long.
    pub fn wakes_in(&self) -> Option<Duration> {
        self.waits.values().map(|(_, at, _)| at.saturating_duration_since(Instant::now())).min()
    }

    fn stop(&mut self, trace: LayerId) {
        self.busy.remove(&trace);
        self.waits.remove(&trace);
        self.link.iter().for_each(|link| link.stop(trace));
    }
}

pub fn commands() -> Vec<Command> {
    use HintWay::{Back, Forward};
    let mut all = vec![
        Command::new("trace.new", Need::Check(some_film), ActsOn::NotLayers, App::new_traces),
        Command::new("trace.render_back", Need::Check(|app| app.can_run_traces(Back)), ActsOn::AllSelected, |app| {
            app.run_traces(Back)
        }),
        Command::new(
            "trace.render_forward",
            Need::Check(|app| app.can_run_traces(Forward)),
            ActsOn::AllSelected,
            |app| app.run_traces(Forward),
        ),
        Command::new("trace.stop", Need::Check(some_busy), ActsOn::NotLayers, |app| {
            app.traces_at_hand().into_iter().for_each(|trace| app.traces.stop(trace));
            Ok(())
        }),
        Command::looks("trace.previous_mark", Need::Check(|app| app.can_go_to_repair(Back)), |app| {
            app.go_to_repair(Back)
        }),
        Command::looks("trace.next_mark", Need::Check(|app| app.can_go_to_repair(Forward)), |app| {
            app.go_to_repair(Forward);
        }),
    ];
    all.extend(view::commands());
    all.extend(laid::commands());
    all
}

pub(crate) fn some_film(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!app.films_picked().is_empty(), "no_film_picked")
}

fn some_busy(app: &App) -> Result<(), Reason> {
    when(app.some_trace()?.iter().any(|trace| app.traces.is_busy(*trace)), "nothing_runs")
}

impl App {
    pub(crate) fn films_picked(&self) -> Vec<LayerId> {
        let project = self.store.project();
        let mut all = self.targets();
        all.retain(|id| project.layer(*id).is_some_and(|layer| is_film(project, layer)));
        all
    }

    /// The picked tracks that may be changed.
    pub(crate) fn traces_at_hand(&self) -> Vec<LayerId> {
        let project = self.store.project();
        let mut all = self.targets();
        all.retain(|id| project.layer(*id).is_some_and(|l| l.kind == LayerKind::Trace));
        all
    }

    pub(crate) fn some_trace(&self) -> Result<Vec<LayerId>, Reason> {
        Need::Targets.check(self)?;
        let all = self.traces_at_hand();
        when(!all.is_empty(), "no_trace")?;
        Ok(all)
    }

    /// One on each picked film, right above it. Then he draws on it.
    fn new_traces(&mut self) -> Result<(), EditError> {
        let (films, frame) = (self.films_picked(), self.session.frame);
        let comp = self.session.comp;
        let made = self.store.edit("trace.new", self.place(), |e| {
            let new = |film: &LayerId| {
                let over = e.project().layer(*film).map(|l| l.span);
                let place = NewLayer { comp, below: Some(*film), over, from: None };
                let (_, trace) = add_new_layer(e, place, &LayerKind::Trace)?;
                e.set_parent(trace, Some(*film), frame)?;
                Ok(trace)
            };
            films.iter().map(new).collect::<Result<Vec<_>, EditError>>()
        })?;
        self.show_trace_rows(&made);
        self.pick_new(made);
        self.session.view_tool = ViewTool::Pen;
        Ok(())
    }

    /// Once for each frame of the window.
    pub(crate) fn look_after_traces(&mut self) {
        let Some(link) = self.traces.link.clone() else { return };
        // While he drags the project is not what it will be.
        if self.store.is_dragging() {
            return;
        }
        let mut found: BTreeMap<LayerId, Vec<Told>> = BTreeMap::new();
        for News { job, trace, what } in link.take_news() {
            if self.traces.busy.get(&trace).is_none_or(|b| b.job != job) {
                continue;
            }
            match what {
                What::Told(told) => found.entry(trace).or_default().push(told),
                What::Done => self.take_found(trace, found.remove(&trace).unwrap_or_default(), true),
                What::Fault(why) => {
                    self.take_found(trace, found.remove(&trace).unwrap_or_default(), true);
                    self.notices.push(Notice::new(why.code(), ""));
                }
            }
        }
        for (trace, told) in found {
            self.take_found(trace, told, false);
        }
        let now = Instant::now();
        let due: Vec<_> =
            self.traces.waits.iter().filter(|(_, (_, at, _))| *at <= now).map(|(t, w)| (*t, *w)).collect();
        for (trace, (frame, _, step)) in due {
            self.traces.waits.remove(&trace);
            self.follow_again(trace, frame, false, Some(step));
        }
    }

    fn take_found(&mut self, trace: LayerId, told: Vec<Told>, is_over: bool) {
        let Some(busy) = self.traces.busy.get_mut(&trace) else { return };
        let frames = told.iter().filter_map(|t| if let Told::Found(all) = t { all.last() } else { None });
        for frame in frames.map(|f| f.frame) {
            let is_on = |leg: &Leg| (leg.from.min(leg.to)..=leg.from.max(leg.to)).contains(&frame);
            busy.legs.iter_mut().find(|leg| is_on(leg)).into_iter().for_each(|leg| leg.from = frame);
            busy.legs.retain(|leg| leg.from != leg.to);
        }
        let step = busy.step;
        if is_over {
            self.traces.busy.remove(&trace);
        }
        let is_there = self.store.project().layer(trace).is_some();
        let goes_on =
            is_there && (told.is_empty() || self.store.fill_in(step, &traced(trace), |value| take_in(value, &told)));
        if !goes_on {
            self.traces.stop(trace);
        }
    }
}

pub(crate) fn traced(trace: LayerId) -> Address {
    Address::layer(trace, TRACED)
}

fn take_in(value: &mut Value, told: &[Told]) {
    let Value::Trace(trace) = value else { return };
    let trace: &mut Trace = Arc::make_mut(trace);
    for told in told {
        match told {
            Told::Laid(anchor) => {
                if let Some(pose) = trace.anchors.get_mut(&anchor.frame) {
                    *pose = anchor.pose.into();
                }
            }
            Told::Found(all) => {
                let is_vouched = |f: &i64| trace.base == Some(*f) || trace.anchors.contains_key(f);
                let new: Vec<_> = all.iter().filter(|f| !is_vouched(&f.frame)).collect();
                let new = new.into_iter().map(|f| (f.frame, FoundPose { at: f.pose.into(), sure: f.sure as f32 }));
                trace.found.extend(new);
            }
        }
    }
}
