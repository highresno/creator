//! New text, and what moves its letters.

use crate::add_cmds::new_layer;
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason, ViewRequest};
use app_project::content::Font;
use app_project::schema::AXIS;
use app_project::{Address, Edit, EditError, Eval, Family, ItemId, LayerId, LayerKind, Moment, Thing, Value};
use app_text::{Fonts, add_change, does_change, layout, text_values};
use app_time::Frame;
use std::sync::Arc;

/// The command, and what the animator changes (`app_text::changes`, or an axis).
const ANIMATE: [(&str, &str); 12] = [
    ("text.animate_pos", "position"),
    ("text.animate_scale", "scale"),
    ("text.animate_rot", "rotation"),
    ("text.animate_skew", "skew"),
    ("text.animate_op", "opacity"),
    ("text.animate_blur", "blur"),
    ("text.animate_clip", "clip_to_box"),
    ("text.animate_fill", "fill_color"),
    ("text.animate_stroke", "stroke_width"),
    ("text.animate_strokec", "stroke_color"),
    ("text.animate_track", "tracking"),
    ("text.animate_line", "line_height"),
];

pub fn commands() -> Vec<Command> {
    let animate = |(id, what): (&'static str, &'static str), need: fn(&App) -> Result<(), Reason>| {
        Command::new(id, Need::Check(need), ActsOn::AllSelected, move |app| animate(app, what))
    };
    let mut out = vec![
        // It only asks for the file. `App::take_font` then gives the font to all the picked texts.
        Command::new("text.load_font", Need::Always, ActsOn::NotLayers, |app| {
            app.ask_for_font();
            Ok(())
        }),
        Command::new("text.new", Need::Always, ActsOn::NotLayers, new_text),
        Command::new("text.edit", Need::Check(active_text), ActsOn::One("he types in one text at a time"), |app| {
            app.requests.push(ViewRequest::EditText);
            Ok(())
        }),
        animate(("text.animate_ax_wght", "axis_wght"), |app| has_axis(app, "axis_wght")),
        animate(("text.animate_ax_wdth", "axis_wdth"), |app| has_axis(app, "axis_wdth")),
        animate(("text.animate_ax_slnt", "axis_slnt"), |app| has_axis(app, "axis_slnt")),
    ];
    out.extend(ANIMATE.map(|command| animate(command, some_text)));
    out
}

/// The targets the letters of which can change this way.
fn texts(app: &App, what: &str) -> Vec<LayerId> {
    let project = app.store.project();
    let fits = |layer: &LayerId| {
        let is_text = project.layer(*layer).is_some_and(|l| l.kind == LayerKind::Text);
        let tag = what.strip_prefix(AXIS);
        is_text && tag.is_none_or(|tag| project.font_of(Thing::Layer(*layer)).is_some_and(|f| f.axis(tag).is_some()))
    };
    app.targets().into_iter().filter(fits).collect()
}

fn some_text(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!texts(app, "").is_empty(), "no_text_layer")
}

fn has_axis(app: &App, axis: &str) -> Result<(), Reason> {
    some_text(app)?;
    when(!texts(app, axis).is_empty(), "not_in_this_font")
}

fn active_text(app: &App) -> Result<(), Reason> {
    some_text(app)?;
    when(app.session.active.is_some_and(|a| texts(app, "").contains(&a)), "no_text_layer")
}

/// In the middle of the comp, a tenth of its height, ready to type in.
fn new_text(app: &mut App) -> Result<(), EditError> {
    let fonts = app.fonts.clone();
    // As the last one he made, unless its font is not on this computer.
    let font = app.shelf.text_font.clone().filter(|f| !fonts.is_missing(f)).map(Arc::new);
    let color = app.shelf.text_color;
    new_layer(app, &LayerKind::Text, |e, layer| place_text(e, layer, &fonts, (font, color)))?;
    app.requests.push(ViewRequest::EditText);
    Ok(())
}

fn place_text(
    e: &mut Edit<'_>,
    layer: LayerId,
    fonts: &Fonts,
    (font, color): (Option<Arc<Font>>, Option<[f64; 4]>),
) -> Result<(), EditError> {
    let owner = Thing::Layer(layer);
    let comp = e.project().comp_of(owner).cloned().ok_or(EditError::Missing("the comp"))?;
    let [width, height] = comp.size.map(f64::from);
    let frame = Frame(0);
    let font = font.or_else(|| e.project().font_of(owner).cloned()).ok_or(EditError::Missing("the font"))?;
    let mut set = |param: &str, value: Value| e.change_value(&Address::new(owner, param), frame, &value, false);
    set("font_size", Value::Number((height * 0.1).round().max(8.0)))?;
    if let Some(color) = color {
        set("text_color", Value::Color(color))?;
    }
    // Also when it is the same font again: its axes follow the size, as when he picks one.
    set("font", Value::Font(font))?;
    set("align", Value::Choice("center".into()))?;
    set("position", Value::Pair([width / 2.0, height / 2.0]))?;
    let values = text_values(&Eval::new(e.project()), fonts, layer, Moment::new(comp.id, frame));
    let tall = values.map_or(0.0, |v| layout(&v, fonts, false).size[1]);
    // Text without a box is counted from the line it is aligned to, so its middle is at 0.
    e.change_value(&Address::new(owner, "anchor"), frame, &Value::Pair([0.0, tall / 2.0]), false)
}

/// On the picked animators of each text that do not change this yet, else on a new one, which is then the picked one.
fn animate(app: &mut App, what: &str) -> Result<(), EditError> {
    let (texts, frame) = (texts(app, what), app.session.frame);
    let picked: Vec<_> = app.target_parts(Family::Animator).into_iter().filter(|a| !does_change(a, what)).collect();
    let picked: Vec<_> = picked.into_iter().map(|a| a.id).collect();
    let animators = app.store.edit("text.animate", app.place(), |e| {
        let mut used = Vec::new();
        for layer in texts {
            let is_here = |id: &ItemId| e.project().holder(*id) == Some(Thing::Layer(layer));
            let here: Vec<_> = picked.iter().copied().filter(is_here).map(Some).collect();
            for animator in if here.is_empty() { vec![None] } else { here } {
                used.push(add_change(e, layer, animator, what, frame)?);
            }
        }
        Ok(used)
    })?;
    let gone: Vec<_> = app.target_parts(Family::Animator).into_iter().map(|a| a.id).collect();
    app.session.parts.retain(|id| !gone.contains(id));
    app.session.parts.extend(animators);
    Ok(())
}
