//! Where a text stands when it becomes larger or smaller: it grows out from its middle for as long as the anchor is
//! there, and it does not move when it gets a box or loses it.

use crate::drawing::Middle;
use crate::places::follows;
use crate::{App, holding::Start};
use app_project::{Address, Edit, EditError, Eval, LayerId, LayerKind, Moment, Project, Thing, Value, schema};
use app_text::{Fonts, TextBox, TextValues, layout, text_values};
use app_time::Frame;
use std::sync::Arc;

/// So near is in the middle: what he writes for a size is whole, what a font makes of it is not.
const NEAR: f64 = 1.0;

/// What is to be seen of a layer when one of its values changes.
pub(crate) enum Stays {
    /// Nothing depends on this value.
    Free,
    /// It is the anchor: the layer is seen where it was.
    InPlace(Box<Start>),
    Text(TextPlace),
    /// It says where a shape is, and the anchor of the layer is in the middle of them all.
    Around(Middle),
}

impl Stays {
    pub fn of(app: &App, at: &Address) -> Self {
        let layer = match at.owner {
            Thing::Layer(layer) => layer,
            Thing::Item(shape) if Middle::depends_on(at.param.as_str()) => {
                let middle = app.store.project().holder(shape).and_then(|h| Middle::of(app, h));
                return middle.map_or(Self::Free, Self::Around);
            }
            _ => return Self::Free,
        };
        if matches!(at.param.as_str(), "anchor" | "anchor_z") {
            return app.start(layer, &[]).map_or(Self::Free, |start| Self::InPlace(Box::new(start)));
        }
        TextPlace::of(app, layer, at.param.as_str()).map_or(Self::Free, Self::Text)
    }
}

pub(crate) struct TextPlace {
    layer: LayerId,
    now: Moment,
    fonts: Arc<Fonts>,
}

/// A text as it is laid out: its values, and from where to where it goes.
struct Laid {
    values: TextValues,
    from: [f64; 2],
    to: [f64; 2],
}

impl Laid {
    fn at(&self, share: [f64; 2]) -> [f64; 2] {
        [0, 1].map(|i| self.from[i] + (self.to[i] - self.from[i]) * share[i])
    }

    fn is_in_box(&self) -> bool {
        self.values.paragraph.text_box != TextBox::Point
    }

    /// The spot that its words are lined up to, from the top left corner.
    fn lined_up_to(&self) -> [f64; 2] {
        use app_text::Align;
        let across = match self.values.paragraph.align {
            Align::Left | Align::Justify => 0.0,
            Align::Center => 0.5,
            Align::Right => 1.0,
        };
        let down = match self.values.paragraph.text_box {
            TextBox::Fixed { lift, .. } | TextBox::Shrink { lift, .. } => lift,
            _ => 0.0,
        };
        [across, down]
    }
}

impl TextPlace {
    fn of(app: &App, layer: LayerId, param: &str) -> Option<Self> {
        app.store.project().layer(layer).filter(|l| l.kind == LayerKind::Text)?;
        let is_of_text = schema::TEXT.iter().any(|s| s.key == param) || param.starts_with(schema::AXIS);
        // What he types keeps its middle by itself: see `App::end_typing`.
        let is_other = matches!(param, "text" | "text_color" | "text_stroke");
        (is_of_text && !is_other).then_some(Self { layer, now: app.now()?, fonts: Arc::clone(&app.fonts) })
    }

    fn laid(&self, project: &Project) -> Option<Laid> {
        let values = text_values(&Eval::new(project), &self.fonts, self.layer, self.now)?;
        let laid = layout(&values, &self.fonts, false);
        Some(Laid { values, from: [laid.left, 0.0], to: [laid.left + laid.size[0], laid.size[1]] })
    }

    /// Where the anchor is. `None` = it has keys or follows something, so it is not to be changed here.
    fn anchor(&self, project: &Project) -> Option<[f64; 2]> {
        let prop = project.prop(&Address::layer(self.layer, "anchor"))?;
        let is_free = !prop.is_animated() && !follows(prop) && prop.drivers.is_empty() && prop.expression.is_none();
        prop.base.pair().filter(|_| is_free)
    }

    /// Does `make`, which changes the value `at`, and puts the anchor where it belongs after that.
    pub fn keep(
        &self,
        e: &mut Edit<'_>,
        at: &Address,
        make: impl FnOnce(&mut Edit<'_>) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        let before = self.anchor(e.project()).zip(self.laid(e.project()));
        make(e)?;
        let Some((anchor, was)) = before else { return Ok(()) };
        // With keys it is a movement: the text grows from where he has put the anchor.
        let is_moving = e.project().prop(at).is_none_or(|p| p.is_animated());
        let Some(mut now) = self.laid(e.project()).filter(|_| !is_moving) else { return Ok(()) };
        let to = if was.is_in_box() == now.is_in_box() {
            [0, 1].map(|i| {
                let middle = |laid: &Laid| laid.at([0.5; 2])[i];
                let is_there = (anchor[i] - middle(&was)).abs() <= NEAR;
                if is_there { anchor[i] - middle(&was) + middle(&now) } else { anchor[i] }
            })
        } else {
            if now.is_in_box() {
                self.put_box_around(e, &was)?;
                now = self.laid(e.project()).ok_or(EditError::Missing("the text"))?;
            }
            let share = [0, 1].map(|i| was.lined_up_to()[i].max(now.lined_up_to()[i]));
            let (old, new) = (was.at(share), now.at(share));
            [0, 1].map(|i| anchor[i] + new[i] - old[i])
        };
        if to == anchor {
            return Ok(());
        }
        e.change_value(&Address::layer(self.layer, "anchor"), Frame(0), &Value::Pair(to), false)
    }

    /// A box as large as the text is, so that no line breaks anew.
    fn put_box_around(&self, e: &mut Edit<'_>, was: &Laid) -> Result<(), EditError> {
        // A little to spare: a line that is as wide as its box to the last bit may not fit.
        let size = [was.to[0] - was.from[0] + 0.5, was.to[1] - was.from[1]];
        for (param, size) in ["box_width", "box_height"].into_iter().zip(size) {
            let at = Address::layer(self.layer, param);
            let is_free = e.project().prop(&at).is_some_and(|p| !p.is_animated() && p.drivers.is_empty());
            if is_free && size > 1.0 {
                e.change_value(&at, Frame(0), &Value::Number(size), false)?;
            }
        }
        Ok(())
    }
}
