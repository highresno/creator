//! The anchor of a vector layer stays in the middle of what is drawn in it for as long as it is there: until he moves it
//! himself, or something of it moves over time.

use crate::App;
use crate::holding::Start;
use crate::places::TOLERANCE;
use app_geom::Point;
use app_path::vector_picture;
use app_project::{Address, Edit, EditError, Eval, Family, ItemId, LayerId, LayerKind, Moment, Project, Prop, Thing};
use std::collections::BTreeSet;

/// So near is in the middle: the box around curves is not exact.
const NEAR: f64 = 1.0;
/// What says where a shape is and how large.
const FORM: [&str; 5] = ["path", "size", "position", "scale", "rotation"];
const PLACE: [&str; 9] =
    ["anchor", "position", "scale", "rotation", "anchor_z", "position_z", "scale_z", "rotation_x", "rotation_y"];

/// A layer whose anchor is in the middle of its shapes, before they change.
pub(crate) struct Middle {
    layer: LayerId,
    start: Box<Start>,
    now: Moment,
    /// There is one shape and the anchor is on its own middle, which for a star is not that of the box around it.
    is_on_shape: bool,
}

impl Middle {
    /// `None` = the anchor is his, or `holder` has none.
    pub fn of(app: &App, holder: Thing) -> Option<Self> {
        let Thing::Layer(layer) = holder else { return None };
        app.store.project().layer(layer).filter(|l| l.kind == LayerKind::Vector)?;
        let (start, project) = (Box::new(app.start(layer, &[])?), app.store.project());
        let is_on = |[x, y]: Point| (x - start.anchor()[0]).hypot(y - start.anchor()[1]) <= NEAR;
        let is_on_shape = only_shape(project, layer).is_some_and(is_on);
        let is_there = is_on_shape || app.off_center_of([layer]).iter().all(|(_, [x, y])| x.hypot(*y) <= NEAR);
        (is_there && is_still(project, layer)).then_some(())?;
        Some(Self { layer, start, now: app.now()?, is_on_shape })
    }

    /// The same for all the layers these shapes are on.
    pub fn of_shapes(app: &App, shapes: &[ItemId]) -> Vec<Self> {
        let holders: BTreeSet<_> = shapes.iter().filter_map(|s| app.store.project().holder(*s)).collect();
        holders.into_iter().filter_map(|h| Self::of(app, h)).collect()
    }

    /// Is this what says where a shape is?
    pub fn depends_on(param: &str) -> bool {
        FORM.contains(&param)
    }

    /// The shapes have changed: the anchor goes to where their middle is now, and nothing is seen of it.
    pub fn keep(&self, e: &mut Edit<'_>) -> Result<(), EditError> {
        // One of them has just got its first key.
        if !is_still(e.project(), self.layer) {
            return Ok(());
        }
        let around_all = |project: &Project| {
            let picture = vector_picture(&Eval::new(project), Thing::Layer(self.layer), self.now, TOLERANCE);
            picture.bounds().map(|b| [b.center().x, b.center().y])
        };
        let on_shape = only_shape(e.project(), self.layer).filter(|_| self.is_on_shape);
        let Some(middle) = on_shape.or_else(|| around_all(e.project())) else { return Ok(()) };
        self.start.anchor_to(e, middle)
    }
}

/// Where the shape is, when there is only one.
fn only_shape(project: &Project, layer: LayerId) -> Option<Point> {
    let [shape] = project.items(Thing::Layer(layer))?.of(Family::Shape) else { return None };
    project.prop(&Address::new(Thing::Item(shape.id), "position"))?.base.pair()
}

/// Nothing that says where the layer or its shapes are changes over time or follows something else.
fn is_still(project: &Project, layer: LayerId) -> bool {
    let is_plain = |p: &Prop| !p.is_animated() && p.drivers.is_empty() && p.expression.is_none();
    let all_plain =
        |of: Thing, params: &[&str]| params.iter().all(|p| project.prop(&Address::new(of, p)).is_none_or(is_plain));
    let shapes = project.items(Thing::Layer(layer)).map_or(&[][..], |items| items.of(Family::Shape));
    all_plain(Thing::Layer(layer), &PLACE) && shapes.iter().all(|s| all_plain(Thing::Item(s.id), &FORM))
}
