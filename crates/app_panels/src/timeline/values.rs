//! The rows of values under a track: on the left the value with its field, on the right its keyframes.

use super::clips::{Lit, draw_key};
use super::curves;
use super::names::colored;
use super::parts;
use super::rows::{Holds, on_track};
use super::run_rows;
use super::sight::{Clip, Sight};
use super::time_row;
use super::volume;
use super::waves::{self, Look};
use super::ways::Ways;
use app_commands::run_rows::is_worked_out;
use app_commands::value_rows::{RowGroup, ValueRow, has_speaker, is_volume};
use app_commands::value_search::group_code;
use app_commands::{DrawnKind, OnTime};
use app_project::schema::{Control, GRAPH_EFFECT, Unit};
use app_project::{Address, Family, KeyId, Thing};
use app_time::Frame;
use app_ui_kit::buttons::{Button, tip};
use app_ui_kit::fields::{Columns, Field, code, control, stopwatch};
use app_ui_kit::icons::{icon, of_item, of_part};
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::paint::{bottom_line, diamond, hairline, text_in, width};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Color32, Desk, Rect, Sense, Ui, keys, pos2, rename, rows as fields, vec2};
use std::collections::BTreeSet;

/// The menu of a row: which one it is about stands beside it.
pub fn menu_id() -> app_ui_kit::Id {
    app_ui_kit::Id::unique("value_row_menu")
}

/// Where on the row the menu was asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum On {
    /// On a keyframe, which is picked.
    Key,
    /// Between two keyframes, which are picked.
    Way,
    Line(Frame),
    Row,
}

type About = (app_project::LayerId, ValueRow, On);

pub fn open_menu(ui: &Ui, layer: app_project::LayerId, row: ValueRow, on: On, at: app_ui_kit::Pos2) {
    ui.ctx().data_mut(|d| d.insert_temp::<About>(menu_id(), (layer, row, on)));
    menu::open(ui.ctx(), menu_id(), at, tokens::MENU_MIN_WIDTH);
}

pub fn name(ui: &mut Ui, desk: &mut Desk, sight: &Sight, clip: &Clip, row: &ValueRow, rect: Rect) {
    let id = ui.scope_id().with(("values", clip.layer.id, format!("{row:?}")));
    let response = ui.interact(rect, id, Sense::click_and_drag());
    if let Some(at) = keys::menu_wanted(&response) {
        open_menu(ui, clip.layer.id, row.clone(), On::Row, at);
    }
    if response.clicked() && !clip.locked {
        make_active(desk, clip);
    }
    match row {
        ValueRow::Group { group, open } => {
            head(ui, desk, sight, clip, (*group, *open), rect, &response);
            if let (RowGroup::Part(item), false) = (group, clip.locked) {
                parts::grab(desk, &clip.layer, *item, &sight.rows, &response);
            }
        }
        ValueRow::Time => {
            let end = time_row::name(ui, desk, clip, rect, response.hovered());
            let mut parts = of_layer(desk, sight, clip);
            parts.push((None, app_labels::text("command.speed.show").to_owned()));
            let line = rect.with_max_y(rect.top() + tokens::SUB_ROW);
            let room = line.with_min_x(line.left() + tokens::SPACE_2).with_max_x(end - tokens::SPACE_2);
            let color = if response.hovered() { tokens::TEXT } else { tokens::TEXT_MUTED };
            names(ui, desk, &parts, room, color);
            if response.hovered() && !menu::any_open(ui.ctx()) {
                desk.app.session.pointed.time = Some((clip.layer.id, OnTime::Field));
            }
        }
        ValueRow::Value { at, group, inside } => {
            let pulled_to = desk.pulling && ui.rect_contains_pointer(rect);
            if pulled_to || response.hovered() && !menu::any_open(ui.ctx()) {
                desk.app.session.pointed.value = Some(at.clone());
                desk.app.session.pointed.component = None;
                desk.app.session.pointed.line = volume::beside(&desk.app, at, rect);
            }
            volume::numbers(ui, desk, clip, at, rect);
            // In a high row it stands at the top.
            let line = rect.with_max_y(rect.top() + tokens::SUB_ROW);
            value(ui, desk, sight, clip, (at, *group, *inside), line, response.hovered());
        }
    }
}

/// What is picked stays picked when this is one of them.
pub fn make_active(desk: &mut Desk, clip: &Clip) {
    if clip.picked {
        desk.app.session.active = Some(clip.layer.id);
    } else {
        desk.app.pick_one(Some(clip.layer.id), false);
    }
}

/// Names after each other with a dot between them, each to be renamed on its own. Where there is too little room the
/// first is cut: the last says which value it is. Gives where they end.
fn names(ui: &mut Ui, desk: &mut Desk, parts: &[(Option<Thing>, String)], room: Rect, color: Color32) -> f32 {
    let dot = " \u{b7} ";
    let rest: f32 = parts
        .iter()
        .skip(1)
        .map(|(_, words)| width(ui.painter(), dot, Type::Small) + width(ui.painter(), words, Type::Small))
        .sum();
    let mut left = room.left();
    for (i, (thing, words)) in parts.iter().enumerate() {
        if i > 0 {
            text_in(ui.painter(), room.with_min_x(left), Align2::LEFT_CENTER, dot, Type::Small, color);
            left += width(ui.painter(), dot, Type::Small);
        }
        let end = if i == 0 { (room.right() - rest).max(left + tokens::RENAME_LEAST) } else { room.right() };
        let place = room.with_min_x(left.min(room.right())).with_max_x(end.min(room.right()));
        match thing {
            Some(thing) => rename::name(ui, desk, *thing, place, Type::Small, color),
            None => _ = text_in(ui.painter(), place, Align2::LEFT_CENTER, words, Type::Small, color),
        }
        left += width(ui.painter(), words, Type::Small).min(place.width());
    }
    left.min(room.right())
}

/// The layer's own name comes first where several stand on one track, and none of them has a row.
fn of_layer(desk: &Desk, sight: &Sight, clip: &Clip) -> Vec<(Option<Thing>, String)> {
    let number = sight.comp.tracks.iter().position(|t| t.id == clip.layer.track);
    let row = number.and_then(|n| sight.rows.of_layer(n, clip.layer.id));
    let has_row = row.is_some_and(|r| matches!(r.holds, Holds::Layer { .. }));
    let several = !has_row && on_track(&desk.app, &sight.comp, clip.layer.track).len() > 1;
    let thing = Thing::Layer(clip.layer.id);
    several.then(|| (Some(thing), app_labels::thing(desk.app.store.project(), thing))).into_iter().collect()
}

fn of_group(desk: &Desk, clip: &Clip, group: RowGroup) -> (Option<Thing>, String) {
    match group {
        RowGroup::Part(item) => {
            let thing = Thing::Item(item);
            (Some(thing), app_labels::thing(desk.app.store.project(), thing))
        }
        _ => (None, app_labels::text(&group_code(&clip.layer, group)).to_owned()),
    }
}

/// The head of a group: a click opens or closes it, and an effect is then shown in Properties.
fn head(
    ui: &mut Ui,
    desk: &mut Desk,
    sight: &Sight,
    clip: &Clip,
    (group, open): (RowGroup, bool),
    rect: Rect,
    response: &app_ui_kit::Response,
) {
    let item = match group {
        RowGroup::Part(id) => clip.layer.items.get(id),
        _ => None,
    };
    let off = item.is_some_and(|(_, i)| !i.enabled);
    let shown = item.is_some_and(|(_, i)| clip.active && desk.app.session.parts.contains(&i.id));
    if shown {
        ui.painter().rect_filled(rect, tokens::SQUARE, tokens::faded(tokens::accent(), tokens::TINT));
    }
    let color = if shown { tokens::accent() } else { tokens::TEXT };
    let shade = |c: Color32| if off { tokens::faded(c, tokens::DISABLED) } else { c };
    let middle = rect.center().y;
    let mut left = rect.left() + tokens::SPACE_2;
    let mut sign = |ui: &Ui, name: &str, color: Color32| {
        icon(ui.painter(), name, pos2(left + tokens::ICON_SMALL / 2.0, middle), tokens::ICON_SMALL, color);
        left += tokens::ICON_SMALL + tokens::SPACE_2;
    };
    sign(ui, if open { "chevron_down" } else { "chevron_right" }, tokens::TEXT_MUTED);
    let mut right = rect.right() - tokens::SPACE_2;
    if let Some((family, item)) = item {
        let muted = if shown { tokens::accent() } else { tokens::TEXT_MUTED };
        sign(ui, &of_item(desk.app.store.project(), family, item), shade(muted));
        if off || ui.rect_contains_pointer(rect) {
            let eye =
                Rect::from_center_size(pos2(right - 10.0, middle), vec2(tokens::CONTROL_TINY, tokens::CONTROL_TINY));
            let words = app_labels::text(if off { "effect_list.turn_on" } else { "effect_list.turn_off" });
            let button = Button::new(if off { "eye_off" } else { "eye" }).icon_size(tokens::ICON_SMALL);
            if tip(button.show(ui, response.id.with("eye"), eye), words, None).clicked() && !clip.locked {
                let done = desk.app.switch_part(item.id);
                desk.check(done);
            }
        }
        // The padlock is always there, so it keeps its place beside that of the eye.
        let lock = Rect::from_center_size(pos2(right - 32.0, middle), vec2(tokens::CONTROL_TINY, tokens::CONTROL_TINY));
        if crate::cutouts::padlock(ui, desk, item.id, lock) {
            right = lock.left() - tokens::SPACE_1;
        } else if off || ui.rect_contains_pointer(rect) {
            right -= tokens::CONTROL_TINY + tokens::SPACE_1;
        }
    }
    let mut parts = of_layer(desk, sight, clip);
    parts.push(of_group(desk, clip, group));
    let room = rect.with_min_x(left).with_max_x(right);
    let end = names(ui, desk, &parts, room, shade(color));
    // With a name of its own it still says what it is.
    if let Some((family, item)) = item.filter(|(_, i)| i.name.is_some()) {
        let (family, kind) = desk.app.store.project().shown_as(family, item);
        let code = app_project::schema::label_key(family, kind);
        let kind = app_labels::text(&code);
        let after = room.with_min_x((end + tokens::SPACE_2).min(room.right()));
        text_in(ui.painter(), after, Align2::LEFT_CENTER, kind, Type::Small, tokens::TEXT_MUTED);
    }
    if response.clicked() && !clip.locked {
        desk.app.open_group(clip.layer.id, group, !open);
        if let Some((_, item)) = item {
            let same = desk.app.same_part(item.id);
            desk.app.pick_effects(same);
        }
    }
}

const NAV: f32 = 68.0;
/// What the names, the stopwatch and the keyframe buttons take of the column before the fields share the rest.
const BESIDE: f32 = 204.0;

fn value(
    ui: &mut Ui,
    desk: &mut Desk,
    sight: &Sight,
    clip: &Clip,
    (at, group, inside): (&Address, RowGroup, bool),
    rect: Rect,
    hovered: bool,
) {
    if is_worked_out(desk.app.store.project(), at) {
        return worked_out(ui, desk, sight, clip, (at, group, inside), rect, hovered);
    }
    let Some(spec) = desk.app.store.project().spec(at) else { return };
    let indent = if inside { tokens::ICON_SMALL } else { 0.0 };
    let left = rect.left() + tokens::SPACE_2 + indent;
    let middle = rect.center().y;
    let small = |x: f32| Rect::from_min_size(pos2(x, middle - 10.0), vec2(tokens::CONTROL_TINY, tokens::CONTROL_TINY));
    let id = ui.scope_id().with(("value", at));
    if spec.keyable {
        stopwatch(ui, desk, at, id.with("watch"), small(left));
    }
    let nav = rect.right() - tokens::SPACE_2 - NAV;
    if spec.keyable {
        key_buttons(ui, desk, at, [0.0, 24.0, 48.0].map(|x| small(nav + x)));
    }
    let wide = ((rect.width() - BESIDE) / 2.0).clamp(24.0, tokens::FIELD_WIDTH);
    let columns = Columns { pair: Some([wide, tokens::SUB_ROW]) };
    let field =
        Rect::from_min_max(pos2(left + 28.0, rect.top() + 1.5), pos2(nav - tokens::SPACE_2, rect.bottom() - 2.5));
    let shown = Field { at, spec: &spec, id, small: true };
    // 100 % does not fit in half of what a pair has.
    let columns = if shown.is_one_number() { columns.holding(ui, desk, &shown, field.width()) } else { columns };
    let wide = columns.pair.map_or(wide, |[wide, _]| wide);
    // Only what is made of words would take the room of the name too.
    let is_words = matches!(spec.control(), Control::Dropdown | Control::StyledText | Control::Font);
    let taken = match spec.control() {
        Control::NumberPair => 2.0 * wide + tokens::SUB_ROW,
        _ if spec.unit == Unit::Degrees => 2.0 * wide + tokens::SUB_ROW,
        _ if is_words => 2.0 * wide,
        _ => wide,
    };
    let own = if is_words { field.with_min_x((field.right() - taken).max(field.left())) } else { field };
    let begins = control(ui, desk, &shown, own, columns);
    let mut parts = of_layer(desk, sight, clip);
    if let (false, RowGroup::Part(_)) = (inside, group) {
        parts.push(of_group(desk, clip, group));
    }
    let shared = shared_with(desk, group, at);
    if shared.is_some() && !is_alone(desk, at.owner) {
        parts.push((Some(at.owner), app_labels::thing(desk.app.store.project(), at.owner)));
    }
    let speaker = has_speaker(desk.app.store.project(), &clip.layer, at);
    // The sound of a clip is one row: it is called what it is, and holds the volume.
    let own = if speaker && !inside { app_labels::text("section.sound").to_owned() } else { fields::name_of(&spec) };
    parts.push((None, own));
    let room =
        Rect::from_min_max(pos2(left + 28.0, rect.top()), pos2(field.right() - taken - tokens::SPACE_1, rect.bottom()));
    let color = if hovered { tokens::TEXT } else { tokens::TEXT_MUTED };
    let mark = shared.flatten();
    let room = if mark.is_some() { room.with_max_x(room.right() - tokens::CONTROL_TINY) } else { room };
    let has_code = desk.app.store.project().prop(at).is_some_and(|p| p.expression.is_some());
    let room = if has_code { room.with_max_x(room.right() - tokens::CONTROL_TINY) } else { room };
    let whip =
        if !has_code && spec.can_have_code() { code::whip_from_row(ui, desk, at, (rect, begins), id) } else { None };
    let room = whip.map_or(room, |end| room.with_max_x(room.right().min(end)));
    let mut end = names(ui, desk, &parts, room, color);
    if has_code {
        code::small_sign(ui, desk, at, small(end + 2.0), id);
        end += tokens::CONTROL_TINY;
    }
    if let Some((sign, words)) = mark {
        let place = small(end + 2.0);
        icon(ui.painter(), &sign, place.center(), tokens::ICON_SMALL, tokens::TEXT_MUTED);
        tip(ui.interact(place, id.with("shared"), Sense::hover()), &words, None);
    }
    if speaker {
        let off = clip.layer.sound_off;
        let sign = if off { "command.layer.sound_off" } else { "command.layer.sound" };
        let button = Button::new(sign).icon_size(tokens::ICON_SMALL);
        let response = button.show(ui, id.with("speaker"), small((end + 2.0).min(room.right() - tokens::CONTROL_TINY)));
        if app_ui_kit::buttons::tip_of_command(desk, response, "layer.sound").clicked() && !clip.locked {
            make_active(desk, clip);
            desk.run("layer.sound");
        }
    }
}

/// What is worked out from his marks, or put right by hand: marks to go between, no field.
fn worked_out(
    ui: &mut Ui,
    desk: &mut Desk,
    sight: &Sight,
    clip: &Clip,
    (at, group, inside): (&Address, RowGroup, bool),
    rect: Rect,
    hovered: bool,
) {
    let left = rect.left() + tokens::SPACE_2 + if inside { tokens::ICON_SMALL } else { 0.0 };
    let mut parts = of_layer(desk, sight, clip);
    if let (RowGroup::Part(_), false) = (group, inside) {
        parts.push(of_group(desk, clip, group));
    }
    let is_fix = desk.app.store.project().is_fixes(at);
    let name = if is_fix { "shape.fixes".to_owned() } else { format!("param.{}", at.param.as_str()) };
    parts.push((None, app_labels::text(&name).to_owned()));
    let color = if hovered { tokens::TEXT } else { tokens::TEXT_MUTED };
    let right = run_rows::buttons(ui, desk, clip, (at, group), rect);
    names(ui, desk, &parts, rect.with_min_x(left + 28.0).with_max_x(right - tokens::SPACE_1), color);
}

/// The only shape of a mask needs no name beside its values.
fn is_alone(desk: &Desk, owner: Thing) -> bool {
    let project = desk.app.store.project();
    let Thing::Item(id) = owner else { return false };
    let holder = project.holder(id).filter(|h| matches!(h, Thing::Mask(_)));
    holder.and_then(|h| project.items(h)).is_some_and(|items| items.all().count() == 1)
}

/// A value in the mask or the graph of an effect: its sign, and who else has it, when others do.
fn shared_with(desk: &Desk, group: RowGroup, at: &Address) -> Option<Option<(String, String)>> {
    let (RowGroup::Part(effect), Thing::Item(own)) = (group, at.owner) else { return None };
    if effect == own {
        return None;
    }
    let project = desk.app.store.project();
    let holder = project.holder(own)?;
    let users = project.users_of(holder).len();
    let mark = (users > 1).then(|| {
        let drawn = if let Thing::Mask(id) = holder { project.mask(id) } else { None };
        let kind = drawn.map_or(GRAPH_EFFECT, |mask| DrawnKind::of(mask).effect());
        let words = app_labels::text("timeline.shared_by").replacen("{}", &app_labels::thing(project, holder), 1);
        (of_part(Family::Effect, kind), words.replacen("{}", &users.to_string(), 1))
    });
    Some(mark)
}

/// To the one before and to the next, where they are, and what they are called.
pub fn step_buttons(ui: &Ui, desk: &mut Desk, id: app_ui_kit::Id, ways: [(Option<Frame>, Rect, &str); 2]) {
    for ((to, rect, name), sign) in ways.into_iter().zip(["previous", "next"]) {
        let color = if to.is_some() { tokens::TEXT_MUTED } else { tokens::faded(tokens::TEXT_MUTED, tokens::DISABLED) };
        let button = Button::new(sign).icon_size(tokens::ICON_SMALL).color(color);
        if tip(button.show(ui, id.with(sign), rect), app_labels::text(name), None).clicked()
            && let Some(frame) = to
        {
            desk.app.session.playing = false;
            desk.app.go_to(frame);
        }
    }
}

/// To the key before, a key here on or off, to the next key.
fn key_buttons(ui: &Ui, desk: &mut Desk, at: &Address, [back, here, on]: [Rect; 3]) {
    let id = ui.scope_id().with(("key_buttons", at));
    let now = desk.app.session.frame;
    let (before, after) = desk.app.store.project().prop(at).map_or((None, None), |p| {
        let frames = p.keys.iter().map(|k| k.frame);
        (frames.clone().filter(|f| *f < now).max(), frames.filter(|f| *f > now).min())
    });
    step_buttons(ui, desk, id, [(before, back, "timeline.previous_key"), (after, on, "timeline.next_key")]);
    let is_here = desk.app.has_key_here(at) == Some(true);
    let response = Button::new("").show(ui, id.with("here"), here);
    let (fill, edge) = match (is_here, response.hovered()) {
        (true, _) => (tokens::KEY, tokens::KEY),
        (false, true) => (Color32::TRANSPARENT, tokens::TEXT),
        _ => (Color32::TRANSPARENT, tokens::TEXT_MUTED),
    };
    diamond(ui.painter(), here.center(), tokens::ICON_SMALL * 0.6, fill, hairline(edge));
    let words = app_labels::text(if is_here { "menu.delete_key" } else { "menu.add_key" });
    if tip(response, words, Some(keys::KEY_HERE)).clicked() {
        let done = desk.app.toggle_key(at);
        desk.check(done);
    }
}

/// Those the easing panel works on. While he picks an easing from here it is the one under the pointer instead.
fn lit_ways(ui: &Ui, desk: &Desk, sight: &Sight) -> BTreeSet<KeyId> {
    if !desk.app.session.eased.picking {
        return desk.app.eased().iter().map(|s| s.from).collect();
    }
    let at = ui.ctx().pointer_latest_pos().filter(|at| sight.room.contains(*at));
    at.and_then(|at| sight.way_at(at)).map(|(_, [from, _])| from).into_iter().collect()
}

/// The right side: the keys, the waveform on the row with the sound, and how long an effect is there.
pub fn lanes(ui: &Ui, desk: &Desk, sight: &Sight, lit: &Lit) {
    let ways_lit = lit_ways(ui, desk, sight);
    for row in &sight.rows.all {
        let Holds::Values { number, layer, row: value, .. } = &row.holds else { continue };
        let (strip, Some(clip)) = (sight.strip(row), sight.clip(*layer)) else { continue };
        if !strip.intersects(sight.room) {
            continue;
        }
        let track = sight.comp.tracks.get(*number);
        let ground = colored(track, tokens::TRACK_COLOR_ROW, tokens::surface());
        ui.painter().rect_filled(strip, tokens::SQUARE, ground);
        bottom_line(ui.painter(), strip, tokens::border());
        let along = strip.with_min_x(clip.rect.left()).with_max_x(clip.rect.right());
        match value {
            ValueRow::Group { group: RowGroup::Part(item), .. } => {
                let item = clip.layer.items.get(*item).map(|(_, i)| i);
                let shown = clip.active && item.is_some_and(|i| desk.app.session.parts.contains(&i.id));
                let label = clip.layer.color.as_deref().and_then(tokens::label);
                let (color, amount) = match shown {
                    true => (label.unwrap_or(tokens::accent()), tokens::LABEL_EDGE),
                    false => (label.unwrap_or(tokens::TEXT_MUTED), tokens::LINE_FILL),
                };
                let color = tokens::mix(color, amount, tokens::surface_overlay());
                let color =
                    if item.is_some_and(|i| !i.enabled) { tokens::faded(color, tokens::DISABLED) } else { color };
                let line = Rect::from_center_size(along.center(), vec2(along.width(), tokens::PART_LINE));
                ui.painter().rect_filled(line, tokens::RADIUS_SMALL, color);
            }
            ValueRow::Group { .. } | ValueRow::Time => {}
            ValueRow::Value { at, .. } if is_worked_out(desk.app.store.project(), at) => {
                run_rows::lane(ui, desk, sight, (clip, at, strip), lit);
            }
            ValueRow::Value { at, .. } => {
                let is_line = sight.lines().any(|(_, line, _)| line == at);
                if has_speaker(desk.app.store.project(), &clip.layer, at) {
                    let inside = along.shrink2(vec2(0.0, tokens::HAIRLINE));
                    ui.painter().rect_filled(inside, tokens::SQUARE, tokens::surface_raised());
                    app_ui_kit::paint::frame(ui.painter(), inside, tokens::SQUARE, tokens::BORDER_CONTROL);
                    let inside = inside.shrink(tokens::HAIRLINE);
                    if is_line {
                        waves::draw(ui, desk, sight, &clip.layer, inside, Look::Behind);
                    }
                    waves::draw(ui, desk, sight, &clip.layer, inside, Look::InRow);
                }
                if is_line {
                    volume::draw(ui, desk, sight, (clip, at, strip), lit);
                    continue;
                }
                curves::draw(ui, desk, sight, &clip.layer, at, (strip, None));
                let span = clip.layer.span;
                let ways = sight.prop(clip, at).and_then(|p| Ways::of(sight, p));
                if let Some(ways) = &ways {
                    ways.draw(ui, strip, &ways_lit);
                }
                for (n, key) in sight.keys(clip, at).iter().enumerate() {
                    let inside = key.frame >= span.start && key.frame <= span.end;
                    let y = Ways::stand(ways.as_ref(), strip, n);
                    let place = pos2(sight.at(key.frame), y);
                    draw_key(ui.painter(), desk, key, place, lit.key == Some(key.id), inside);
                }
            }
        }
    }
}

/// What can be done with a keyframe, and with the line of a volume.
fn of_line(m: &mut menu::Menu<'_>, desk: &mut Desk, row: &ValueRow, on: On) {
    let ValueRow::Value { at, .. } = row else { return };
    if matches!(on, On::Key | On::Way) {
        if !desk.app.store.project().is_fixes(at) {
            ["ease.copy", "ease.paste", "ease.reverse", "key.hold"].iter().for_each(|c| m.command(desk, c));
        }
        if on == On::Key {
            m.command(desk, "key.delete_selected");
        }
        m.line();
    }
    if !is_volume(desk.app.store.project(), at) || !desk.app.is_free_to_draw(at) {
        return;
    }
    if let On::Line(frame) = on
        && m.row(&Row { words: app_labels::text("menu.add_key"), ..Row::default() }) == Pointed::Chosen
    {
        let done = desk.app.add_points(at, frame);
        desk.check(done);
    }
    let locked = desk.app.is_locked(at.owner);
    let reset =
        Row { words: app_labels::text("menu.reset"), grey: locked || desk.app.is_line_as_new(at), ..Row::default() };
    if m.row(&reset) == Pointed::Chosen {
        let done = desk.app.reset_line(at);
        desk.check(done);
    }
    m.line();
}

/// What can be done with a point, or with the stretch under the pointer and the whole clip.
fn of_time(m: &mut menu::Menu<'_>, desk: &mut Desk, on: On) {
    let own: &[&str] = match on {
        On::Key => &["speed.place", "speed.delete"],
        _ => &["speed.type", "speed.reverse", "speed.freeze"],
    };
    own.iter().for_each(|c| m.command(desk, c));
    // Only between two other points can the film be skipped.
    let jumps = ["speed.play", "speed.jump"].into_iter().filter(|c| on != On::Key && desk.why_not(c).is_none());
    jumps.collect::<Vec<_>>().into_iter().for_each(|c| m.command(desk, c));
    m.line();
    m.command(desk, "speed.normal");
    m.line();
}

/// After all panels: close a row, and for an effect what can be done with it.
pub fn menus(ui: &Ui, desk: &mut Desk) {
    menu::show(ui.ctx(), menu_id(), |m| {
        let Some((layer, row, on)) = ui.ctx().data(|d| d.get_temp::<About>(menu_id())) else { return };
        let words = match row {
            ValueRow::Group { .. } => "timeline.close_group",
            ValueRow::Value { .. } | ValueRow::Time => "timeline.close_row",
        };
        of_line(m, desk, &row, on);
        if row == ValueRow::Time {
            of_time(m, desk, on);
        }
        if m.row(&Row { words: app_labels::text(words), ..Row::default() }) == Pointed::Chosen {
            desk.app.close_row(layer, &row);
        }
        if let ValueRow::Group { group: RowGroup::Part(item), .. } = row {
            if !desk.app.session.parts.contains(&item) {
                let same = desk.app.same_part(item);
                desk.app.pick_effects(same);
            }
            let holder = desk.app.store.project().layer(layer);
            if let Some(family) = holder.and_then(|l| l.items.get(item)).map(|(family, _)| family) {
                m.line();
                crate::properties::part_rows(desk, m, family);
            }
        }
    });
}
