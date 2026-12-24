//! What he has asked for: one request, one step to take back, and hands of its own for as long as it goes on.

use crate::refs::written;
use crate::values::rounded;
use crate::{Refusal, change, export, find, look, read, run};
use app_commands::{App, Hands, Notice, Registry};
use app_line::for_ai::Answer;
use app_project::{Request, StoreId, Thing};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// After this long with nothing from the AI, a request is over.
const QUIET: Duration = Duration::from_secs(60);
/// So many requests are kept, for an AI that comes back to one.
const KEPT: usize = 20;
/// His own words, short enough for one line on his screen.
const LONGEST_NAME: usize = 80;

struct Job {
    asked: Request,
    hands: Hands,
    store: StoreId,
    /// It has changed something at least once.
    changed: bool,
    used: Instant,
    /// He has been told that it is over.
    over: bool,
}

/// Everyone who works in the app for him.
#[derive(Default)]
pub struct Helper {
    jobs: BTreeMap<u64, Job>,
    last: u64,
    commands: Registry,
}

/// What came of a call.
pub enum Reply {
    Done(Answer),
    /// Somebody with a graphics card must make these.
    Pictures(look::Pictures),
    /// He has something in his hand now. Ask again in a moment.
    Busy,
}

/// Why it did not go.
enum Stop {
    Busy,
    Refused(Refusal),
}

impl From<Refusal> for Stop {
    fn from(why: Refusal) -> Self {
        Self::Refused(why)
    }
}

impl From<&str> for Stop {
    fn from(why: &str) -> Self {
        Self::Refused(why.to_owned())
    }
}

impl Helper {
    /// One use of a tool. Never waits.
    pub fn call(&mut self, app: &mut App, tool: &str, args: &Json) -> Reply {
        let done = match tool {
            "status" => Ok(self.status(app)),
            "read" => self.as_seen(app, args, |app| read::read(app, args)).map_err(Stop::Refused),
            "find" => self.with_commands(app, args, |app, commands| find::find(app, commands, args)),
            "begin" => self.begin(app, args).map_err(Stop::Refused),
            "change" => self.work(app, args, |app, _| change::change(app, args)),
            "run" => self.work(app, args, |app, commands| run::run(app, commands, args)),
            "undo" => self.undo(app, args),
            "finish" => self.finish(app, args).map_err(Stop::Refused),
            "export" => self.export(app, args),
            "look" => match self.as_seen(app, args, |app| look::look(app, args)) {
                Ok(pictures) => return Reply::Pictures(pictures),
                Err(why) => Err(Stop::Refused(why)),
            },
            other => Err(Stop::Refused(format!("there is no tool called {other}"))),
        };
        self.show_him_the_first_comp(app, args);
        match done {
            Ok(answer) => Reply::Done(Answer::text(answer.to_string())),
            Err(Stop::Busy) => Reply::Busy,
            Err(Stop::Refused(why)) => Reply::Done(Answer::error(why)),
        }
    }

    /// Once for each frame: a request nobody works on any more is over.
    pub fn look_after(&mut self, app: &mut App) {
        let quiet = self.jobs.values().filter(|j| !j.over && j.used.elapsed() > QUIET);
        let quiet: Vec<u64> = quiet.map(|j| j.asked.number).collect();
        quiet.into_iter().for_each(|number| self.end(app, number));
    }

    /// The request that goes on, for the line he sees while it does.
    pub fn working_on(&self) -> Option<&str> {
        self.jobs.values().filter(|j| !j.over).max_by_key(|j| j.used).map(|j| &*j.asked.name)
    }

    /// When [`Helper::look_after`] has something to do next.
    pub fn next_look(&self) -> Option<Duration> {
        self.jobs.values().filter(|j| !j.over).map(|j| QUIET.saturating_sub(j.used.elapsed())).min()
    }

    fn job(&mut self, app: &App, args: &Json) -> Result<&mut Job, Refusal> {
        let number = args.get("request").and_then(Json::as_u64);
        let number = number.ok_or("say which request, with the number begin gave")?;
        let missing = || format!("there is no request {number}. Use begin to start one");
        let job = self.jobs.get_mut(&number).ok_or_else(missing)?;
        if job.store != app.store.id() {
            return Err("he has opened another project since. Use status, and begin a new request".to_owned());
        }
        if job.changed && !app.store.has_done(number) {
            return Err(
                "he has taken this request back with undo. Ask him before you do it again, in a new request".to_owned()
            );
        }
        job.used = Instant::now();
        Ok(job)
    }

    /// Work that changes something: with the hands of the request, as a part of its one step.
    fn work(
        &mut self,
        app: &mut App,
        args: &Json,
        work: impl FnOnce(&mut App, &Registry) -> Result<Json, Refusal>,
    ) -> Result<Json, Stop> {
        let commands = std::mem::take(&mut self.commands);
        let done = self.work_with(app, args, |app| work(app, &commands));
        self.commands = commands;
        done
    }

    fn work_with(
        &mut self,
        app: &mut App,
        args: &Json,
        work: impl FnOnce(&mut App) -> Result<Json, Refusal>,
    ) -> Result<Json, Stop> {
        let job = self.job(app, args)?;
        if app.store.is_dragging() || app.session.hangs {
            return Err(Stop::Busy);
        }
        app.store.work_for(Some(job.asked.clone()));
        let done = app.with_hands(&mut job.hands, |app| in_comp(app, args).and_then(|()| work(app)));
        app.store.work_for(None);
        job.changed |= app.store.has_done(job.asked.number);
        job.over = false;
        let said: Vec<String> = job.hands.notices.drain(..).map(|n| n.text()).collect();
        let mut answer = done?;
        if let Some(fields) = answer.as_object_mut().filter(|_| !said.is_empty()) {
            fields.insert("app_says".to_owned(), json!(said));
        }
        Ok(answer)
    }

    /// Only looking. With the hands of a request when there is one, else from where he is himself.
    fn as_seen<T>(
        &mut self,
        app: &mut App,
        args: &Json,
        work: impl FnOnce(&mut App) -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        let mut own = app.new_hands();
        let hands = match args.get("request") {
            Some(_) => &mut self.job(app, args)?.hands,
            None => &mut own,
        };
        // The playhead that moves here is not his.
        app.store.work_for(Some(Request { number: 0, name: "".into() }));
        let done = app.with_hands(hands, |app| in_comp(app, args).and_then(|()| work(app)));
        app.store.work_for(None);
        done
    }

    fn with_commands(
        &mut self,
        app: &mut App,
        args: &Json,
        work: impl FnOnce(&mut App, &Registry) -> Result<Json, Refusal>,
    ) -> Result<Json, Stop> {
        let commands = std::mem::take(&mut self.commands);
        let done = self.as_seen(app, args, |app| work(app, &commands));
        self.commands = commands;
        Ok(done?)
    }

    fn begin(&mut self, app: &App, args: &Json) -> Result<Json, Refusal> {
        let name = args.get("name").and_then(Json::as_str).unwrap_or_default();
        let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONGEST_NAME).collect();
        if name.is_empty() {
            return Err(
                "give the request a short name, in his words: he sees it, and it is what he takes back".to_owned()
            );
        }
        self.last += 1;
        let asked = Request { number: self.last, name: name.into() };
        let job = Job {
            asked,
            hands: app.new_hands(),
            store: app.store.id(),
            changed: false,
            used: Instant::now(),
            over: false,
        };
        self.jobs.insert(self.last, job);
        while self.jobs.len() > KEPT {
            self.jobs.pop_first();
        }
        Ok(json!({ "request": self.last, "he_is_in": place_of(app) }))
    }

    fn undo(&mut self, app: &mut App, args: &Json) -> Result<Json, Stop> {
        let job = self.job(app, args)?;
        if app.store.is_dragging() || app.session.hangs {
            return Err(Stop::Busy);
        }
        let number = job.asked.number;
        if !app.store.has_done(number) {
            return Err("this request has changed nothing yet".into());
        }
        if app.store.last_request().is_none_or(|r| r.number != number) {
            return Err(
                "he has done something himself after it, and that is his. Change back with change instead".into()
            );
        }
        app.store.undo();
        job.changed = app.store.has_done(number);
        Ok(json!({ "undone": true }))
    }

    fn finish(&mut self, app: &mut App, args: &Json) -> Result<Json, Refusal> {
        let number = self.job(app, args)?.asked.number;
        self.end(app, number);
        Ok(json!({ "finished": true }))
    }

    /// He is told what was done, with a button that takes it back while nothing has been done after it.
    fn end(&mut self, app: &mut App, number: u64) {
        let Some(job) = self.jobs.get_mut(&number).filter(|j| !j.over) else { return };
        job.over = true;
        if job.store != app.store.id() || !app.store.has_done(number) {
            return;
        }
        let notice = Notice::done("message.request_done", &*job.asked.name);
        let is_last = app.store.last_request().is_some_and(|r| r.number == number);
        app.notices.push(if is_last { notice.with_undo("edit.undo") } else { notice });
    }

    fn export(&mut self, app: &mut App, args: &Json) -> Result<Json, Stop> {
        let comp = match args.get("do").and_then(Json::as_str) {
            Some("start") => {
                let job = self.job(app, args)?;
                job.over = false;
                job.hands.session.comp
            }
            _ => None,
        };
        Ok(export::export(app, args, comp)?)
    }

    /// He has an empty window, and the AI has made his first comp: he sees it.
    fn show_him_the_first_comp(&self, app: &mut App, args: &Json) {
        let number = args.get("request").and_then(Json::as_u64);
        let theirs = number.and_then(|n| self.jobs.get(&n)).and_then(|j| j.hands.session.comp);
        if let Some(comp) = theirs.filter(|c| app.comp().is_none() && app.store.project().comp(*c).is_some()) {
            app.open_comp(comp);
        }
    }

    fn status(&self, app: &App) -> Json {
        let project = app.store.project();
        let going: Vec<Json> = self
            .jobs
            .values()
            .filter(|j| !j.over)
            .map(|j| json!({ "request": j.asked.number, "name": &*j.asked.name }))
            .collect();
        let last = app.store.next_undo().map(|step| match &step.request {
            Some(request) => json!({ "request": request.number, "name": &*request.name }),
            None => json!({ "by_him": app_labels::text(step.name) }),
        });
        json!({
            "comps": project.comps().count(),
            "files": project.media().count(),
            "he_is_in": place_of(app),
            "last_step": last,
            "requests_going_on": going,
            "he_holds_something": app.store.is_dragging() || app.session.hangs,
            "films_being_made": app.is_making_films(),
        })
    }
}

/// The comp that is named in the call is the one the AI is in from then on.
fn in_comp(app: &mut App, args: &Json) -> Result<(), Refusal> {
    let Some(typed) = args.get("comp").and_then(Json::as_str) else { return Ok(()) };
    match crate::refs::Names::default().thing(app.store.project(), typed)? {
        Thing::Comp(comp) => app.open_comp(comp),
        other => return Err(format!("{} is not a comp", written(other))),
    }
    Ok(())
}

/// Where these hands are, and what they have picked.
pub fn place_of(app: &App) -> Json {
    let Some(comp) = app.comp() else { return Json::Null };
    let layers: Vec<_> = app.selected().iter().map(|l| written(Thing::Layer(l.id))).collect();
    let parts = app.session.parts.iter().filter(|p| app.store.project().item(**p).is_some());
    let parts: Vec<_> = parts.map(|p| written(Thing::Item(*p))).collect();
    json!({
        "comp": written(Thing::Comp(comp.id)),
        "name": app_labels::thing(app.store.project(), Thing::Comp(comp.id)),
        "frame": app.session.frame.0,
        "fps": rounded(comp.fps.per_second()),
        "picked_layers": layers,
        "picked_parts": parts,
    })
}
