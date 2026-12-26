//! What an AI can read: the project, a comp, a layer, a part, a mask or a graph, with the words he sees and the numbers
//! as they are on a frame.

use crate::Refusal;
use crate::change::When;
use crate::refs::{Names, written, written_address};
use crate::values::{rounded, to_json};
use app_commands::App;
use app_labels::thing as name;
use app_project::graph::Socket;
use app_project::schema::ParamSpec;
use app_project::{
    Address, Comp, Eval, Family, Graph, Item, Layer, LayerId, LayerKind, Marker, Moment, Project, Prop, Span, Thing,
    TimePoint,
};
use app_time::Fps;
use serde::Deserialize;
use serde_json::{Map, Value as Json, json};

/// Longer than this fills the head of the AI. It is told to ask for less at a time.
const LONGEST: usize = 60_000;
/// More keys than this are only counted, with the first and the last.
const MANY_KEYS: usize = 60;

#[derive(Deserialize)]
struct Args {
    #[serde(default)]
    things: Vec<String>,
    at: Option<When>,
    /// Also the values that are as new.
    #[serde(default)]
    all_values: bool,
}

pub fn read(app: &mut App, args: &Json) -> Result<Json, Refusal> {
    let asked = Args::deserialize(args).map_err(|why| why.to_string())?;
    if let Some(at) = &asked.at {
        app.go_to(at.frame(app.comp().map(|c| c.fps))?);
    }
    let names = Names::default();
    let project = app.store.project();
    let things = asked.things.iter().map(|t| names.thing(project, t)).collect::<Result<Vec<_>, _>>()?;
    let reading = Reading { app, eval: app.eval(), project, all: asked.all_values };
    if things.is_empty() {
        return Ok(reading.project());
    }
    let mut out = Map::new();
    let mut length = 0;
    for thing in things {
        let found = reading.thing(thing)?;
        length += found.to_string().len();
        if length > LONGEST {
            let more = if asked.all_values { " and without all_values" } else { "" };
            return Err(format!("that is too much at once. Read fewer things at a time{more}"));
        }
        out.insert(written(thing), found);
    }
    Ok(Json::Object(out))
}

struct Reading<'a> {
    app: &'a App,
    eval: Eval<'a>,
    project: &'a Project,
    all: bool,
}

/// Leaves out what says nothing, so an answer is short.
fn put(out: &mut Map<String, Json>, key: &str, value: Json) {
    let is_nothing = match &value {
        Json::Null | Json::Bool(false) => true,
        Json::Array(list) => list.is_empty(),
        Json::Object(fields) => fields.is_empty(),
        _ => false,
    };
    if !is_nothing {
        out.insert(key.to_owned(), value);
    }
}

fn fields(pairs: impl IntoIterator<Item = (&'static str, Json)>) -> Json {
    let mut out = Map::new();
    pairs.into_iter().for_each(|(key, value)| put(&mut out, key, value));
    Json::Object(out)
}

fn rate(fps: Fps) -> Json {
    rounded(fps.per_second())
}

fn span(span: Span) -> Json {
    json!([span.start.0, span.end.0])
}

impl Reading<'_> {
    fn name(&self, thing: Thing) -> Json {
        json!(name(self.project, thing))
    }

    fn project(&self) -> Json {
        let comps = self.project.comps().map(|c| {
            fields([
                ("ref", json!(written(Thing::Comp(c.id)))),
                ("name", self.name(Thing::Comp(c.id))),
                ("size", json!(c.size)),
                ("fps", rate(c.fps)),
                ("frames", span(c.range)),
                ("layers", json!(c.layers().count())),
                ("bin", json!(c.filing.bin.map(|b| written(Thing::Bin(b))))),
            ])
        });
        let media = self.project.media().map(|m| self.media(m));
        let graphs = self.project.graphs().map(|g| self.graph_line(g));
        let bins = self.project.bins().map(|b| {
            fields([
                ("ref", json!(written(Thing::Bin(b.id)))),
                ("name", self.name(Thing::Bin(b.id))),
                ("inside", json!(b.parent.map(|p| written(Thing::Bin(p))))),
            ])
        });
        fields([
            ("comps", comps.collect()),
            ("media", media.collect()),
            ("graphs", graphs.collect()),
            ("bins", bins.collect()),
        ])
    }

    fn media(&self, item: &app_project::MediaItem) -> Json {
        let facts = &item.facts;
        fields([
            ("ref", json!(written(Thing::Media(item.id)))),
            ("name", self.name(Thing::Media(item.id))),
            ("kind", json!(facts.kind)),
            ("size", if facts.size[0] > 0 { json!(facts.size) } else { Json::Null }),
            ("fps", facts.fps.map_or(Json::Null, rate)),
            ("seconds", if facts.seconds > 0.0 { rounded(facts.seconds) } else { Json::Null }),
            ("sound", json!(facts.has_sound)),
            ("bin", json!(item.filing.bin.map(|b| written(Thing::Bin(b))))),
            ("file", json!(item.file_name())),
        ])
    }

    fn graph_line(&self, graph: &Graph) -> Json {
        fields([
            ("ref", json!(written(Thing::Graph(graph.id)))),
            ("name", self.name(Thing::Graph(graph.id))),
            ("nodes", json!(graph.nodes().len())),
            ("is_a_group", json!(graph.is_group())),
            ("makes_files", json!(graph.makes_files)),
        ])
    }

    fn thing(&self, thing: Thing) -> Result<Json, Refusal> {
        let project = self.project;
        let gone = || format!("{} is gone", written(thing));
        Ok(match thing {
            Thing::Comp(id) => self.comp(project.comp(id).ok_or_else(gone)?),
            Thing::Layer(id) => {
                self.layer(project.comp_of(thing).ok_or_else(gone)?, project.layer(id).ok_or_else(gone)?)
            }
            Thing::Item(id) => self.part(project.item(id).ok_or_else(gone)?, true),
            Thing::Mask(id) => {
                let mask = project.mask(id).ok_or_else(gone)?;
                let users = project.users_of(thing);
                fields([
                    ("name", self.name(thing)),
                    ("moves_with", json!(mask.follows.map(|l| written(Thing::Layer(l))))),
                    ("used_by", users.iter().map(written_address).collect()),
                    ("shapes", mask.items.all().map(|(_, i)| self.part(i, true)).collect()),
                ])
            }
            Thing::Graph(id) => self.graph(project.graph(id).ok_or_else(gone)?),
            Thing::Media(id) => self.media(project.media_item(id).ok_or_else(gone)?),
            Thing::Track(id) => {
                let home = project.comp_of(thing).ok_or_else(gone)?;
                self.track(home, home.tracks.iter().find(|t| t.id == id).ok_or_else(gone)?)
            }
            _ => {
                return Err(format!(
                    "{} has nothing more to read: it stands in the comp or project it is in",
                    written(thing)
                ));
            }
        })
    }

    fn comp(&self, comp: &Comp) -> Json {
        let masks = comp.masks().map(|m| {
            let thing = Thing::Mask(m.id);
            json!({ "ref": written(thing), "name": self.name(thing) })
        });
        let groups = comp.groups.iter().map(|g| {
            let layers: Vec<_> = g.layers.iter().map(|l| written(Thing::Layer(*l))).collect();
            json!({ "ref": written(Thing::Group(g.id)), "name": self.name(Thing::Group(g.id)), "layers": layers })
        });
        fields([
            ("name", self.name(Thing::Comp(comp.id))),
            ("size", json!(comp.size)),
            ("fps", rate(comp.fps)),
            ("frames", span(comp.range)),
            ("color_view", json!(comp.color_view)),
            ("tracks_from_the_bottom", comp.tracks.iter().map(|t| self.track(comp, t)).collect()),
            ("markers", comp.markers.iter().map(|m| self.marker(m)).collect()),
            ("masks", masks.collect()),
            ("groups", groups.collect()),
        ])
    }

    fn track(&self, comp: &Comp, track: &app_project::Track) -> Json {
        let clips = comp.draw_order().into_iter().filter(|l| l.track == track.id);
        fields([
            ("ref", json!(written(Thing::Track(track.id)))),
            ("name", self.name(Thing::Track(track.id))),
            ("locked", json!(track.locked)),
            ("muted", json!(track.muted)),
            ("layers", clips.map(|l| self.clip(l)).collect()),
        ])
    }

    fn marker(&self, marker: &Marker) -> Json {
        fields([
            ("ref", json!(written(Thing::Marker(marker.id)))),
            ("name", self.name(Thing::Marker(marker.id))),
            ("frame", json!(marker.frame.0)),
            ("length", if marker.length.0 > 0 { json!(marker.length.0) } else { Json::Null }),
            ("color", json!(marker.color)),
        ])
    }

    /// A layer in the list of its comp.
    fn clip(&self, layer: &Layer) -> Json {
        let parts = layer.items.all().map(|(_, i)| {
            let off = if i.enabled { "" } else { " (off)" };
            json!(format!("{} {}{off}", written(Thing::Item(i.id)), name(self.project, Thing::Item(i.id))))
        });
        let moves = |(key, prop): (&app_project::ParamKey, &Prop)| {
            let does = prop.is_animated() || prop.expression.is_some() || !prop.drivers.is_empty();
            does.then(|| json!(key.as_str()))
        };
        fields([
            ("ref", json!(written(Thing::Layer(layer.id)))),
            ("name", self.name(Thing::Layer(layer.id))),
            ("kind", json!(layer.kind.code())),
            ("frames", span(layer.span)),
            ("shows", json!(layer.kind.shows().map(written))),
            ("parent", json!(layer.parent.map(|p| written(Thing::Layer(p))))),
            ("muted", json!(layer.muted)),
            ("parts", parts.collect()),
            ("moving_values", layer.params.iter().filter_map(moves).collect()),
        ])
    }

    fn layer(&self, comp: &Comp, layer: &Layer) -> Json {
        let owner = Thing::Layer(layer.id);
        let mut out = Map::new();
        if let Json::Object(line) = self.clip(layer) {
            out = line.into_iter().filter(|(key, _)| !["parts", "moving_values", "ref"].contains(&&**key)).collect();
        }
        put(&mut out, "comp", json!(written(Thing::Comp(comp.id))));
        put(&mut out, "track", json!(written(Thing::Track(layer.track))));
        put(&mut out, "locked", json!(comp.is_locked(layer)));
        put(&mut out, "sound_off", json!(layer.sound_off));
        for (key, fade) in [("fade_in", layer.fades.start), ("fade_out", layer.fades.finish)] {
            if fade.long.0 > 0 {
                put(&mut out, key, rounded(comp.fps.seconds(fade.long)));
            }
        }
        put(&mut out, "color", json!(layer.color));
        if self.project.source_seconds(layer).is_some() {
            put(
                &mut out,
                "begins_at_second_of_its_source",
                rounded(layer.source_time(layer.span.start.0 as f64, comp.fps)),
            );
            if !layer.time.is_plain() {
                let now = layer.time_now(comp.fps);
                let begins = now.ends()[0];
                let point = |p: &TimePoint| json!([rounded(p.at - begins), rounded(p.film), rounded(p.soft)]);
                put(&mut out, "time", now.points().iter().map(point).collect());
            }
        }
        put(&mut out, "size", self.size(comp, layer));
        put(&mut out, "box_in_the_picture", self.corners(comp, layer.id));
        put(&mut out, "values", self.values(owner));
        for family in Family::ALL {
            let parts = layer.items.of(family).iter().map(|i| self.part(i, false));
            put(&mut out, &format!("{}s", family.code()), parts.collect());
        }
        put(&mut out, "markers", layer.markers.iter().map(|m| self.marker(m)).collect());
        Json::Object(out)
    }

    fn size(&self, comp: &Comp, layer: &Layer) -> Json {
        if layer.kind == LayerKind::Text {
            return Json::Null; // Its box in the picture says more.
        }
        self.project.layer_size(comp, layer).map(rounded).into_iter().collect()
    }

    /// Around what is seen of it now: left, top, right, bottom, in pixels of the comp.
    fn corners(&self, comp: &Comp, layer: LayerId) -> Json {
        if self.app.session.comp != Some(comp.id) {
            return Json::Null;
        }
        let Some(points) = self.app.layer_outline(layer) else { return Json::Null };
        let of = |axis: usize| points.iter().filter_map(move |p| p.get(axis).copied());
        let low = [0, 1].map(|axis| of(axis).fold(f64::INFINITY, f64::min));
        let high = [0, 1].map(|axis| of(axis).fold(f64::NEG_INFINITY, f64::max));
        let round = |n: &f64| rounded((n * 10.0).round() / 10.0);
        json!({ "at_frame": self.app.session.frame.0, "left_top_right_bottom": low.iter().chain(&high).map(round).collect::<Vec<_>>() })
    }

    /// `alone` = it was asked for by itself, so all is said about it.
    fn part(&self, item: &Item, alone: bool) -> Json {
        let thing = Thing::Item(item.id);
        let holder = if alone { self.project.holder(item.id).map(written) } else { None };
        fields([
            ("ref", json!(written(thing))),
            ("name", self.name(thing)),
            ("kind", json!(item.kind.as_str())),
            ("off", json!(!item.enabled)),
            ("on", json!(holder)),
            ("values", self.values(thing)),
        ])
    }

    /// Those that have a row in Properties. What is as new is only said when it is asked for.
    fn values(&self, owner: Thing) -> Json {
        let mut out = Map::new();
        for spec in self.project.rows(owner) {
            let at = Address::new(owner, &spec.key);
            let Some(prop) = self.project.prop(&at) else { continue };
            if self.all {
                out.insert(spec.key.to_string(), self.value(&at, prop, &spec));
            } else if self.project.is_changed(&at) || !spec.keyable || owner_is_small(self.project, owner) {
                let whole = prop.is_animated() || prop.expression.is_some() || !prop.drivers.is_empty();
                let now = if whole { self.value(&at, prop, &spec) } else { to_json(&prop.base) };
                out.insert(spec.key.to_string(), now);
            }
        }
        Json::Object(out)
    }

    fn value(&self, at: &Address, prop: &Prop, spec: &ParamSpec) -> Json {
        let moment = self.moment(at.owner);
        let now = moment.and_then(|m| self.eval.value(at, m)).unwrap_or_else(|| prop.base.clone());
        let fault = moment.and_then(|m| self.eval.fault(at, m)).map(|f| app_expr::fault_text(&f));
        let follows = prop.drivers.iter().map(|d| {
            fields([
                ("source", json!(written_address(&d.source))),
                ("component", json!(d.component)),
                ("source_component", json!(d.source_component)),
            ])
        });
        let about = self.all.then(|| {
            let choices: Vec<_> = spec.choices.codes().iter().map(|c| (*c).to_owned()).collect();
            [
                ("called", json!(app_labels::value(spec))),
                ("least", spec.min.map_or(Json::Null, rounded)),
                ("most", spec.max.map_or(Json::Null, rounded)),
                ("unit", json!(spec.unit).as_str().filter(|u| *u != "none").map_or(Json::Null, |u| json!(u))),
                ("one_of", json!(choices)),
                ("can_have_keyframes", json!(spec.keyable)),
            ]
        });
        let code = prop.expression.as_ref();
        let own = [
            ("now", to_json(&now)),
            ("keyframes", keys(prop)),
            ("expression", json!(code.map(|c| app_expr::shown(self.project, at, c)))),
            ("expression_is_off", json!(code.is_some_and(|c| !c.enabled))),
            ("fault", json!(fault)),
            ("follows", follows.collect()),
        ];
        fields(own.into_iter().chain(about.into_iter().flatten()))
    }

    /// The playhead, in the comp these hands are in. In another comp its first frame.
    fn moment(&self, owner: Thing) -> Option<Moment> {
        let here = self.app.now();
        match self.project.comp_of(owner) {
            Some(comp) if here.is_none_or(|m| m.comp != comp.id) => Some(Moment::new(comp.id, comp.range.start)),
            _ => here,
        }
    }

    fn graph(&self, graph: &Graph) -> Json {
        let wiring = self.project.wiring(graph.id);
        let socket = |s: &Socket| {
            let part = s.part.map(|p| format!(" component {p}")).unwrap_or_default();
            format!("{}/{}{part}", written(Thing::Item(s.node)), s.key.as_str())
        };
        let nodes = graph.nodes().iter().map(|node| {
            let mut out = match self.part(node, false) {
                Json::Object(fields) => fields,
                _ => Map::new(),
            };
            put(&mut out, "position", graph.place(node.id).map(rounded).into_iter().collect());
            if let Some(wiring) = &wiring {
                let ways = |ports: Vec<app_project::graph::Port>| ports.iter().map(|p| json!(p.key.as_str())).collect();
                put(&mut out, "takes", ways(wiring.ports_in(node.id)));
                put(&mut out, "gives", ways(wiring.ports_out(node.id)));
            }
            Json::Object(out)
        });
        let inputs = graph.inputs.iter().map(|i| {
            json!({ "key": i.key.as_str(), "name": app_labels::name(&i.name, None), "default": to_json(&i.default) })
        });
        let wires = graph.links.iter().map(|l| json!({ "from": socket(&l.from), "to": socket(&l.to) }));
        let mut line = match self.graph_line(graph) {
            Json::Object(fields) => fields,
            _ => Map::new(),
        };
        put(&mut line, "nodes", nodes.collect());
        put(&mut line, "wires", wires.collect());
        put(&mut line, "inputs", inputs.collect());
        Json::Object(line)
    }
}

/// An effect, a shape or a node has few values, and which are at their default says something too.
fn owner_is_small(project: &Project, owner: Thing) -> bool {
    matches!(owner, Thing::Item(_)) && project.rows(owner).len() <= 12
}

fn keys(prop: &Prop) -> Json {
    let one = |k: &app_project::Key| {
        let soft = |handles: &[app_project::Handle]| handles.iter().any(|h| h.time > 0.0);
        let swing = k.swings.iter().flatten().next().map(|s| match s.kind {
            app_project::SwingKind::Spring => json!("spring"),
            app_project::SwingKind::Bounce => json!("bounce"),
        });
        let ease = match (k.hold, soft(&k.before), soft(&k.after)) {
            (true, ..) => json!("hold"),
            _ if swing.is_some() => swing.unwrap_or_default(),
            (_, true, true) => json!("both"),
            (_, true, false) => json!("in"),
            (_, false, true) => json!("out"),
            _ => Json::Null,
        };
        fields([("at", json!(k.frame.0)), ("value", to_json(&k.value)), ("ease", ease)])
    };
    if prop.keys.len() <= MANY_KEYS {
        return prop.keys.iter().map(one).collect();
    }
    let ends = [prop.keys.first(), prop.keys.last()].into_iter().flatten().map(one).collect::<Vec<_>>();
    json!({ "count": prop.keys.len(), "first_and_last": ends })
}
