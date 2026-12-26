//! The edge of cinema bars, and the line and the centre of a vignette, which he drags in the picture.

use super::flare::LampDrag;
use super::{LINE_REACH, POINT_REACH, Pointer};
use crate::App;
use app_geom::{Mat3, Point, from_line};
use app_project::schema::{CINE_BARS, VIGNETTE};
use app_project::{Address, CineBars, EditError, Family, Item, ItemId, Layer, Thing, Value, Vignette};

/// What the viewer draws over it, in the comp.
#[derive(Debug, Clone, PartialEq)]
pub struct FramingView {
    pub lines: Vec<Vec<Point>>,
    pub are_closed: bool,
    pub centre: Option<Point>,
}

/// The effect that is picked, and what it is now.
struct Shown {
    effect: ItemId,
    form: Form,
}

#[derive(Clone, Copy)]
enum Form {
    Bars { bars: CineBars, amount: f64 },
    Vignette { form: Vignette, midpoint: f64, middle: Point, centre: Point, to_comp: Mat3 },
}

impl Shown {
    fn at(&self, param: &str) -> Address {
        Address::new(Thing::Item(self.effect), param)
    }

    fn view(&self) -> FramingView {
        match &self.form {
            Form::Bars { bars, .. } => {
                FramingView { lines: bars.edges().map(Vec::from).into(), are_closed: false, centre: None }
            }
            Form::Vignette { form, centre: [x, y], to_comp, .. } => {
                let line = form.line().map(|[a, b]| to_comp.point([x + a, y + b])).collect();
                FramingView { lines: vec![line], are_closed: true, centre: Some(to_comp.point([*x, *y])) }
            }
        }
    }
}

impl App {
    /// The light of a flare, the edge of the bars or a vignette is here: they are nearer than the frame around the layer.
    pub fn is_on_effect(&self, pointer: &Pointer) -> bool {
        self.lamp_press(pointer).is_some() || self.centre_press(pointer).is_some() || self.edge_press(pointer).is_some()
    }

    fn shown_framing(&self) -> Option<Shown> {
        let layer = self.layer_with_handles()?;
        let is_picked = |i: &&Item| {
            [CINE_BARS, VIGNETTE].contains(&i.kind.as_str()) && i.enabled && self.session.parts.contains(&i.id)
        };
        let item = layer.items.of(Family::Effect).iter().find(is_picked)?;
        let form =
            if item.kind.as_str() == VIGNETTE { self.vignette_on(layer, item) } else { self.bars_on(layer, item) };
        Some(Shown { effect: item.id, form: form? })
    }

    fn bars_on(&self, layer: &Layer, item: &Item) -> Option<Form> {
        let eval = self.eval();
        let values = eval.values(Thing::Item(item.id), self.now()?);
        let comp = self.store.project().comp_of(Thing::Layer(layer.id))?.size.map(f64::from);
        let amount = values.share("bars_amount");
        let bars = CineBars::new(comp, &values.choice("bars_format"), values.number("bars_ratio"), amount)?;
        Some(Form::Bars { bars, amount })
    }

    fn vignette_on(&self, layer: &Layer, item: &Item) -> Option<Form> {
        let (eval, now) = (self.eval(), self.now()?);
        let ([left, top, right, bottom], to_comp) = eval.effect_area(layer, now)?;
        let values = eval.values(Thing::Item(item.id), now);
        let midpoint = values.share("vignette_midpoint");
        let (round, soft) = (values.share("vignette_roundness"), values.share("vignette_feather"));
        let form = Vignette::new([right - left, bottom - top], midpoint, round, soft);
        let middle @ [mx, my] = [f64::midpoint(left, right), f64::midpoint(top, bottom)];
        let [x, y] = values.pair("center");
        Some(Form::Vignette { form, midpoint, middle, centre: [mx + x, my + y], to_comp })
    }

    pub fn framing_view(&self) -> Option<FramingView> {
        let view = self.shown_framing()?.view();
        view.lines.iter().flatten().flatten().all(|n| n.is_finite()).then_some(view)
    }

    /// The centre is nearer than the line.
    pub(super) fn centre_press(&self, pointer: &Pointer) -> Option<LampDrag> {
        let shown = self.shown_framing()?;
        let Form::Vignette { middle, centre, to_comp, .. } = shown.form else { return None };
        let is_near = pointer.is_near(to_comp.point(centre), POINT_REACH);
        is_near.then(|| LampDrag::new(shown.at("center"), &to_comp, centre, middle)).flatten()
    }

    pub(super) fn edge_press(&self, pointer: &Pointer) -> Option<EdgeDrag> {
        let shown = self.shown_framing()?;
        let FramingView { lines, are_closed, .. } = shown.view();
        let is_near = |a: &Point, b: &Point| from_line(pointer.at, *a, *b) <= LINE_REACH * pointer.pixel;
        let is_on = |line: &Vec<Point>| {
            let last = line.last().zip(line.first()).filter(|_| are_closed);
            line.windows(2).any(|ends| matches!(ends, [a, b] if is_near(a, b)))
                || last.is_some_and(|(a, b)| is_near(a, b))
        };
        lines.iter().any(is_on).then(|| EdgeDrag(Box::new(shown)))
    }
}

/// An edge of the bars or the line of a vignette, from how it was when he took hold of it.
pub(super) struct EdgeDrag(Box<Shown>);

impl EdgeDrag {
    pub fn moved(&self, app: &mut App, from: &Pointer, to: &Pointer) -> Result<(), EditError> {
        let Self(shown) = self;
        match &shown.form {
            Form::Bars { bars, amount } => {
                let side = usize::from(bars.is_over);
                let ([was, now], long) = ([from, to].map(|p| p.at[side]), bars.comp[side]);
                // Both go in and out together, whichever he has taken.
                let by = if was < long / 2.0 { now - was } else { was - now };
                let ratio = (bars.ratio_for(bars.size + by, *amount) * 100.0).round() / 100.0;
                let (frame, keys) = (app.session.frame, app.session.auto_key);
                app.drag_same(&shown.at("bars_ratio"), move |e, at| {
                    e.change_value(&Address::new(at.owner, "bars_format"), frame, &Value::choice("own"), keys)?;
                    e.change_value(at, frame, &Value::Number(ratio), keys)
                })
            }
            Form::Vignette { form, midpoint, centre: [x, y], to_comp, .. } => {
                let Some(to_layer) = to_comp.inverse() else { return Ok(()) };
                let [was, now] = [from, to].map(|p| to_layer.point(p.at)).map(|[a, b]| [a - x, b - y]);
                let new = ((midpoint + form.midpoint_by(was, now)) * 100.0).round().clamp(0.0, 100.0);
                if !new.is_finite() {
                    return Ok(());
                }
                app.drag_value(&shown.at("vignette_midpoint"), |_| Value::Number(new))
            }
        }
    }
}
