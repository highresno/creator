//! Files and comps as layers. The ONE way they get there: dropped in the timeline, in the viewer or as a new comp.

use crate::App;
use app_project::{CompId, Edit, EditError, LayerId, LayerKind, Name, Project, Span, Thing, TrackId, Value};
use app_time::{Fps, Frame};

/// So long a still picture lasts, in seconds.
const STILL: f64 = 5.0;

/// How many frames of a comp with this rate it fills.
pub fn media_length(project: &Project, thing: Thing, fps: Fps) -> Frame {
    let seconds = match thing {
        Thing::Media(id) => project.media_item(id).map(|m| m.facts.seconds),
        Thing::Comp(id) => project.comp(id).map(|c| c.fps.seconds(c.range.end - c.range.start)),
        _ => None,
    };
    let seconds = seconds.filter(|s| *s > 0.0).unwrap_or(STILL);
    Frame(((seconds * fps.per_second()).round() as i64).max(1))
}

/// The scale in percent that makes a picture fill the comp, with nothing empty at the edges.
pub fn covering(picture: [u32; 2], comp: [u32; 2]) -> f64 {
    let [width, height] = [0, 1].map(|i| {
        let (own, room) = (picture.get(i).copied().unwrap_or(0), comp.get(i).copied().unwrap_or(0));
        if own == 0 { 1.0 } else { f64::from(room) / f64::from(own) }
    });
    width.max(height) * 100.0
}

/// A new layer that shows a file or a comp, for as long as that lasts. A file fills the picture; a comp keeps its size.
pub fn add_media_layer(
    e: &mut Edit<'_>,
    comp: CompId,
    track: TrackId,
    start: Frame,
    thing: Thing,
) -> Result<LayerId, EditError> {
    let missing = EditError::Missing("the file or comp");
    let home = e.project().comp(comp).ok_or(EditError::Missing("the comp"))?;
    let (fps, room) = (home.fps, home.size);
    let end = start + media_length(e.project(), thing, fps);
    let (kind, scale) = match thing {
        Thing::Media(id) => {
            let facts = &e.project().media_item(id).ok_or(missing)?.facts;
            (LayerKind::of_media(facts.kind, id), covering(facts.size, room))
        }
        Thing::Comp(id) => (LayerKind::Comp { comp: id }, 100.0),
        _ => return Err(missing),
    };
    let layer = e.add_layer(comp, track, Span { start, end }, kind, Name::Source)?;
    if let Some(prop) = e.layer(layer)?.params.get_mut("scale") {
        prop.base = Value::Pair([scale; 2]);
    }
    Ok(layer)
}

impl App {
    /// Those of these that can be a layer in the open comp. A comp never goes into itself.
    pub fn for_this_comp(&self, things: &[Thing]) -> Vec<Thing> {
        let (project, open) = (self.store.project(), self.session.comp);
        let fits = |t: &Thing| match (t, open) {
            (Thing::Comp(comp), Some(open)) => !project.holds_comp(*comp, open),
            _ => true,
        };
        self.for_new_comp(things).into_iter().filter(fits).collect()
    }

    /// One after another from the playhead, on the first empty track above everything. No comp open: a new one shows
    /// them.
    pub fn add_media_on_top(&mut self, things: &[Thing]) -> Result<(), EditError> {
        let Some(comp) = self.session.comp else { return self.new_comp_of(things) };
        let mut start = self.session.frame;
        let made = self.store.edit("step.add_media", self.place(), |e| {
            let home = e.project().comp(comp).ok_or(EditError::Missing("the comp"))?;
            let used = home.tracks.iter().rposition(|t| home.layers().any(|l| l.track == t.id));
            let next = home.tracks.get(used.map_or(0, |i| i + 1)).filter(|t| !t.locked).map(|t| t.id);
            let track = next.map_or_else(|| e.add_track(comp, None), Ok)?;
            let place = |thing: &Thing| {
                let layer = add_media_layer(e, comp, track, start, *thing)?;
                start = e.project().layer(layer).map_or(start, |l| l.span.end);
                Ok(layer)
            };
            things.iter().map(place).collect::<Result<Vec<_>, EditError>>()
        })?;
        self.pick(made);
        Ok(())
    }
}
