//! Comps, tracks, layers, and what stands beside them.

use super::{Done, Given, When, Work, said};
use crate::refs::written;
use app_commands::{NewLayer, NewText, add_media_layer, add_new_layer, place_text};
use app_project::{
    AnyId, ClipTime, ColorView, CompId, CopyTo, End, LABEL_COLORS, LayerId, LayerKind, Name, Span, Thing, TrackId,
};
use app_time::{Fps, Frame};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddComp {
    name: Option<String>,
    size: Option<[u32; 2]>,
    fps: Option<f64>,
    length: Option<When>,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetComp {
    comp: Option<String>,
    size: Option<[u32; 2]>,
    fps: Option<f64>,
    start: Option<When>,
    end: Option<When>,
    color_view: Option<ColorView>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddTrack {
    comp: Option<String>,
    above: Option<String>,
    name: Option<String>,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetTrack {
    track: String,
    muted: Option<bool>,
    color: Option<String>,
    /// Counted from the bottom, 0 = the lowest.
    place: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddLayer {
    kind: Option<String>,
    from: Option<String>,
    comp: Option<String>,
    track: Option<String>,
    above: Option<String>,
    start: Option<When>,
    end: Option<When>,
    name: Option<String>,
    #[serde(default)]
    values: Given,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetLayer {
    layer: String,
    muted: Option<bool>,
    sound_off: Option<bool>,
    /// In seconds.
    fade_in: Option<f64>,
    fade_out: Option<f64>,
    color: Option<String>,
    /// The seconds from the start of the clip, the second of its film that is seen then, and for how many seconds the
    /// speed goes over softly.
    time: Option<Vec<Vec<f64>>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Move {
    layers: Vec<String>,
    by: Option<When>,
    /// The first of them begins here.
    to: Option<When>,
    track: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trim {
    layer: String,
    start: Option<When>,
    end: Option<When>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Split {
    layer: String,
    at: When,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slip {
    layer: String,
    by: When,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parent {
    layers: Vec<String>,
    to: Option<String>,
    at: Option<When>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Copy {
    layer: String,
    by: Option<When>,
    track: Option<String>,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nest {
    layers: Vec<String>,
    name: Option<String>,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    layer: String,
    from: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remove {
    things: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rename {
    thing: String,
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddMarker {
    on: Option<String>,
    at: When,
    length: Option<When>,
    name: Option<String>,
    color: Option<String>,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddGroup {
    layers: Vec<String>,
    name: Option<String>,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddBin {
    name: Option<String>,
    inside: Option<String>,
    #[serde(rename = "as")]
    called: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    things: Vec<String>,
    bin: Option<String>,
}

fn rate(typed: f64) -> Result<Fps, String> {
    let all: Vec<Fps> = app_commands::frame_rates().collect();
    let found = all.iter().find(|f| (f.per_second() - typed).abs() < 0.005).copied();
    found.ok_or_else(|| {
        let known: Vec<_> = all.iter().map(|f| crate::values::rounded(f.per_second()).to_string()).collect();
        format!("a comp can not have {typed} frames a second. It can have {}", known.join(", "))
    })
}

fn size(typed: [u32; 2]) -> Result<[u32; 2], String> {
    let fits = typed.iter().all(|side| (16..=16384).contains(side));
    if fits { Ok(typed) } else { Err("each side of a comp must be from 16 to 16384 pixels".to_owned()) }
}

/// `"none"` = the usual colour.
fn label(typed: &str) -> Result<Option<Arc<str>>, String> {
    let is_own = typed.len() == 7 && typed.starts_with('#') && typed.bytes().skip(1).all(|b| b.is_ascii_hexdigit());
    match typed {
        "none" => Ok(None),
        _ if is_own || LABEL_COLORS.contains(&typed) => Ok(Some(typed.into())),
        _ => Err(format!("a label colour is none, {}, or #rrggbb", LABEL_COLORS.join(", "))),
    }
}

fn not_empty(span: Span) -> Result<Span, String> {
    if span.start < span.end { Ok(span) } else { Err("it must end after it begins".to_owned()) }
}

impl AddComp {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let like = work.comp.and_then(|c| work.edit.project().comp(c)).map(|c| (c.size, c.fps));
        let (usual_size, usual_rate) = like.unwrap_or(([1920, 1080], Fps::FPS_25));
        let fps = self.fps.map_or(Ok(usual_rate), rate)?;
        let length = self.length.map_or(Ok(fps.frame_at(10.0)), |w| w.frame(Some(fps)))?;
        not_empty(Span { start: Frame(0), end: length })?;
        let name = Name::next("comp", work.edit.project().comps().map(|c| &c.name));
        let comp = work.edit.add_comp(name, size(self.size.unwrap_or(usual_size))?, fps, length);
        if let Some(name) = &self.name {
            work.edit.rename(Thing::Comp(comp), name).map_err(said)?;
        }
        work.comp = Some(comp);
        work.frame = Frame(0);
        work.made(self.called.as_ref(), Thing::Comp(comp))
    }
}

impl SetComp {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let comp = work.comp(self.comp.as_ref())?;
        if let Some(fps) = self.fps {
            work.edit.retime_comp(comp, rate(fps)?).map_err(said)?;
        }
        if let Some(new) = self.size {
            work.edit.resize_comp(comp, size(new)?).map_err(said)?;
        }
        let home = work.edit.comp(comp).map_err(said)?;
        if let Some(view) = self.color_view {
            home.color_view = view;
        }
        let (fps, mut range) = (Some(home.fps), home.range);
        if let Some(start) = self.start {
            range.start = start.frame(fps)?.max(Frame(0));
        }
        if let Some(end) = self.end {
            range.end = end.frame(fps)?;
        }
        home.range = not_empty(range)?;
        Ok(())
    }
}

impl AddTrack {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let comp = work.comp(self.comp.as_ref())?;
        let below = self.above.map(|t| work.track_of(comp, &t)).transpose()?;
        let track = work.edit.add_track(comp, below).map_err(said)?;
        if let Some(name) = self.name {
            work.edit.rename(Thing::Track(track), &name).map_err(said)?;
        }
        work.made(self.called.as_ref(), Thing::Track(track))
    }
}

impl SetTrack {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let Thing::Track(id) = work.thing(&self.track)? else { return Err(format!("{} is not a track", self.track)) };
        let track = work.edit.track(id).map_err(said)?;
        if let Some(muted) = self.muted {
            track.muted = muted;
        }
        if let Some(color) = &self.color {
            track.color = label(color)?;
        }
        if let Some(place) = self.place {
            if track.locked {
                return Err("a locked track does not move".to_owned());
            }
            let comp = work.edit.project().comp_of(Thing::Track(id)).map(|c| c.id).ok_or("the comp is gone")?;
            let all = &mut work.edit.comp(comp).map_err(said)?.tracks;
            if let Some(from) = all.iter().position(|t| t.id == id) {
                let track = all.remove(from);
                all.insert(place.min(all.len()), track);
            }
        }
        Ok(())
    }
}

impl Work<'_, '_> {
    /// A track that is named, or the one a named layer is on.
    fn track_of(&self, comp: CompId, typed: &str) -> Result<TrackId, String> {
        let project = self.edit.project();
        let track = match self.thing(typed)? {
            Thing::Track(id) => id,
            Thing::Layer(id) => project.layer(id).map(|l| l.track).ok_or("the layer is gone")?,
            other => return Err(format!("{} is not a track", written(other))),
        };
        let home = project.comp_of(Thing::Track(track)).ok_or("the track is gone")?;
        if home.id != comp {
            return Err(format!("{typed} is in another comp"));
        }
        let is_locked = home.track(track).is_some_and(|t| t.locked);
        if is_locked { Err(format!("the track of {typed} is locked, and he has locked it himself")) } else { Ok(track) }
    }

    fn clip(&self, layer: LayerId) -> Result<Span, String> {
        self.edit.project().layer(layer).map(|l| l.span).ok_or_else(|| "the layer is gone".to_owned())
    }

    /// A clip gets no longer than what it shows, and the AI is told when it wanted more.
    fn within_source(&mut self, layer: LayerId, wanted: Span) -> Result<Span, String> {
        let owner = Thing::Layer(layer);
        let project = self.edit.project();
        let found = project.layer(layer).zip(project.fps_of(owner)).and_then(|(l, fps)| project.longest(l, fps));
        let Some(longest) = found else { return Ok(wanted) };
        let span = Span { start: wanted.start.max(longest.start), end: wanted.end.min(longest.end) };
        if span.start >= span.end {
            return Err(format!("{} shows nothing there: what it shows is over", written(owner)));
        }
        if span != wanted {
            let words =
                format!("{} stops where what it shows begins or ends, so it is shorter than you said", written(owner));
            self.notes.push(words);
        }
        Ok(span)
    }

    fn comp_of(&self, layer: LayerId) -> Result<CompId, String> {
        self.edit.project().comp_of(Thing::Layer(layer)).map(|c| c.id).ok_or_else(|| "the layer is gone".to_owned())
    }
}

impl AddLayer {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let comp = work.comp(self.comp.as_ref())?;
        let wanted = self.track.as_ref().map(|t| work.track_of(comp, t)).transpose()?;
        let above = self.above.as_ref().map(|t| work.track_of(comp, t)).transpose()?;
        let layer = match (&self.from, self.kind.as_deref()) {
            (Some(from), _) => self.shows(work, comp, from, wanted, above)?,
            (None, Some(kind)) => {
                let kinds = LayerKind::plain();
                let found = kinds.iter().find(|k| k.code() == kind);
                let kind = found.ok_or_else(|| {
                    let known = kinds.iter().map(LayerKind::code).collect::<Vec<_>>().join(", ");
                    format!("kind must be one of {known}. For a file or a comp, give it in from")
                })?;
                add_plain(work, comp, kind, wanted, above)?
            }
            (None, None) => return Err("say the kind of layer, or in from the file or comp it shows".to_owned()),
        };
        let owner = Thing::Layer(layer);
        let span = work.clip(layer)?;
        let start = self.start.as_ref().map(|w| work.at(w, owner)).transpose()?;
        if let Some(start) = start.filter(|s| *s != span.start) {
            work.edit.move_layer(layer, start - span.start).map_err(said)?;
        }
        let end = self.end.as_ref().map(|w| work.at(w, owner)).transpose()?;
        // What lasts as long as the comp still ends with it when it begins later.
        let end = end.or_else(|| self.from.is_none().then_some(span.end));
        if let Some(end) = end {
            not_empty(Span { start: start.unwrap_or(span.start), end })?;
            let end = work.within_source(layer, Span { start: work.clip(layer)?.start, end })?.end;
            work.edit.trim_end(layer, end).map_err(said)?;
        }
        if let Some(name) = &self.name {
            work.edit.rename(owner, name).map_err(said)?;
        }
        work.set_all(owner, &self.values, None)?;
        work.made(self.called.as_ref(), owner)
    }

    fn shows(
        &self,
        work: &mut Work<'_, '_>,
        comp: CompId,
        from: &str,
        wanted: Option<TrackId>,
        above: Option<TrackId>,
    ) -> Result<LayerId, String> {
        let thing = work.thing(from)?;
        if let Thing::Comp(inner) = thing
            && work.edit.project().holds_comp(inner, comp)
        {
            return Err("a comp can not be inside itself".to_owned());
        }
        let track = match wanted {
            Some(track) => track,
            None => free_track(work, comp, above)?,
        };
        let start = self.start.as_ref().map_or(Ok(Frame(0)), |w| work.at(w, Thing::Comp(comp)))?;
        add_media_layer(work.edit, comp, track, start, thing).map_err(said)
    }
}

fn free_track(work: &mut Work<'_, '_>, comp: CompId, above: Option<TrackId>) -> Result<TrackId, String> {
    let home = work.edit.project().comp(comp).ok_or("the comp is gone")?;
    match home.tracks.first() {
        Some(first) if home.layers().next().is_none() && !first.locked => Ok(first.id),
        _ => work.edit.add_track(comp, above).map_err(said),
    }
}

fn add_plain(
    work: &mut Work<'_, '_>,
    comp: CompId,
    kind: &LayerKind,
    wanted: Option<TrackId>,
    above: Option<TrackId>,
) -> Result<LayerId, String> {
    let home = work.edit.project().comp(comp).ok_or("the comp is gone")?;
    let first = home.layers().next().is_none();
    let top = above.and_then(|t| home.layers().find(|l| l.track == t)).map(|l| l.id);
    let (_, layer) = add_new_layer(work.edit, NewLayer { comp: Some(comp), below: top, ..NewLayer::default() }, kind)
        .map_err(said)?;
    let made = work.edit.project().layer(layer).map(|l| l.track);
    if let Some((wanted, made)) = wanted.zip(made).filter(|(a, b)| a != b) {
        work.edit.to_track(layer, wanted).map_err(said)?;
        // The track that was made for it, not one that was there.
        if !first {
            work.edit.remove(&[Thing::Track(made)], Frame(0)).map_err(said)?;
        }
    }
    if *kind == LayerKind::Text {
        place_text(work.edit, layer, &work.fonts, (None, None), NewText::Middle).map_err(said)?;
    }
    Ok(layer)
}

impl SetLayer {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let id = work.layer(&self.layer)?;
        let color = self.color.as_deref().map(label).transpose()?;
        let layer = work.edit.layer(id).map_err(said)?;
        layer.muted = self.muted.unwrap_or(layer.muted);
        layer.sound_off = self.sound_off.unwrap_or(layer.sound_off);
        if let Some(color) = color {
            layer.color = color;
        }
        let fps = work.edit.project().fps_of(Thing::Layer(id)).ok_or("the layer is gone")?;
        for (end, seconds) in [(End::Start, self.fade_in), (End::Finish, self.fade_out)] {
            if let Some(seconds) = seconds {
                work.edit.set_fade(id, end, fps.frame_at(seconds.clamp(0.0, 1e6))).map_err(said)?;
            }
        }
        self.time.as_deref().map_or(Ok(()), |time| give_time(work, id, time))
    }
}

/// The clip gets longer or shorter with it, but never over the next one on its track.
fn give_time(work: &mut Work<'_, '_>, id: LayerId, time: &[Vec<f64>]) -> Done {
    let project = work.edit.project();
    let comp = project.comp_of(Thing::Layer(id)).ok_or("the layer is in no comp")?;
    let layer = comp.layer(id).filter(|l| l.kind.has_time()).ok_or("only a film, a sound or a comp has a time")?;
    let now = layer.time_now(comp.fps);
    let begins = now.ends()[0];
    let film = project.source_seconds(layer).unwrap_or(f64::INFINITY);
    let point = |p: &Vec<f64>| match p.as_slice() {
        [at, film] => Some([begins + at, *film, 0.0]),
        [at, film, soft] => Some([begins + at, *film, *soft]),
        _ => None,
    };
    let all: Vec<_> = time.iter().filter_map(point).collect();
    if let Some(p) = all.iter().find(|p| p[1] < 0.0 || p[1] > film + 1e-3) {
        return Err(format!("time: second {} is not in what it shows, which is {film:.2} seconds long", p[1]));
    }
    let is_whole = all.len() == time.len() && all.first().is_some_and(|p| p[0] == begins);
    let new = ClipTime::through(&all).filter(|_| is_whole);
    let new = new
        .ok_or("time must be two or more [second in the clip, second of its film], in order, the first at 0")?
        .unlike(&now);
    let others = comp.layers().filter(|l| l.track == layer.track && l.id != id);
    let next = others.map(|l| l.span.start).filter(|s| *s >= layer.span.end).min();
    work.edit.set_clip_time(id, &new, next).map_err(said)
}

impl Move {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let layers = work.layers(&self.layers)?;
        let spans = layers.iter().map(|l| work.clip(*l)).collect::<Result<Vec<_>, _>>()?;
        let first = spans.iter().map(|s| s.start).min().ok_or("say which layers")?;
        let about = layers.first().map(|l| Thing::Layer(*l)).ok_or("say which layers")?;
        let by = match (&self.by, &self.to) {
            (Some(by), None) => work.at(by, about)?,
            (None, Some(to)) => work.at(to, about)? - first,
            (None, None) if self.track.is_some() => Frame(0),
            _ => return Err("say either by, how many frames, or to, where the first of them begins".to_owned()),
        };
        for layer in layers {
            work.edit.move_layer(layer, by).map_err(said)?;
            if let Some(track) = &self.track {
                let track = work.track_of(work.comp_of(layer)?, track)?;
                work.edit.to_track(layer, track).map_err(said)?;
            }
        }
        Ok(())
    }
}

impl Trim {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let (layer, mut span) = (work.layer(&self.layer)?, work.clip(work.layer(&self.layer)?)?);
        let owner = Thing::Layer(layer);
        if let Some(start) = &self.start {
            span.start = work.at(start, owner)?;
        }
        if let Some(end) = &self.end {
            span.end = work.at(end, owner)?;
        }
        not_empty(span)?;
        let span = work.within_source(layer, span)?;
        if self.start.is_some() {
            work.edit.trim_start(layer, span.start).map_err(said)?;
        }
        work.edit.trim_end(layer, span.end).map_err(said)?;
        Ok(())
    }
}

impl Split {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let layer = work.layer(&self.layer)?;
        let at = work.at(&self.at, Thing::Layer(layer))?;
        if !work.clip(layer)?.has_inside(at) {
            return Err(format!("frame {} is not inside the clip", at.0));
        }
        let after = work.edit.split_layer(layer, at).map_err(said)?;
        work.made(self.called.as_ref(), Thing::Layer(after))
    }
}

impl Slip {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let layer = work.layer(&self.layer)?;
        let by = work.at(&self.by, Thing::Layer(layer))?;
        work.edit.slip(layer, by).map_err(said)
    }
}

impl Parent {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let to = self.to.as_ref().map(|t| work.layer(t)).transpose()?;
        for layer in work.layers(&self.layers)? {
            let at = work.at_or_now(self.at.as_ref(), Thing::Layer(layer))?;
            work.edit.set_parent(layer, to, at).map_err(said)?;
        }
        Ok(())
    }
}

impl Copy {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let layer = work.layer(&self.layer)?;
        let comp = work.comp_of(layer)?;
        let by = self.by.as_ref().map_or(Ok(Frame(0)), |by| work.at(by, Thing::Layer(layer)))?;
        let span = work.clip(layer)?.moved(by);
        let own = work.edit.project().layer(layer).map(|l| l.track).ok_or("the layer is gone")?;
        let is_free = |t| work.edit.project().comp(comp).is_some_and(|c| c.is_free(t, span, None));
        let track = match &self.track {
            Some(track) => work.track_of(comp, track)?,
            None if is_free(own) => own,
            None => work.edit.add_track(comp, Some(own)).map_err(said)?,
        };
        let made = work.edit.copy_layers(comp, &[CopyTo { layer, track, by }]).map_err(said)?;
        let made = made.first().copied().ok_or("nothing was copied")?;
        work.made(self.called.as_ref(), Thing::Layer(made))
    }
}

impl Nest {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let layers = work.layers(&self.layers)?;
        let name = Name::next("comp", work.edit.project().comps().map(|c| &c.name));
        let (comp, layer) = work.edit.nest_layers(&layers, name, work.frame).map_err(said)?;
        if let Some(name) = &self.name {
            work.edit.rename(Thing::Comp(comp), name).map_err(said)?;
        }
        work.made(None, Thing::Comp(comp))?;
        work.made(self.called.as_ref(), Thing::Layer(layer))
    }
}

impl Source {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let layer = work.layer(&self.layer)?;
        let home = work.comp_of(layer)?;
        let project = work.edit.project();
        let kind = match work.thing(&self.from)? {
            Thing::Media(id) => {
                let item = project.media_item(id).ok_or("the file is gone")?;
                LayerKind::of_media(item.facts.kind, id)
            }
            Thing::Comp(comp) if project.holds_comp(comp, home) => {
                return Err("a comp can not be inside itself".to_owned());
            }
            Thing::Comp(comp) => LayerKind::Comp { comp },
            other => return Err(format!("a layer can not show {}", written(other))),
        };
        work.edit.change_source(layer, kind).map_err(said)
    }
}

impl Remove {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let things = self.things.iter().map(|t| work.thing(t)).collect::<Result<Vec<_>, _>>()?;
        if let [Thing::Item(node)] = things.as_slice()
            && let Some(Thing::Graph(graph)) = work.edit.project().holder(*node)
        {
            return work.edit.delete_nodes(graph, &[*node].into()).map_err(said);
        }
        work.edit.remove(&things, work.frame).map_err(said)
    }
}

impl Rename {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let thing = work.thing(&self.thing)?;
        work.edit.rename(thing, &self.name).map_err(said)
    }
}

impl AddMarker {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let on = match &self.on {
            Some(on) => work.thing(on)?,
            None => Thing::Comp(work.comp(None)?),
        };
        let at = work.at(&self.at, on)?;
        let length = self.length.as_ref().map_or(Ok(Frame(0)), |l| work.at(l, on))?.max(Frame(0));
        let color = self.color.as_deref().map(label).transpose()?.flatten();
        let id = work.edit.add_marker(on, at).map_err(said)?;
        let marker = work.edit.marker(id).map_err(said)?;
        (marker.length, marker.color, marker.name) = (length, color, self.name.as_deref().map(Name::own));
        work.made(self.called.as_ref(), Thing::Marker(id))
    }
}

impl AddGroup {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let layers = work.layers(&self.layers)?;
        let comp = work.comp_of(*layers.first().ok_or("say which layers")?)?;
        let group = work.edit.add_group(comp, layers).map_err(said)?;
        if let Some(name) = &self.name {
            work.edit.rename(Thing::Group(group), name).map_err(said)?;
        }
        work.made(self.called.as_ref(), Thing::Group(group))
    }
}

impl AddBin {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let inside = self.inside.as_ref().map(|b| bin(work, b)).transpose()?;
        let made = work.edit.add_bin(inside.map(AnyId::from_number));
        if let Some(name) = &self.name {
            work.edit.rename(Thing::Bin(made), name).map_err(said)?;
        }
        work.made(self.called.as_ref(), Thing::Bin(made))
    }
}

fn bin(work: &Work<'_, '_>, typed: &str) -> Result<u64, String> {
    match work.thing(typed)? {
        Thing::Bin(id) => Ok(id.number()),
        other => Err(format!("{} is not a bin", written(other))),
    }
}

impl File {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let into = self.bin.as_ref().map(|b| bin(work, b)).transpose()?.map(AnyId::from_number);
        for typed in &self.things {
            let thing = work.thing(typed)?;
            work.edit.filing(thing).map_err(said)?.bin = into;
        }
        Ok(())
    }
}
