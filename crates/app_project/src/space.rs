//! Where layers are: flat in the picture, or standing in space and seen by a camera.
//!
//! A layer in space is still a flat picture. Its place is worked out in space, and a view makes one matrix of it, with
//! perspective: from then on it is handled as any other layer.

use crate::eval::MAX_CHAIN;
use crate::schema::{FOCUS_ON, LOOK_AT};
use crate::{Comp, Eval, Layer, LayerId, LayerKind, Mask, Moment, Thing, Value};
use app_geom::space::{Parts, Space, Spot, View};
use app_geom::{Mat3, Point};

/// What a camera keeps sharp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Focus {
    /// How far ahead of the camera.
    pub distance: f64,
    /// How large the blur gets at most, in pixels of the comp: that of something endlessly far away.
    pub most: f64,
}

impl Focus {
    /// The radius of the blur at a distance from the camera, in pixels of the picture.
    pub fn blur_at(&self, distance: f64) -> f64 {
        if distance <= 0.0 { 0.0 } else { self.most * (distance - self.distance).abs() / distance }
    }
}

/// The part of the picture's height that the largest blur is wide. What turns a real lens into ours needs it too.
pub const LARGEST_BLUR: f64 = 0.15;

impl Eval<'_> {
    /// From the layer's own picture to the comp's picture, parents and camera included. The ONE matrix for the picture,
    /// the handles in the viewer and what the pointer hits. For a layer in space it has perspective: ask `Mat3::outline`
    /// for what is seen of it, a part may be behind the camera.
    pub fn layer_matrix(&self, layer: LayerId, moment: Moment) -> Mat3 {
        self.at_home(layer, moment).map_or(Mat3::IDENTITY, |(comp, layer, moment)| {
            if layer.is_in_space() {
                return self.view(comp, moment).matrix(&self.space(layer.id, moment));
            }
            // What is followed in a film lies on it as it is seen, also when the film itself stands in space.
            let trace = self.with_parents(layer.id).find(|(id, _)| self.is_on_deep_film(*id));
            match trace.and_then(|(trace, _)| Some((trace, comp.layer(trace)?.parent?))) {
                Some((trace, film)) => {
                    let above = self.layer_matrix(film, moment);
                    above.after(&self.matrix_up_to(layer.id, moment, |id| id == trace))
                }
                None => self.flat_matrix(layer.id, moment),
            }
        })
    }

    /// The same for a mask: from where its shapes are counted to the comp. It lies as what it follows.
    pub fn mask_matrix(&self, mask: &Mask, moment: Moment) -> Mat3 {
        mask.follows.map_or(Mat3::IDENTITY, |to| self.matrix_under(to, mask.tied_at, moment))
    }

    /// What lies under a layer, when it was tied to it in this frame of the film (`Layer::tied_at`).
    pub(crate) fn matrix_under(&self, layer: LayerId, tied_at: Option<i64>, moment: Moment) -> Mat3 {
        self.layer_matrix(layer, moment).after(&self.rest(layer, tied_at))
    }

    /// The same in the picture's plane.
    pub(crate) fn flat_under(&self, layer: LayerId, tied_at: Option<i64>, moment: Moment) -> Mat3 {
        self.flat_matrix(layer, moment).after(&self.rest(layer, tied_at))
    }

    /// The frame of its film that a trace or a survey is at, for what is tied to it now. `None` = it is neither, or has
    /// no film.
    pub fn trace_frame(&self, trace: LayerId, moment: Moment) -> Option<i64> {
        let (_, layer, now) = self.at_home(trace, moment)?;
        layer.kind.is_from_film().then_some(())?;
        self.film_frame(layer, now.frame)
    }

    /// How far the corners of a picture have to go to lie on the surface of a trace: top left, top right, bottom right,
    /// bottom left. `area` = left, top, right and bottom of the picture, and `from_comp` takes the comp to its pixels.
    /// `None` = no surface is laid, or it can not be seen from there.
    pub fn to_surface(&self, trace: LayerId, moment: Moment, area: [f64; 4], from_comp: &Mat3) -> Option<[Point; 4]> {
        let surface = self.project().layer(trace)?.trace()?.surface?;
        let (to_comp, [left, top, right, bottom]) = (self.layer_matrix(trace, moment), area);
        let own = [[left, top], [right, top], [right, bottom], [left, bottom]];
        let mut by = [[0.0; 2]; 4];
        for ((by, corner), [x, y]) in by.iter_mut().zip(surface).zip(own) {
            let seen = to_comp.point(corner);
            let to = from_comp.point(seen);
            (to_comp.depth(corner) > 0.0 && from_comp.depth(seen) > 0.0 && to.iter().all(|n| n.is_finite()))
                .then_some(())?;
            *by = [to[0] - x, to[1] - y];
        }
        Some(by)
    }

    /// The same without any depth: what a flat layer has, and what it gets from its parents. A flat layer that hangs on
    /// one in space follows only what that one does in the picture's plane.
    pub fn flat_matrix(&self, layer: LayerId, moment: Moment) -> Mat3 {
        self.matrix_up_to(layer, moment, |_| false)
    }

    fn matrix_up_to(&self, layer: LayerId, moment: Moment, is_last: impl Fn(LayerId) -> bool) -> Mat3 {
        let mut matrix = Mat3::IDENTITY;
        for (id, tied_at) in self.with_parents(layer) {
            matrix = self.own_matrix(id, moment).after(&self.rest(id, tied_at)).after(&matrix);
            if is_last(id) {
                break;
            }
        }
        matrix
    }

    /// Where a layer stands. A flat one lies at depth 0, and moves what hangs on it only in its own plane.
    pub fn space(&self, layer: LayerId, moment: Moment) -> Space {
        let mut place = Space::IDENTITY;
        for (id, tied_at) in self.with_parents(layer) {
            place = self.own_space(id, tied_at, moment).after(&place);
        }
        place
    }

    /// The camera that is filming: the topmost one that is there now. Mute it, or trim it, to cut to the next.
    pub fn camera(&self, comp: &Comp, moment: Moment) -> Option<LayerId> {
        let films = |l: &Layer| l.kind == LayerKind::Camera && l.span.holds(moment.frame) && !comp.is_muted(l);
        // Most comps have none, and then nothing has to be sorted.
        if !comp.layers().any(|l| films(l)) {
            return None;
        }
        comp.draw_order().into_iter().rev().find(|l| films(l)).map(|l| l.id)
    }

    /// From where the comp is seen: by its camera, or from straight in front.
    pub fn view(&self, comp: &Comp, moment: Moment) -> View {
        let still = || View::still(comp.size.map(f64::from));
        self.camera(comp, moment).map_or_else(still, |camera| self.view_of(comp, camera, moment))
    }

    pub fn view_of(&self, comp: &Comp, camera: LayerId, moment: Moment) -> View {
        let owner = Thing::Layer(camera);
        let size = comp.size.map(f64::from);
        let [width, _] = size;
        let mut place = self.space(camera, moment);
        let aim = self.pointed_at(comp, camera, LOOK_AT, moment);
        let roll = self.number(owner, "rotation", moment);
        if let Some(turn) = aim.and_then(|to| View::aimed(place.at, to, roll)) {
            place = Space { at: place.at, ..Space::turned(turn) };
        }
        View::from_place(&place, View::distance_for(self.number(owner, "focal", moment), width), size)
    }

    /// What the camera that is filming keeps sharp. `None` = everything.
    pub fn focus(&self, comp: &Comp, moment: Moment) -> Option<Focus> {
        let camera = self.camera(comp, moment)?;
        let values = self.values(Thing::Layer(camera), moment);
        let [_, height] = comp.size.map(f64::from);
        let most = values.share("dof_amount") * height * LARGEST_BLUR;
        if !values.is_on("dof") || most <= 0.0 {
            return None;
        }
        let on = self.pointed_at(comp, camera, FOCUS_ON, moment);
        let distance = on.map(|spot| self.view_of(comp, camera, moment).depth(spot));
        Some(Focus { distance: distance.unwrap_or_else(|| values.number("focus")), most })
    }

    /// Where the anchor is of the layer a camera points at. Nothing that hangs on the camera: it would run ahead of it.
    fn pointed_at(&self, comp: &Comp, camera: LayerId, param: &str, moment: Moment) -> Option<Spot> {
        let Some(Value::Ref(Some(Thing::Layer(to)))) = self.values(Thing::Layer(camera), moment).get(param) else {
            return None;
        };
        (comp.layer(to).is_some() && !comp.hangs_on(to, &[camera])).then(|| self.anchor_spot(to, moment))
    }

    /// Where the anchor of a layer is in space.
    pub fn anchor_spot(&self, layer: LayerId, moment: Moment) -> Spot {
        self.space(layer, moment).point(self.anchor(layer, moment))
    }

    fn anchor(&self, layer: LayerId, moment: Moment) -> Spot {
        let owner = Thing::Layer(layer);
        let [x, y] = self.pair(owner, "anchor", moment);
        let is_deep = self.project().layer(layer).is_some_and(|l| l.is_in_space());
        [x, y, if is_deep { self.number(owner, "anchor_z", moment) } else { 0.0 }]
    }

    /// The numbers a layer in space is placed by.
    pub fn space_parts(&self, layer: LayerId, moment: Moment) -> Parts {
        let owner = Thing::Layer(layer);
        let number = |param| self.number(owner, param, moment);
        let ([px, py], [sx, sy]) = (self.pair(owner, "position", moment), self.pair(owner, "scale", moment));
        let has_scale = self.project().layer(layer).is_some_and(|l| l.kind != LayerKind::Camera);
        Parts {
            position: [px, py, number("position_z")],
            scale: if has_scale { [sx, sy, number("scale_z")].map(|s| s / 100.0) } else { [1.0; 3] },
            turn: [number("rotation_x"), number("rotation_y"), number("rotation")],
        }
    }

    fn own_space(&self, layer: LayerId, tied_at: Option<i64>, moment: Moment) -> Space {
        if let Some(own) = self.project().layer(layer).filter(|l| l.kind == LayerKind::Survey) {
            return self.camera_of_film(own, moment).unwrap_or(Space::IDENTITY);
        }
        if self.project().layer(layer).is_some_and(|l| l.is_in_space()) {
            return Space::placed(&self.space_parts(layer, moment), self.anchor(layer, moment));
        }
        Space::from(&self.own_matrix(layer, moment).after(&self.rest(layer, tied_at)))
    }

    fn own_matrix(&self, layer: LayerId, moment: Moment) -> Mat3 {
        let owner = Thing::Layer(layer);
        if let Some(own) = self.project().layer(layer).filter(|l| l.kind == LayerKind::Trace) {
            return self.trace_matrix(own, moment);
        }
        if self.project().params(owner).is_none_or(|p| p.get("position").is_none()) {
            return Mat3::IDENTITY; // sound has no place
        }
        let pair = |param| self.pair(owner, param, moment);
        let is_camera = self.project().layer(layer).is_some_and(|l| l.kind == LayerKind::Camera);
        let scale = if is_camera { [1.0; 2] } else { pair("scale").map(|s| s / 100.0) };
        let [ax, ay] = pair("anchor");
        Mat3::moved(pair("position"))
            .after(&Mat3::rotated(self.number(owner, "rotation", moment)))
            .after(&Mat3::scaled(scale))
            .after(&Mat3::moved([-ax, -ay]))
    }

    /// Where the camera that filmed was. Between two frames it is on its way.
    fn camera_of_film(&self, layer: &Layer, moment: Moment) -> Option<Space> {
        let (whole, part) = ((moment.frame + 1e-6).floor(), (moment.frame + 1e-6).fract());
        let from = self.film_frame(layer, whole)? as f64;
        let to = if part < 1e-5 { from } else { self.film_frame(layer, whole + 1.0)? as f64 };
        layer.survey()?.camera(&layer.room_lay()?, from + (to - from) * part)
    }

    /// From the frame a trace was drawn in to the one that is seen now. Between two frames it is on its way.
    fn trace_matrix(&self, layer: &Layer, moment: Moment) -> Mat3 {
        let Some(trace) = layer.trace() else { return Mat3::IDENTITY };
        let at = |frame: f64| self.film_frame(layer, frame).map_or(Mat3::IDENTITY, |f| trace.pose(f));
        let (whole, part) = ((moment.frame + 1e-6).floor(), (moment.frame + 1e-6).fract());
        if part < 1e-5 {
            return at(whole);
        }
        let (Mat3([a, b, c]), Mat3([x, y, z])) = (at(whole), at(whole + 1.0));
        let row = |from: [f64; 3], to: [f64; 3]| {
            let mut out = from;
            out.iter_mut().zip(to).for_each(|(n, to)| *n += (to - *n) * part);
            out
        };
        Mat3([row(a, x), row(b, y), row(c, z)])
    }

    /// Which frame of the film it hangs on is seen. It counts past the ends of the clip too.
    fn film_frame(&self, trace: &Layer, frame: f64) -> Option<i64> {
        let comp = self.project().comp_of(Thing::Layer(trace.id))?;
        let film = comp.layer(trace.parent?)?;
        let LayerKind::Video { media } = film.kind else { return None };
        Some(self.project().media_item(media)?.frame_at(film.picture_time(frame, comp.fps))?.0)
    }

    /// Something tied to a trace lies as it says itself in the frame it was tied in.
    fn rest(&self, layer: LayerId, tied_at: Option<i64>) -> Mat3 {
        let trace = || self.project().layer(layer)?.trace()?.pose(tied_at?).inverse();
        trace().unwrap_or(Mat3::IDENTITY)
    }

    fn is_on_deep_film(&self, layer: LayerId) -> bool {
        let own = self.project().layer(layer).filter(|l| l.kind == LayerKind::Trace);
        own.and_then(|l| self.project().layer(l.parent?)).is_some_and(|film| film.is_in_space())
    }

    /// The layer, what it hangs on, and so on up. With each the frame the one before was tied to it in.
    fn with_parents(&self, layer: LayerId) -> impl Iterator<Item = (LayerId, Option<i64>)> {
        let above = |(id, _): &(LayerId, Option<i64>)| {
            let own = self.project().layer(*id)?;
            // The room that was filmed is as large as it is, however the film is laid in the comp.
            let is_room = own.kind == LayerKind::Survey;
            Some((own.parent.filter(|_| !is_room)?, own.tied_at))
        };
        std::iter::successors(Some((layer, None)), above).take(MAX_CHAIN + 1)
    }

    /// A layer in its own comp, and the moment there.
    fn at_home(&self, layer: LayerId, moment: Moment) -> Option<(&Comp, &Layer, Moment)> {
        let owner = Thing::Layer(layer);
        let comp = self.project().comp_of(owner)?;
        let frame = self.own_frame(owner, moment)?;
        Some((comp, comp.layer(layer)?, Moment { comp: comp.id, frame }))
    }
}
