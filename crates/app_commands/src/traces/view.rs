//! What the viewer shows of a track, and what he turns on and off while he works on it.

use super::runs::{OnFilm, TraceLook};
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason};
use app_geom::{Mat3, Point};
use app_project::schema::SPOT;
use app_project::{ItemId, LayerId, Thing};
use app_trace::{Subject, between};
use serde::{Deserialize, Serialize};

/// Around places of his own when there is no area, in pixels of the film.
const AROUND: f64 = 60.0;

/// How he works on tracks. Like the rest of the view it is his own, and no step for undo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TraceSettings {
    /// The corners lay the surface. Off: they put the track right.
    #[serde(skip)]
    pub surface: bool,
    /// The surface stands still in the viewer while the film goes, as it lies in this frame of the film.
    #[serde(skip)]
    pub hold: Option<i64>,
    /// A picture lies on the surface, to see how well it sits.
    #[serde(skip)]
    pub picture: bool,
    pub grid: bool,
    pub outlines: bool,
    pub reference: Reference,
}

/// Three close pictures of the place he holds: in the last frame he vouched for, now, and in the next one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reference {
    pub is_on: bool,
    /// One under the other.
    pub upright: bool,
    /// Of the cross, in degrees.
    pub turn: f64,
    /// In percent of a pixel of the film.
    pub zoom: f64,
    /// Where the one in the middle is, as parts of the window. `None` = he has never moved it.
    pub place: Option<[f32; 2]>,
    /// How wide each of them is, in points.
    pub wide: f32,
}

impl Reference {
    pub const ZOOM: [f64; 2] = [100.0, 1600.0];
    pub const TURN: [f64; 2] = [-90.0, 90.0];
    pub const WIDE: [f32; 2] = [90.0, 900.0];

    /// Read from a file, it may be anything.
    #[must_use]
    pub fn sound(self) -> Self {
        let usual = Self::default();
        let real = |n: f64, or: f64, [least, most]: [f64; 2]| if n.is_finite() { n.clamp(least, most) } else { or };
        let place = self.place.filter(|p| p.iter().all(|n| n.is_finite())).map(|p| p.map(|n| n.clamp(0.0, 1.0)));
        let wide = real(self.wide.into(), usual.wide.into(), Self::WIDE.map(f64::from)) as f32;
        Self {
            turn: real(self.turn, usual.turn, Self::TURN),
            zoom: real(self.zoom, usual.zoom, Self::ZOOM),
            place,
            wide,
            ..self
        }
    }
}

impl Default for Reference {
    fn default() -> Self {
        Self { is_on: true, upright: false, turn: 0.0, zoom: 260.0, place: None, wide: 200.0 }
    }
}

impl Default for TraceSettings {
    fn default() -> Self {
        let reference = Reference::default();
        Self { surface: false, hold: None, picture: false, grid: true, outlines: true, reference }
    }
}

/// A part of a track he can take hold of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    /// Counted from the top left, with the clock.
    Corner(usize),
    /// All of the surface.
    Surface,
    Spot(ItemId),
}

/// The track he works on, as it lies in the frame that is seen.
#[derive(Debug, Clone, PartialEq)]
pub struct TraceView {
    pub trace: LayerId,
    /// Of the film.
    pub frame: i64,
    /// From pixels of the film to the picture he sees.
    pub film: Mat3,
    /// From the frame it was drawn in to this one, in pixels of the film.
    pub pose: Mat3,
    /// `None` = nobody has looked here yet.
    pub look: Option<TraceLook>,
    /// It was drawn in this frame.
    pub is_base: bool,
    /// Something was found out about other frames than the one it was drawn in.
    pub is_followed: bool,
    /// The surface, or the box around what is followed, as it lies in the frame it was drawn in.
    pub corners: Option<[Point; 4]>,
    /// Places of his own that are not hidden, in the same way.
    pub spots: Vec<(ItemId, Point)>,
}

impl TraceView {
    /// From the frame it was drawn in to what he sees.
    pub fn to_seen(&self) -> Mat3 {
        self.film.after(&self.pose)
    }

    /// From a square of one by one to the surface as he sees it.
    pub fn surface_seen(&self) -> Option<Mat3> {
        let seen = self.to_seen();
        between([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], self.corners?.map(|c| seen.point(c)))
    }

    /// Where a part is, as he drew it.
    pub fn base_of(&self, grip: Grip) -> Option<Point> {
        match grip {
            Grip::Corner(i) => self.corners?.get(i).copied(),
            Grip::Spot(id) => self.spots.iter().find(|(spot, _)| *spot == id).map(|(_, at)| *at),
            Grip::Surface => None,
        }
    }
}

/// The surface he has laid, or a box around all that is followed. There is always one when something is.
pub(super) fn corners_of(on: &OnFilm<'_>, subject: &Subject) -> Option<[Point; 4]> {
    on.trace.surface.or_else(|| boxed(subject.area.iter().flatten(), 0.0))
}

pub(super) fn boxed<'a>(points: impl Iterator<Item = &'a Point>, more: f64) -> Option<[Point; 4]> {
    let ends = points.fold(None, |all: Option<[f64; 4]>, [x, y]| {
        let [l, t, r, b] = all.unwrap_or([*x, *y, *x, *y]);
        Some([l.min(*x), t.min(*y), r.max(*x), b.max(*y)])
    });
    let [l, t, r, b] = ends?;
    let [l, t, r, b] = [l - more, t - more, r + more, b + more];
    (r - l > 1e-6 && b - t > 1e-6).then_some([[l, t], [r, t], [r, b], [l, b]])
}

/// Four places that say how all of it moves, also when it is only places of his own.
pub(super) fn frame_of(on: &OnFilm<'_>, subject: &Subject) -> Option<[Point; 4]> {
    corners_of(on, subject).or_else(|| boxed(subject.points.iter(), AROUND))
}

impl App {
    /// The track he works on, or the one that what he draws on follows.
    pub fn trace_at_hand(&self) -> Option<LayerId> {
        let project = self.store.project();
        let mut next = match self.holder()? {
            Thing::Mask(mask) => project.mask(mask)?.follows,
            Thing::Layer(layer) => Some(layer),
            _ => None,
        };
        // Longer than this it goes round.
        for _ in 0..64 {
            let layer = project.layer(next?)?;
            if layer.trace().is_some() {
                return next;
            }
            next = layer.parent;
        }
        None
    }

    /// The track he works on. `None` = it is none, or it has no film or nothing drawn on it.
    pub fn trace_view(&self) -> Option<TraceView> {
        let trace = self.trace_at_hand()?;
        let on = self.trace_on_film(trace).ok()?;
        let frame = self.eval().trace_frame(trace, self.now()?)?;
        let base = on.trace.base?;
        let spots = self.shape_items(Thing::Layer(trace)).iter();
        let spots = spots.filter(|i| i.enabled && i.kind.as_str() == SPOT).filter_map(|i| {
            let at = self.eval().values(Thing::Item(i.id), self.now()?).pair("position");
            Some((i.id, at))
        });
        Some(TraceView {
            trace,
            frame,
            film: self.seen_matrix(on.film.id)?,
            pose: on.trace.pose(frame),
            look: on.trace.known(frame).map(|_| {
                TraceLook::of(if on.trace.anchors.contains_key(&frame) { None } else { on.trace.found.get(&frame) })
            }),
            is_base: base == frame,
            is_followed: !on.trace.found.is_empty() || !on.trace.anchors.is_empty(),
            corners: corners_of(&on, &self.subject(&on)),
            spots: spots.collect(),
        })
    }

    /// What moves the picture he sees so that the surface lies still. `None` = it goes as it does.
    pub fn held_still(&self) -> Option<Mat3> {
        let hold = self.session.view.trace.hold.filter(|_| self.free_view().is_none() && !self.session.view.clean)?;
        let view = self.trace_view()?;
        let trace = self.store.project().layer(view.trace)?.trace()?;
        let back = view.to_seen().inverse()?;
        Some(view.film.after(&trace.pose(hold)).after(&back))
    }

    /// What of the track he has picked, to move it with the keys and see it close.
    pub fn picked_grip(&self) -> Option<Grip> {
        let Some(Thing::Layer(trace)) = self.holder() else { return None };
        let layer = self.store.project().layer(trace)?;
        layer.trace()?;
        if let Some(corner) = self.session.trace_corner {
            return Some(Grip::Corner(corner));
        }
        let picked = self.picked_shapes(Thing::Layer(trace));
        let [only] = picked.as_slice() else { return None };
        (self.store.project().item(*only)?.kind.as_str() == SPOT).then_some(Grip::Spot(*only))
    }

    /// Where the four corners of a followed surface can be taken hold of.
    pub fn has_corners(&self, view: &TraceView) -> bool {
        self.is_on_trace(view) && view.is_followed && view.corners.is_some() && self.session.view_tool.is_picking()
    }

    /// The shapes on the film are away while he works on something else: not seen, and not picked.
    pub fn hides_shapes(&self) -> bool {
        !self.session.view.trace.outlines && self.session.view_tool.is_picking() && self.trace_at_hand().is_some()
    }

    /// He works on the track itself, and not on something that follows it.
    pub fn is_on_trace(&self, view: &TraceView) -> bool {
        self.holder() == Some(Thing::Layer(view.trace))
    }
}

pub(super) fn commands() -> Vec<Command> {
    let turn = |id: &'static str, need: fn(&App) -> Result<(), Reason>, which: fn(&mut TraceSettings) -> &mut bool| {
        Command::new(id, Need::Check(need), ActsOn::NotLayers, move |app| {
            let on = which(&mut app.session.view.trace);
            *on = !*on;
            Ok(())
        })
    };
    vec![
        turn("trace.surface", own_surface, |t| &mut t.surface),
        Command::looks("trace.hold", Need::Check(followed), |app| {
            let now = app.trace_view().map(|v| v.frame);
            let hold = &mut app.session.view.trace.hold;
            *hold = if hold.is_none() { now } else { None };
        }),
        turn("trace.picture", followed, |t| &mut t.picture),
        turn("trace.grid", a_trace, |t| &mut t.grid),
        turn("trace.outlines", a_trace, |t| &mut t.outlines),
        turn("trace.reference", a_trace, |t| &mut t.reference.is_on),
        turn("trace.vertical", with_reference, |t| &mut t.reference.upright),
    ]
}

/// He works on one, or on something that follows one.
fn a_trace(app: &App) -> Result<(), Reason> {
    when(app.trace_at_hand().is_some(), "no_trace")
}

fn own_surface(app: &App) -> Result<(), Reason> {
    app.some_trace()?;
    followed(app)
}

/// The surface is known in more than the frame it was drawn in.
pub(super) fn followed(app: &App) -> Result<(), Reason> {
    a_trace(app)?;
    when(app.trace_view().is_some_and(|v| v.is_followed && v.corners.is_some()), "not_followed")
}

fn with_reference(app: &App) -> Result<(), Reason> {
    a_trace(app)?;
    when(app.session.view.trace.reference.is_on, "no_reference")
}
