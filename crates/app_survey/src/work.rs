use crate::film::{Film, follow};
use crate::kept::Followed;
use crate::link::{Job, SurveyFault};
use crate::reel::Reel;
use crate::{again, follow_own, solve};
use app_frames::{FileMark, FrameStore, KeyMaker};
use app_project::content::Survey;
use std::collections::HashSet;

/// Another number when the points are followed in another way.
const VERSION: u32 = 1;
const KIND: &str = "points";
/// How much of the time the film takes, and his own points after that. The rest is working it out.
const FILM: f64 = 0.7;
const OWN: f64 = 0.1;
/// In so many frames it is looked at what is left out, to see if it is the same as the last time.
const LOOKS: i64 = 24;
const ACROSS: u32 = 48;

/// All of it for one film. What was followed is on the disk after this, so the next time only what is new takes time.
pub(crate) fn work(job: &Job, store: &FrameStore, tell: &(dyn Fn(f64) -> bool + Sync)) -> Result<Survey, SurveyFault> {
    let reel = Reel::open(&job.film, job.fps, job.size, job.left_out.as_ref())?;
    let film_said = |why| reel.fault().map_or(SurveyFault::Solve(why), SurveyFault::Media);
    let key = key(job, &reel)?;
    let mut followed = match read(store, &key) {
        Some(followed) => followed,
        None => {
            let new = follow(&reel, job.frames, &|part| tell(part * FILM)).map_err(film_said)?;
            keep(store, &key, &new);
            new
        }
    };
    let survey = said_before(&job.known, &key, store, &followed);
    follow_own(&reel, &survey, &mut followed, &|part| tell(FILM + part * OWN)).map_err(film_said)?;
    let is_stopped = || !tell(FILM + OWN);
    let solved = solve(&followed, &survey, job.comp, &is_stopped).map_err(SurveyFault::Solve)?;
    Ok(Survey { followed: Some(key.into()), ..solved })
}

/// What he said about points that had other numbers.
fn said_before(survey: &Survey, key: &str, store: &FrameStore, now: &Followed) -> Survey {
    match survey.followed.as_deref() {
        Some(old) if old != key => again::carried(&read(store, old).unwrap_or_default(), now, survey),
        _ => survey.clone(),
    }
}

fn read(store: &FrameStore, key: &str) -> Option<Followed> {
    let shelf = store.shelf(key);
    let bytes = shelf.read(0, KIND).inspect_err(|why| log::warn!("points can not be read: {why}")).ok()??;
    shelf.used();
    Followed::from_bytes(&bytes)
}

/// Without room on the disk it is followed again the next time.
fn keep(store: &FrameStore, key: &str, followed: &Followed) {
    let kept = HashSet::from([key.to_owned()]);
    let done = store.shelf(key).write(0, KIND, &followed.to_bytes()).and_then(|()| store.tidy(&kept));
    if let Err(why) = done {
        log::warn!("points are not kept: {why}");
    }
}

/// The film, which part of it, and what is left out.
fn key(job: &Job, film: &dyn Film) -> Result<String, SurveyFault> {
    let mark =
        FileMark::of(&job.film).map_err(|why| SurveyFault::Media(app_media::MediaError::Disk(why.to_string())))?;
    let [first, last] = job.frames;
    let mut maker = KeyMaker::new("survey", VERSION).file(&mark).whole(first).whole(last);
    if job.left_out.is_some() {
        let step = ((last - first) / LOOKS).max(1);
        let wide = f64::from(job.size[0]) / f64::from(ACROSS);
        let down = (f64::from(job.size[1]) / wide).ceil() as u32;
        for frame in (first..=last).step_by(step as usize) {
            let out = film.left_out(frame);
            let is_out =
                |x: u32, y: u32| out.as_ref().is_some_and(|o| o.is_out([x, y].map(|n| (f64::from(n) + 0.5) * wide)));
            let look: String = (0..down)
                .flat_map(|y| (0..ACROSS).map(move |x| (x, y)))
                .map(|(x, y)| if is_out(x, y) { '1' } else { '0' })
                .collect();
            maker = maker.text(&look);
        }
    }
    Ok(maker.done())
}
