//! Camera tracks: how a film was filmed, so that what he adds stands in it. The way to the solver, how far it is, and the
//! commands.
//!
//! In code it is a survey, since a track is already a row of the timeline, and a camera a layer that films.

mod filmed;
mod room;
mod touch;
mod view;

pub(crate) use touch::RoomDrag;
pub use view::Doubt;
pub use view::{POOR, RoomDot, SurveyFrame, SurveyState};

use crate::add_cmds::{NewLayer, add_new_layer};
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Notice, Reason};
use app_project::content::Survey;
use app_project::schema::SURVEYED;
use app_project::{Address, Comp, EditError, Layer, LayerId, LayerKind, MediaItem, Project, Thing, Value};
use app_survey::{Job, News, SolveFault, SurveyFault, SurveyLink, What, joined, kept_size};
use app_time::Frame;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

/// The default has no way, as on a computer where it could not be made: then nothing is worked out.
#[derive(Default)]
pub struct Surveys {
    link: Option<Arc<SurveyLink>>,
    busy: BTreeMap<LayerId, Busy>,
}

struct Busy {
    job: u64,
    /// What is found belongs to this step of his.
    step: u64,
    part: f64,
    /// What was known and said when it began.
    asked: Arc<Survey>,
}

impl Surveys {
    pub fn start(&mut self, link: Arc<SurveyLink>) {
        self.link = Some(link);
    }

    /// How far it is with this one, from 0 to 1. `None` = it is not at work.
    pub fn part(&self, survey: LayerId) -> Option<f64> {
        self.busy.get(&survey).map(|busy| busy.part)
    }

    fn stop(&mut self, survey: LayerId) {
        self.busy.remove(&survey);
        self.link.iter().for_each(|link| link.stop(survey));
    }
}

/// Those of the films and the cameras he has picked too.
const TRACKS: ActsOn = ActsOn::Picked("camera tracks");

pub fn commands() -> Vec<Command> {
    let mut all = vec![
        Command::new("survey.new", Need::Check(crate::traces::some_film), ActsOn::NotLayers, App::new_surveys),
        Command::new("survey.solve", Need::Check(some_idle), TRACKS, App::solve_again),
        Command::new("survey.stop", Need::Check(some_busy), ActsOn::NotLayers, |app| {
            app.surveys_at_hand().into_iter().for_each(|survey| app.surveys.stop(survey));
            Ok(())
        }),
    ];
    all.extend(room::commands());
    all.extend(filmed::commands());
    all
}

fn some_busy(app: &App) -> Result<(), Reason> {
    when(app.some_survey()?.iter().any(|id| app.surveys.part(*id).is_some()), "nothing_runs")
}

fn some_idle(app: &App) -> Result<(), Reason> {
    let all = app.some_survey()?;
    when(all.iter().any(|id| app.surveys.part(*id).is_none()), "already_running")?;
    when(all.iter().any(|id| app.filmed(*id).is_some()), "no_film_picked")
}

/// A camera track with the film it is about.
struct Filmed<'a> {
    comp: &'a Arc<Comp>,
    layer: &'a Layer,
    survey: &'a Arc<Survey>,
    film: &'a Layer,
    media: &'a MediaItem,
}

impl Filmed<'_> {
    /// The sizes of the film and of the comp.
    fn sizes(&self) -> [[f64; 2]; 2] {
        [self.media.facts.size, self.comp.size].map(|size| size.map(f64::from))
    }
}

pub(crate) fn surveyed(survey: LayerId) -> Address {
    Address::layer(survey, SURVEYED)
}

/// The camera track a layer is, hangs on, or has lying on it.
fn survey_of(project: &Project, comp: &Comp, layer: &Layer) -> Vec<LayerId> {
    let is_survey = |id: &LayerId| project.layer(*id).is_some_and(|l| l.kind == LayerKind::Survey);
    if layer.kind == LayerKind::Survey {
        return vec![layer.id];
    }
    let above = layer.parent.filter(is_survey);
    let on_it = comp.layers().filter(|l| l.parent == Some(layer.id) && l.kind == LayerKind::Survey).map(|l| l.id);
    above.into_iter().chain(on_it).collect()
}

impl App {
    /// The camera tracks of what he has picked, each once.
    pub(crate) fn surveys_at_hand(&self) -> Vec<LayerId> {
        let (Some(comp), project) = (self.comp(), self.store.project()) else { return Vec::new() };
        let mut all = Vec::new();
        for layer in self.targets().into_iter().filter_map(|id| comp.layer(id)) {
            all.extend(survey_of(project, comp, layer));
        }
        let mut seen = BTreeSet::new();
        all.retain(|id| seen.insert(*id) && comp.layer(*id).is_some_and(|l| !comp.is_locked(l)));
        all
    }

    /// Those he has picked themselves. Then their points are seen, and the pointer works on them.
    pub(crate) fn surveys_picked(&self) -> Vec<LayerId> {
        let mut all = self.targets();
        all.retain(|id| self.filmed(*id).is_some());
        all
    }

    fn some_survey(&self) -> Result<Vec<LayerId>, Reason> {
        Need::Targets.check(self)?;
        let all = self.surveys_at_hand();
        when(!all.is_empty(), "no_survey")?;
        Ok(all)
    }

    fn filmed(&self, survey: LayerId) -> Option<Filmed<'_>> {
        let project = self.store.project();
        let comp = project.comp_of(Thing::Layer(survey))?;
        let layer = comp.layer(survey)?;
        let film = comp.layer(layer.parent?).filter(|l| app_cutout::is_film(project, l))?;
        Some(Filmed { comp, layer, survey: layer.survey()?, film, media: self.film_media(film)? })
    }

    /// One on each picked film, right above it, and the work begins at once.
    fn new_surveys(&mut self) -> Result<(), EditError> {
        let (films, frame, comp) = (self.films_picked(), self.session.frame, self.session.comp);
        let made = self.store.edit("survey.new", self.place(), |e| {
            let new = |film: &LayerId| {
                let over = e.project().layer(*film).map(|l| l.span);
                let place = NewLayer { comp, below: Some(*film), over, from: None };
                let (_, survey) = add_new_layer(e, place, &LayerKind::Survey)?;
                e.set_parent(survey, Some(*film), frame)?;
                Ok(survey)
            };
            films.iter().map(new).collect::<Result<Vec<_>, EditError>>()
        })?;
        self.pick_new(made.iter().copied());
        self.solve_all(&made);
        Ok(())
    }

    /// Without the points he has taken away, and with those he has set himself.
    fn solve_again(&mut self) -> Result<(), EditError> {
        let mut all = self.surveys_at_hand();
        all.retain(|id| self.surveys.part(*id).is_none() && self.filmed(*id).is_some());
        self.change_surveys("survey.solve", &all, |_, survey| survey.asked = survey.asked.wrapping_add(1))?;
        self.solve_all(&all);
        Ok(())
    }

    /// The same change to each of these, in one step.
    fn change_surveys(
        &mut self,
        step: &'static str,
        all: &[LayerId],
        change: impl Fn(LayerId, &mut Survey),
    ) -> Result<(), EditError> {
        self.store.edit(step, self.place(), |e| {
            all.iter().try_for_each(|id| {
                let Some(old) = e.project().layer(*id).and_then(|l| l.survey()) else { return Ok(()) };
                let mut new = Survey::clone(old);
                change(*id, &mut new);
                e.change_value(&surveyed(*id), Frame(0), &Value::Survey(new.into()), false)
            })
        })
    }

    fn solve_all(&mut self, all: &[LayerId]) {
        let (Some(link), Some(step)) = (self.surveys.link.clone(), self.store.last_step()) else { return };
        for survey in all {
            let Some(job) = self.survey_job(*survey) else { continue };
            let asked = job.known.clone();
            match link.begin(job) {
                Ok(job) => {
                    self.surveys.busy.insert(*survey, Busy { job, step, part: 0.0, asked });
                }
                Err(why) => log::error!("a camera is not worked out: {why}"),
            }
        }
    }

    fn survey_job(&self, survey: LayerId) -> Option<Job> {
        let on = self.filmed(survey)?;
        let here = self.session.comp.map(|comp| (comp, self.session.frame));
        Some(Job {
            survey,
            film: PathBuf::from(&on.media.path),
            fps: on.media.facts.fps?,
            size: on.media.facts.size,
            frames: self.store.project().film_use(on.comp, on.film, here)?.frames,
            left_out: self.left_out(survey, on.film.id),
            known: on.survey.clone(),
            comp: on.comp.size.map(f64::from),
        })
    }

    /// Once for each frame of the window.
    pub(crate) fn look_after_surveys(&mut self) {
        let Some(link) = self.surveys.link.clone() else { return };
        // While he drags the project is not what it will be.
        if self.store.is_dragging() {
            return;
        }
        let gone: Vec<_> = self.surveys.busy.keys().filter(|id| self.store.project().layer(**id).is_none()).collect();
        gone.into_iter().copied().collect::<Vec<_>>().into_iter().for_each(|id| self.surveys.stop(id));
        for News { job, survey, what } in link.take_news() {
            let Some(busy) = self.surveys.busy.get_mut(&survey).filter(|b| b.job == job) else { continue };
            match what {
                What::Part(part) => busy.part = part,
                What::Done(answer) => {
                    if let Some(busy) = self.surveys.busy.remove(&survey) {
                        self.take_survey(survey, &busy, &answer);
                    }
                }
                What::Fault(why) => {
                    self.surveys.busy.remove(&survey);
                    self.notices.push(Notice::new(words_of(&why), ""));
                }
            }
        }
    }

    fn take_survey(&mut self, survey: LayerId, busy: &Busy, answer: &Arc<Survey>) {
        let Some([film, comp]) = self.filmed(survey).map(|on| on.sizes()) else { return };
        let layer = self.store.project().layer(survey);
        let shown = layer.and_then(|l| Some(l.room_lay()?.scale / l.survey()?.lay?.scale));
        let is_wanted = self.store.fill_in(busy.step, &surveyed(survey), |value| {
            if let Value::Survey(now) = value {
                let mut new = joined(now, &busy.asked, answer, film, comp);
                kept_size(&mut new, shown.unwrap_or(1.0));
                *now = new.into();
            }
        });
        if !is_wanted {
            return;
        }
        self.lens_goes_along(survey, busy.step, &busy.asked);
        // He is to know at once what can not be trusted.
        match Doubt::of(answer) {
            Some(Doubt::OnlyTurns) => self.notices.push(Notice::new("message.survey_only_turns", "")),
            Some(Doubt::Narrow) => self.notices.push(Notice::new("message.survey_narrow", "")),
            None => {}
        }
    }
}

fn words_of(why: &SurveyFault) -> &'static str {
    match why {
        SurveyFault::Media(why) => why.code(),
        SurveyFault::Solve(SolveFault::TooShort) => "error.survey.too_short",
        SurveyFault::Solve(SolveFault::Picture) => "error.survey.picture",
        SurveyFault::Solve(SolveFault::TooFewPoints) => "error.survey.too_few_points",
        SurveyFault::Solve(_) => "error.survey.no_agreement",
    }
}
