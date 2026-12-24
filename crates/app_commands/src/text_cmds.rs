//! New text, and what moves its letters.

use crate::add_cmds::new_layer;
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason};
use app_geom::Point;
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
            let layer = app.session.active.ok_or(EditError::Missing("the text"))?;
            app.begin_typing(layer, None, None)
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

fn new_text(app: &mut App) -> Result<(), EditError> {
    make_text(app, NewText::Middle)
}

/// Where a new text stands.
#[derive(Debug, Clone, Copy)]
pub(crate) enum NewText {
    /// In the middle of the comp.
    Middle,
    /// Begins here, with the middle of its height at this spot.
    At(Point),
    /// In a box with this corner at the top left.
    Box { corner: Point, size: Point },
}

/// A new text a tenth as high as the comp, ready to type in.
pub(crate) fn make_text(app: &mut App, new: NewText) -> Result<(), EditError> {
    app.end_typing()?;
    let (before, fonts) = (app.store.steps(), app.fonts.clone());
    // As the last one he made, unless its font is not on this computer.
    let font = app.shelf.text_font.clone().filter(|f| !fonts.is_missing(f)).map(Arc::new);
    let color = app.shelf.text_color;
    new_layer(app, &LayerKind::Text, |e, layer| place_text(e, layer, &fonts, (font, color), new))?;
    match app.session.active {
        Some(layer) => app.begin_typing(layer, None, Some(before)),
        None => Ok(()),
    }
}

fn place_text(
    e: &mut Edit<'_>,
    layer: LayerId,
    fonts: &Fonts,
    (font, color): (Option<Arc<Font>>, Option<[f64; 4]>),
    new: NewText,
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
    let (align, position) = match new {
        NewText::Middle => ("center", [width / 2.0, height / 2.0]),
        NewText::At(at) => ("left", at),
        NewText::Box { corner: [x, y], size: [wide, high] } => {
            set("box", Value::Choice("auto".into()))?;
            set("box_width", Value::Number(wide.round()))?;
            set("box_height", Value::Number(high.round()))?;
            ("left", [x + wide.round() / 2.0, y])
        }
    };
    set("align", Value::Choice(align.into()))?;
    let values = text_values(&Eval::new(e.project()), fonts, layer, Moment::new(comp.id, frame));
    let tall = values.map_or(0.0, |v| layout(&v, fonts, false).size[1]);
    // Text without a box is counted from the line it is aligned to, a box from its corner.
    let (anchor, position) = match new {
        NewText::Middle | NewText::At(_) => ([0.0, tall / 2.0], position),
        NewText::Box { size: [wide, _], .. } => {
            ([wide.round() / 2.0, tall / 2.0], [position[0], position[1] + tall / 2.0])
        }
    };
    let mut set = |param: &str, value: Value| e.change_value(&Address::new(owner, param), frame, &value, false);
    set("position", Value::Pair(position))?;
    set("anchor", Value::Pair(anchor))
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
