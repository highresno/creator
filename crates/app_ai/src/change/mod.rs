//! Many changes at once: all of them, or none. Each says what to do in plain JSON, checked against the same descriptions
//! the panels use.

mod nodes;
mod overlaps;
mod parts;
mod things;
mod values;

use crate::Refusal;
use crate::refs::{Names, written};
use crate::values::Reader;
use app_commands::App;
use app_project::{CompId, Edit, EditError, Expressions, LayerId, Thing};
use app_text::Fonts;
use app_time::Frame;
use serde::Deserialize;
use serde_json::{Map, Value as Json, json};
use std::sync::Arc;

pub type Given = Map<String, Json>;

/// A moment as it can be written: a frame of the comp, or seconds as `"1.5s"`.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum When {
    Frame(i64),
    Words(String),
}

/// One change. Its name is in `do`.
#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum Op {
    AddComp(things::AddComp),
    SetComp(things::SetComp),
    AddTrack(things::AddTrack),
    SetTrack(things::SetTrack),
    AddLayer(things::AddLayer),
    SetLayer(things::SetLayer),
    Move(things::Move),
    Trim(things::Trim),
    Split(things::Split),
    Slip(things::Slip),
    Parent(things::Parent),
    Copy(things::Copy),
    Nest(things::Nest),
    Source(things::Source),
    Remove(things::Remove),
    Rename(things::Rename),
    Marker(things::AddMarker),
    Group(things::AddGroup),
    AddBin(things::AddBin),
    File(things::File),
    Set(values::Set),
    Key(values::Keys),
    MoveKeys(values::MoveKeys),
    RemoveKeys(values::RemoveKeys),
    ClearKeys(values::ClearKeys),
    Reset(values::Reset),
    Expression(values::Code),
    Follow(values::Follow),
    AddPart(parts::AddPart),
    AnimateText(parts::AnimateText),
    AddMask(parts::AddMask),
    SetPart(parts::SetPart),
    CopyPart(parts::CopyPart),
    Order(parts::Order),
    AddGraph(nodes::AddGraph),
    AddNode(nodes::AddNode),
    AddLine(nodes::AddLine),
    Connect(nodes::Connect),
    Disconnect(nodes::Disconnect),
    Expose(nodes::Expose),
}

/// What every change is done with.
struct Work<'a, 'e> {
    edit: &'a mut Edit<'e>,
    names: Names,
    comp: Option<CompId>,
    frame: Frame,
    fonts: Arc<Fonts>,
    expressions: Option<Arc<dyn Expressions + Send + Sync>>,
    how: app_commands::Change,
    /// What the AI must know about what was done.
    notes: Vec<String>,
}

type Done = Result<(), Refusal>;

/// What the project says when it refuses, in the same words as the rest.
fn said(why: EditError) -> Refusal {
    match why {
        EditError::BadValue(why) | EditError::Broken(why) => why,
        EditError::Locked => "it is on a locked track, and he has locked that himself".to_owned(),
        other => other.to_string(),
    }
}

impl Work<'_, '_> {
    fn thing(&self, typed: &str) -> Result<Thing, Refusal> {
        self.names.thing(self.edit.project(), typed)
    }

    fn layer(&self, typed: &str) -> Result<LayerId, Refusal> {
        self.names.layer(self.edit.project(), typed)
    }

    fn layers(&self, typed: &[String]) -> Result<Vec<LayerId>, Refusal> {
        typed.iter().map(|l| self.layer(l)).collect()
    }

    /// The comp that is named, else the one the AI is in.
    fn comp(&self, typed: Option<&String>) -> Result<CompId, Refusal> {
        match typed.map(|t| self.thing(t)).transpose()? {
            Some(Thing::Comp(id)) => Ok(id),
            Some(other) => Err(format!("{} is not a comp", written(other))),
            None => {
                self.comp.ok_or_else(|| "there is no comp open. Say which one, or add one with add_comp".to_owned())
            }
        }
    }

    fn read(&self) -> Reader<'_> {
        Reader { project: self.edit.project(), names: &self.names, fonts: &self.fonts }
    }

    /// The frame, counted in the rate of what this is about.
    fn at(&self, when: &When, about: Thing) -> Result<Frame, Refusal> {
        let fps = self.edit.project().fps_of(about);
        when.frame(fps)
    }

    fn at_or_now(&self, when: Option<&When>, about: Thing) -> Result<Frame, Refusal> {
        when.map_or(Ok(self.frame), |when| self.at(when, about))
    }

    fn made(&mut self, name: Option<&String>, thing: Thing) -> Done {
        self.notes.push(format!("made {}{}", written(thing), name.map(|n| format!(" as ${n}")).unwrap_or_default()));
        self.names.give(name.map(String::as_str), thing)
    }

    fn one(&mut self, op: Op) -> Done {
        match op {
            Op::AddComp(op) => op.run(self),
            Op::SetComp(op) => op.run(self),
            Op::AddTrack(op) => op.run(self),
            Op::SetTrack(op) => op.run(self),
            Op::AddLayer(op) => op.run(self),
            Op::SetLayer(op) => op.run(self),
            Op::Move(op) => op.run(self),
            Op::Trim(op) => op.run(self),
            Op::Split(op) => op.run(self),
            Op::Slip(op) => op.run(self),
            Op::Parent(op) => op.run(self),
            Op::Copy(op) => op.run(self),
            Op::Nest(op) => op.run(self),
            Op::Source(op) => op.run(self),
            Op::Remove(op) => op.run(self),
            Op::Rename(op) => op.run(self),
            Op::Marker(op) => op.run(self),
            Op::Group(op) => op.run(self),
            Op::AddBin(op) => op.run(self),
            Op::File(op) => op.run(self),
            Op::Set(op) => op.run(self),
            Op::Key(op) => op.run(self),
            Op::MoveKeys(op) => op.run(self),
            Op::RemoveKeys(op) => op.run(self),
            Op::ClearKeys(op) => op.run(self),
            Op::Reset(op) => op.run(self),
            Op::Expression(op) => op.run(self),
            Op::Follow(op) => op.run(self),
            Op::AddPart(op) => op.run(self),
            Op::AnimateText(op) => op.run(self),
            Op::AddMask(op) => op.run(self),
            Op::SetPart(op) => op.run(self),
            Op::CopyPart(op) => op.run(self),
            Op::Order(op) => op.run(self),
            Op::AddGraph(op) => op.run(self),
            Op::AddNode(op) => op.run(self),
            Op::AddLine(op) => op.run(self),
            Op::Connect(op) => op.run(self),
            Op::Disconnect(op) => op.run(self),
            Op::Expose(op) => op.run(self),
        }
    }
}

impl When {
    pub fn frame(&self, fps: Option<app_time::Fps>) -> Result<Frame, Refusal> {
        match self {
            Self::Frame(frame) => Ok(Frame(*frame)),
            Self::Words(words) => {
                let seconds = words.trim().strip_suffix('s').and_then(|n| n.trim().parse::<f64>().ok());
                let found = seconds.filter(|s| s.is_finite()).zip(fps);
                let found = found.map(|(s, fps)| Frame((s * fps.per_second()).round() as i64));
                found.ok_or_else(|| format!("\"{words}\" is not a time. Write a frame such as 24, or \"1.5s\""))
            }
        }
    }
}

/// Does all of them as one step. `check` = say what would happen, and change nothing.
pub fn change(app: &mut App, args: &Json) -> Result<Json, Refusal> {
    let all = args.get("changes").and_then(Json::as_array).ok_or("changes must be a list")?;
    if all.is_empty() {
        return Err("there is nothing in changes".to_owned());
    }
    let ops: Vec<Op> = all.iter().enumerate().map(|(i, op)| read_op(i, op)).collect::<Result<_, _>>()?;
    let only_check = args.get("check").and_then(Json::as_bool).unwrap_or_default();
    let (mut why, place) = (None, app.place());
    let (comp, frame, fonts, expressions) =
        (app.comp().map(|c| c.id), app.session.frame, Arc::clone(&app.fonts), app.expressions.clone());
    let (how, revision) = (app.change(), app.store.revision());
    let work = |edit: &mut Edit<'_>| {
        let was = edit.project().clone();
        let (names, notes) = Default::default();
        let mut work = Work { edit, names, comp, frame, fonts, expressions, how, notes };
        let done = ops.into_iter().enumerate().try_for_each(|(i, op)| {
            work.one(op).map_err(|why| format!("change {} ({}): {why}", i + 1, name_of(all.get(i))))
        });
        let done = done.and_then(|()| {
            for comp in was.comps() {
                if work.edit.project().comp(comp.id).is_some() {
                    work.edit.put_back_places(comp, &|_| false).map_err(said)?;
                }
            }
            overlaps::none_new(work.edit.project(), &was)
        });
        done.map_err(|refusal| {
            why = Some(refusal);
            // Never shown: `why` is.
            EditError::Missing("something")
        })?;
        let names: Given = work.names.all().map(|(name, thing)| (name.to_owned(), json!(written(thing)))).collect();
        Ok((names, work.notes, work.comp))
    };
    let done = if only_check { app.store.would(work) } else { app.store.edit("step.ai", place, work) };
    let (names, notes, comp) = done.map_err(|error| {
        let why = why.unwrap_or_else(|| said(error));
        format!("{why}. Nothing was changed.")
    })?;
    if only_check {
        return Ok(json!({ "would_work": true, "notes": notes }));
    }
    // A comp that was made is the one it goes on in.
    if let Some(comp) = comp {
        app.open_comp(comp);
        if app.store.revision() != revision {
            app.store.moved_to(app.place());
        }
    }
    Ok(json!({ "done": all.len(), "names": names, "notes": notes }))
}

fn name_of(op: Option<&Json>) -> &str {
    op.and_then(|o| o.get("do")).and_then(Json::as_str).unwrap_or("?")
}

fn read_op(place: usize, op: &Json) -> Result<Op, Refusal> {
    Op::deserialize(op)
        .map_err(|why| format!("change {} ({}): {why}. Nothing was changed.", place + 1, name_of(Some(op))))
}
