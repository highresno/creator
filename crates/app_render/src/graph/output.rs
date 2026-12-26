//! What comes into an Output folder: whole comps, nodes between them, and a canvas of the size the film has. There is no
//! layer here; the canvas is the area everything lies in.

use super::kept::{Exact, id_of};
use super::place::Frame;
use super::{Level, Made, Site, Walk, key_of};
use crate::RenderError;
use crate::compose::Stage;
use crate::passes::{Onto, shader};
use crate::picture::Picture;
use crate::stack::Around;
use app_geom::Mat3;
use app_project::graph::{FilmId, Flat, IN, Numbers, Source, Spot};
use app_project::{AnyId, LayerId, Moment, Value};
use std::cell::RefCell;

/// How a picture is put on a canvas of another size.
struct Refit<'a> {
    from: [u32; 2],
    onto: [u32; 2],
    how: &'a str,
}

/// Larger than this many times its own size a picture is not drawn again, only blown up.
const MOST: f64 = 4.0;

fn area([w, h]: [u32; 2]) -> [f64; 4] {
    [0.0, 0.0, f64::from(w), f64::from(h)]
}

fn on_canvas(size: [u32; 2]) -> Around {
    Around { area: area(size), seen: None, to_comp: Mat3::IDENTITY, comp: size.map(f64::from) }
}

impl Stage<'_> {
    /// The picture that is packed for this film. `frame` is one of the comp that gives it its time.
    pub(crate) fn output(&mut self, film: &FilmId, frame: f64, detail: f64) -> Result<Picture, RenderError> {
        let project = self.eval.project();
        let facts = project.film_facts(film).ok_or(RenderError::NoComp)?;
        let (flat, user) = (Flat::of_film(project, film), project.item(film.output.node));
        let (flat, user) = flat.zip(user).ok_or(RenderError::NoComp)?;
        let lead = facts.lead.comp().and_then(|c| project.comp(c)).ok_or(RenderError::NoComp)?;
        let source = Flat::into(&flat, &facts.encode, &facts.encode.socket(IN)).ok_or(RenderError::NoComp)?;
        let from = flat.canvas_before(&facts.encode).unwrap_or(facts.size);
        let now = Moment { comp: lead.id, frame };
        let site = Site {
            layer: None,
            // No layer has the number of a node, so nothing is kept in the place of something else.
            id: LayerId::from_number(film.output.node.number()),
            begins: lead.range.start.0 as f64,
            user,
            around: on_canvas(from),
            now,
        };
        let (size, detail) = self.passes.fit(facts.size.map(f64::from), detail);
        let numbers = Numbers::new(&flat, self.eval, now);
        let incoming = self.nothing(detail);
        // Some films have only even sizes. Then the last row or column is left out.
        let whole = Frame { origin: [0.0; 2], size, detail, loose: false };
        let stage = RefCell::new(self);
        let made = Walk::new(&stage, &flat, numbers, site, incoming).picture(&source);
        let mut stage = stage.borrow_mut();
        let texture = match &made {
            Some(made) => stage.laid(&made.picture, &whole),
            None => {
                let texture = stage.passes.room(size);
                stage.passes.clear(&texture);
                texture
            }
        };
        Ok(whole.holding(texture))
    }

    /// Stands for the picture that would come from a layer. Only how fine it is counts.
    fn nothing(&mut self, detail: f64) -> Made {
        let texture = self.passes.room([1, 1]);
        self.passes.clear(&texture);
        let picture = Picture::new(texture, [0.0; 2], detail);
        Made { picture, key: key_of(&("nothing", Exact(&[detail]))) }
    }
}

impl Walk<'_, '_> {
    /// A comp in the middle of the canvas. The one that gives the time is shown as it is at that moment; another one
    /// begins together with it, and is empty when it is over.
    pub(super) fn whole_comp(&self, spot: &Spot) -> Option<Made> {
        let id = self.flat.comp_at(spot)?;
        let (project, now) = (self.project(), self.numbers.moment());
        let (comp, lead) = (project.comp(id)?, project.comp(now.comp)?);
        let frame = if id == now.comp {
            now.frame
        } else {
            let seconds = (now.frame - lead.range.start.0 as f64) / lead.fps.per_second();
            // Whole frames, as for a comp in a comp.
            let frame = (comp.frame_inside(seconds) + 1e-6).floor();
            if !comp.range.holds(frame) {
                return None;
            }
            frame
        };
        let detail = self.incoming.picture.detail;
        let mut stage = self.stage.borrow_mut();
        stage.depth += 1;
        let made = stage.comp(id, frame, detail);
        stage.depth -= 1;
        let mut picture = made.ok()?;
        let [left, top, right, bottom] = self.site.around.area;
        let [w, h] = comp.size.map(f64::from);
        // On whole pixels, so a comp that is an odd number smaller stays sharp.
        picture.origin = [(left + (right - left - w) / 2.0).round(), (top + (bottom - top - h) / 2.0).round()];
        let key = id_of(&picture);
        Some(Made { picture, key })
    }

    pub(super) fn resized(&self, spot: &Spot) -> Option<Made> {
        let source = self.flat.into(spot, &spot.socket(IN))?;
        let Some(Value::Pair(size)) = self.flat.setting(spot, "canvas_size") else { return None };
        let onto = size.map(|n| n.round().max(1.0) as u32);
        let from = self.flat.canvas_before(spot).unwrap_or(onto);
        self.refitted(&source, &Refit { from, onto, how: &self.flat.code(spot, "frame_fit") })
    }

    /// What lies inside the frame, on a canvas of that size.
    pub(super) fn cropped(&self, spot: &Spot) -> Option<Made> {
        let source = self.flat.into(spot, &spot.socket(IN))?;
        let ([x, y], size) = self.flat.crop_frame(spot)?;
        let from = self.flat.canvas_before(spot)?;
        let [w, h] = size.map(f64::from);
        let detail = self.incoming.picture.detail;
        let made = self.on_own_canvas(from, detail).picture(&source)?;
        let inside = Frame::around([x, y, x + w, y + h], detail, false, self.stage.borrow().passes);
        let [left, top, right, bottom] = self.site.around.area;
        let origin = [(left + (right - left - w) / 2.0).round(), (top + (bottom - top - h) / 2.0).round()];
        let outside = Frame { origin, ..inside };
        let key = key_of(&("crop", made.key, &inside, &outside));
        self.keep(key, |stage| Some(outside.holding(stage.laid(&made.picture, &inside))))
    }

    /// The same walk on a canvas of another size: what comes before a node that changes it.
    fn on_own_canvas(&self, size: [u32; 2], detail: f64) -> Self {
        let incoming = self.stage.borrow_mut().nothing(detail);
        let site = Site { around: on_canvas(size), ..self.site };
        // In a repeat it is still the same round, but nothing that was drawn on this canvas counts.
        let same = |l: &Level| Level { start: l.start.clone(), lines: l.lines.clone(), ..Level::default() };
        let levels = RefCell::new(self.levels.borrow().iter().map(same).collect());
        let numbers = self.numbers.at(self.numbers.moment());
        Self { incoming, levels, numbers, site, busy: RefCell::default(), ..*self }
    }

    /// Everything before it is drawn once more as finely as it will be seen, so text and shapes stay sharp when they
    /// get larger and nothing flickers when it gets smaller. Then it is laid in the middle of the new canvas.
    fn refitted(&self, source: &Source, refit: &Refit<'_>) -> Option<Made> {
        let (own, room) = (refit.from.map(f64::from), refit.onto.map(f64::from));
        let shown = app_project::graph::fitted(own, room, refit.how);
        let detail = self.incoming.picture.detail;
        let times = (shown[0] / own[0]).max(shown[1] / own[1]).min(MOST);
        let made = self.on_own_canvas(refit.from, detail * times).picture(source)?;
        let canvas = Frame::around(area(refit.from), detail * times, false, self.stage.borrow().passes);
        let [left, top, right, bottom] = self.site.around.area;
        let corner = [left + (right - left - room[0]) / 2.0, top + (bottom - top - room[1]) / 2.0];
        let edges = [corner[0], corner[1], corner[0] + room[0], corner[1] + room[1]];
        let frame = Frame::around(edges, detail, false, self.stage.borrow().passes);
        let first = [corner[0] + (room[0] - shown[0]) / 2.0, corner[1] + (room[1] - shown[1]) / 2.0];
        let place = frame.place_of([first[0], first[1], first[0] + shown[0], first[1] + shown[1]]);
        let key = key_of(&("canvas", made.key, Exact(&place), &canvas, &frame));
        self.keep(key, |stage| {
            let inside = stage.laid(&made.picture, &canvas);
            let texture = stage.passes.room(frame.size);
            stage.passes.draw(shader!("node_media"), &[place], &[&inside], Onto::Nothing, &texture);
            Some(frame.holding(texture))
        })
    }
}
