//! The camera and the empties of a scene as layers, so what he adds in the comp stands in the scene.

use crate::tracks::{CameraPose, PER_UNIT, SceneSpace, Tracks};
use app_geom::Point;
use app_geom::space::{FILM_WIDTH, Space};
use app_project::schema::IN_SPACE;
use app_project::{
    Address, Edit, EditError, Eval, LARGEST_BLUR, Layer, LayerId, LayerKind, MediaItem, Moment, Name, Project, Prop,
    Span, Thing, Value,
};
use app_time::Frame;

/// A value for each frame of the comp the scene is shown in, in the order `Among::frames` has.
type OverTime = (&'static str, Vec<Value>);

/// The layer that shows the scene, and which frame of the scene each of its frames shows.
struct Among {
    layer: LayerId,
    span: Span,
    frames: Vec<usize>,
    space: SceneSpace,
    shown: Shown,
}

/// How the picture of the scene lies in the comp.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shown {
    /// As a part of the comp's width.
    wide: f64,
    /// It fills the middle, as large all the time and neither turned nor pulled. Our camera looks straight ahead: only
    /// such a picture it can match.
    is_plain: bool,
}

impl Shown {
    fn of(project: &Project, layer: &Layer, item: &MediaItem) -> Option<Self> {
        let comp = project.comp_of(Thing::Layer(layer.id))?;
        let size = comp.size.map(f64::from);
        let one = |frame: Frame| {
            let matrix = Eval::new(project).layer_matrix(layer.id, Moment::new(comp.id, frame));
            matrix.corners(item.facts.size.map(f64::from))
        };
        let ([a, b, c, d], last) = (one(layer.span.start), one(Frame(layer.span.end.0 - 1)));
        let near = |p: Point, q: Point| p.iter().zip(q).all(|(p, q)| (p - q).abs() < 0.5);
        let (wide, high) =
            ([b[0] - a[0], 0.0], [0.0, (b[0] - a[0]) * f64::from(item.facts.size[1]) / f64::from(item.facts.size[0])]);
        let is_level = [(b, wide), (d, high), (c, [wide[0], high[1]])]
            .iter()
            .all(|(p, by)| near(*p, [a[0] + by[0], a[1] + by[1]]));
        let is_middle = near([a[0] + c[0], a[1] + c[1]], size);
        let is_still = [a, b, c, d].into_iter().zip(last).all(|(p, q)| near(p, q));
        let wide = (b[0] - a[0]).hypot(b[1] - a[1]) / size[0];
        Some(Self { wide, is_plain: is_level && is_middle && is_still })
    }
}

impl Tracks {
    /// Puts a camera and an empty for each of the scene's own right over the layer that shows the scene, as long as it
    /// and in time with it. A value that moves gets a key on each frame. The camera comes first, unless it has no
    /// perspective: ours always has.
    pub fn add_layers(&self, edit: &mut Edit<'_>, shown: LayerId) -> Result<Vec<LayerId>, EditError> {
        let among = Among::of(edit, shown)?;
        let mut made = Vec::new();
        for (name, places) in self.empties(among.space) {
            let id = among.add(edit, LayerKind::Empty, standing(&among.each(&places)))?;
            // He wrote it there.
            edit.rename(Thing::Layer(id), name)?;
            made.push(id);
        }
        let camera = among.each(&self.camera(among.space, among.shown.wide));
        if !camera.iter().any(|c| c.is_flat) {
            made.insert(0, among.add(edit, LayerKind::Camera, filming(&camera, among.space))?);
        }
        Ok(made)
    }

    /// The layers can lie exactly on the picture of this layer.
    pub fn fits(&self, project: &Project, shown: LayerId) -> bool {
        let layer = project.layer(shown);
        let item = layer.and_then(|l| project.media_item(l.kind.media()?));
        let place = layer.zip(item).and_then(|(layer, item)| Shown::of(project, layer, item));
        place.is_some_and(|p| p.is_plain) && !self.is_shifted()
    }
}

impl Among {
    fn of(edit: &Edit<'_>, shown: LayerId) -> Result<Self, EditError> {
        let project = edit.project();
        let layer = project.layer(shown).ok_or(EditError::Missing("the layer"))?;
        let comp = project.comp_of(Thing::Layer(shown)).ok_or(EditError::Missing("the comp"))?;
        let LayerKind::Video { media } = layer.kind else { return Err(EditError::Missing("the scene")) };
        let item = project.media_item(media).ok_or(EditError::Missing("the scene"))?;
        let at = |frame: i64| item.frame_at(layer.picture_time(frame as f64, comp.fps)).map_or(0, |f| f.0);
        let frames = (layer.span.start.0..layer.span.end.0).map(|f| usize::try_from(at(f)).unwrap_or(0));
        let space = SceneSpace { size: comp.size.map(f64::from), per_unit: PER_UNIT };
        let place = Shown::of(project, layer, item).ok_or(EditError::Missing("the scene"))?;
        Ok(Self { shown: place, layer: shown, span: layer.span, frames: frames.collect(), space })
    }

    fn each<T: Copy>(&self, all: &[T]) -> Vec<T> {
        self.frames.iter().filter_map(|f| all.get(*f).or(all.last()).copied()).collect()
    }

    fn add(&self, edit: &mut Edit<'_>, kind: LayerKind, values: Vec<OverTime>) -> Result<LayerId, EditError> {
        let below = edit.project().layer(self.layer).ok_or(EditError::Missing("the layer"))?.track;
        let comp = edit.project().comp_of(Thing::Layer(self.layer)).ok_or(EditError::Missing("the comp"))?;
        let (home, name) = (comp.id, Name::next(kind.code(), comp.layers().map(|l| &l.name)));
        let track = edit.add_track(home, Some(below))?;
        let id = edit.add_layer(home, track, self.span, kind, name)?;
        for (param, values) in values {
            self.set(edit, &Address::layer(id, param), values)?;
        }
        Ok(id)
    }

    fn set(&self, edit: &mut Edit<'_>, at: &Address, values: Vec<Value>) -> Result<(), EditError> {
        let Some(first) = values.first().cloned() else { return Ok(()) };
        let mut prop = Prop::fixed(first.clone());
        if values.iter().any(|v| is_other(v, &first)) {
            for (frame, value) in (self.span.start.0..).zip(values) {
                prop.set_key(Frame(frame), value, edit.new_id());
            }
        }
        *edit.prop(at)? = prop;
        Ok(())
    }
}

/// More than what is lost in counting.
fn is_other(a: &Value, b: &Value) -> bool {
    a.kind() != b.kind() || a.numbers().iter().zip(b.numbers().iter()).any(|(a, b)| (a - b).abs() > 1e-4)
}

fn over_time<T>(all: &[T], value: impl Fn(&T) -> Value) -> Vec<Value> {
    all.iter().map(value).collect()
}

fn standing(places: &[Space]) -> Vec<OverTime> {
    let mut turn = [0.0; 3];
    let one = |place: &Space| {
        let parts = place.parts([0.0; 3], turn);
        turn = parts.turn;
        parts
    };
    let all: Vec<_> = places.iter().map(one).collect();
    vec![
        (IN_SPACE, over_time(places.get(..1).unwrap_or_default(), |_| Value::Bool(true))),
        ("position", over_time(&all, |p| Value::Pair([p.position[0], p.position[1]]))),
        ("position_z", over_time(&all, |p| Value::Number(p.position[2]))),
        ("rotation_x", over_time(&all, |p| Value::Number(p.turn[0]))),
        ("rotation_y", over_time(&all, |p| Value::Number(p.turn[1]))),
        ("rotation", over_time(&all, |p| Value::Number(p.turn[2]))),
        ("scale", over_time(&all, |p| Value::Pair([p.scale[0] * 100.0, p.scale[1] * 100.0]))),
        ("scale_z", over_time(&all, |p| Value::Number(p.scale[2] * 100.0))),
    ]
}

fn filming(camera: &[CameraPose], space: SceneSpace) -> Vec<OverTime> {
    let places: Vec<_> = camera.iter().map(|c| c.place).collect();
    let mut values = standing(&places);
    // A camera always stands in space, and has no size.
    values.retain(|(param, _)| *param != IN_SPACE && !param.starts_with("scale"));
    // As short and as long as ours can be.
    values.push(("focal", over_time(camera, |c| Value::Number(c.focal.clamp(1.0, 2000.0)))));
    if camera.iter().all(|c| c.focus.is_some()) {
        values.push(("dof", vec![Value::Bool(true)]));
        values.push(("focus", over_time(camera, |c| Value::Number(c.focus.unwrap_or(1.0).max(1.0)))));
        values.push(("dof_amount", over_time(camera, |c| Value::Number(blur(c, space)))));
    }
    values
}

/// How much the lens blurs what is endlessly far away, in % of the largest blur we have. One unit there is a metre.
fn blur(camera: &CameraPose, space: SceneSpace) -> f64 {
    let ([width, height], focal) = (space.size, camera.focal);
    let sharp = camera.focus.unwrap_or(f64::INFINITY) / space.per_unit * 1000.0;
    let across = focal * focal / (camera.f_stop.max(0.01) * (sharp - focal).max(1.0));
    let radius = across / 2.0 / FILM_WIDTH * width;
    (radius / (height * LARGEST_BLUR) * 100.0).clamp(0.0, 100.0)
}
