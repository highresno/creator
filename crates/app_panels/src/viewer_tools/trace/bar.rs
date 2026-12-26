//! The bar of a track over the picture. Every button has its icon and its word.

use crate::viewer::stage::Stage;
use app_commands::{App, Reference, ViewTool};
use app_project::schema::{ParamSpec, Unit};
use app_ui_kit::buttons::{Button, command_button, icon_and_words};
use app_ui_kit::number_box::setting;
use app_ui_kit::paint::{frame, standing_line};
use app_ui_kit::{Color32, Desk, Rect, Sense, Ui, Vec2, icons, pos2, tokens, vec2};

const HIGH: f32 = 30.0;
const GAP: f32 = 2.0;
/// Around what is in it.
const INSET: f32 = 4.0;
const LINE: f32 = 13.0;
/// Room for the number after a word.
const NUMBER: f32 = 58.0;

#[derive(Clone, Copy)]
enum Part {
    /// A command, its label, and whether it is on.
    Command(&'static str, &'static str, bool),
    Number(Setting),
    Line,
}

#[derive(Clone, Copy, PartialEq)]
enum Setting {
    Turn,
    Zoom,
}

impl Setting {
    /// Its label and its icon.
    fn looks(self) -> [&'static str; 2] {
        match self {
            Self::Turn => ["trace_bar.turn", "layer.rotate"],
            Self::Zoom => ["trace_bar.zoom", "view.zoom_in"],
        }
    }

    fn spec(self) -> ParamSpec {
        let usual = Reference::default();
        match self {
            Self::Turn => {
                let [least, most] = Reference::TURN;
                ParamSpec::number("cross_turn", usual.turn).range(least, most).unit(Unit::Degrees).feel(0.5, 15.0, 1)
            }
            Self::Zoom => {
                let [least, most] = Reference::ZOOM;
                ParamSpec::number("close_zoom", usual.zoom).range(least, most).unit(Unit::Percent).feel(4.0, 100.0, 0)
            }
        }
        .not_keyable()
    }
}

/// What the bar holds now. On what only follows a track there is nothing to lay or to draw on it.
fn parts(app: &App) -> Vec<Part> {
    use Part::{Command, Line, Number};
    let set = &app.session.view.trace;
    let mut all = Vec::new();
    if app.trace_at_hand() == app.open_layer() {
        let tool = app.session.view_tool;
        all.extend([
            Command("tool.pen", "trace_bar.shape", tool == ViewTool::Pen || tool.is_form()),
            Command("tool.spot", "trace_bar.spot", tool == ViewTool::Spot),
            Line,
            Command("trace.surface", "trace_bar.surface", set.surface),
        ]);
        if set.surface {
            all.extend([
                Command("trace.fit_shape", "trace_bar.fit_shape", false),
                Command("trace.fit_picture", "trace_bar.fit_picture", false),
            ]);
        }
        all.push(Line);
    }
    all.extend([
        Command("trace.hold", "trace_bar.hold", set.hold.is_some()),
        Command("trace.reference", "trace_bar.reference", set.reference.is_on),
    ]);
    if set.reference.is_on {
        all.extend([
            Command("trace.vertical", "trace_bar.vertical", set.reference.upright),
            Number(Setting::Turn),
            Number(Setting::Zoom),
        ]);
    }
    all.extend([
        Line,
        Command("trace.outlines", "trace_bar.outlines", set.outlines),
        Command("trace.grid", "trace_bar.grid", set.grid),
        Command("trace.picture", "trace_bar.picture", set.picture),
    ]);
    all
}

fn wide(ui: &Ui, part: Part) -> f32 {
    match part {
        Part::Command(_, name, _) => Button::new("").words(app_labels::text(name)).wide(ui.painter()).round(),
        Part::Number(setting) => {
            let [label, _] = setting.looks();
            Button::new("").words(app_labels::text(label)).wide(ui.painter()).round() + NUMBER
        }
        Part::Line => LINE,
    }
}

#[derive(Default)]
pub struct TraceBar {
    at: Option<Rect>,
}

impl TraceBar {
    /// What lies over the picture where he works on a track ends here.
    pub fn bottom(&self, stage: &Stage) -> f32 {
        self.at.map_or(stage.open.top(), |at| at.bottom())
    }

    /// `room` = where it may lie. It goes over several rows when they are short.
    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) {
        self.at = None;
        let is_there = desk.app.trace_at_hand().is_some() && desk.app.free_view().is_none();
        if !is_there || !room.is_positive() {
            return;
        }
        let mut rows: Vec<(f32, Vec<(Part, f32)>)> = vec![(0.0, Vec::new())];
        for part in parts(&desk.app) {
            let wide = wide(ui, part);
            let Some((filled, row)) = rows.last_mut() else { return };
            if *filled + wide + 2.0 * INSET > room.width() && !row.is_empty() {
                // A line has nothing to divide where a row begins.
                rows.push(if matches!(part, Part::Line) { (0.0, vec![]) } else { (wide + GAP, vec![(part, wide)]) });
                continue;
            }
            *filled += wide + GAP;
            row.push((part, wide));
        }
        let widest = rows.iter().map(|(wide, _)| *wide).fold(0.0, f32::max) - GAP;
        let size = vec2(widest, rows.len() as f32 * (HIGH + GAP) - GAP) + Vec2::splat(2.0 * INSET);
        let left = (room.center().x - size.x / 2.0).max(room.left());
        let place = Rect::from_min_size(pos2(left, room.top()).round(), size.round());
        self.at = Some(place);
        // What lies under it is not for the pointer.
        ui.interact(place, ui.scope_id().with("trace_bar"), Sense::click_and_drag());
        ui.painter().rect_filled(place, tokens::RADIUS, tokens::surface());
        frame(ui.painter(), place, tokens::RADIUS, tokens::border());
        let mut at = place.min + Vec2::splat(INSET);
        for (_, row) in rows {
            for (part, wide) in row {
                let rect = Rect::from_min_size(at, vec2(wide, HIGH));
                self::show(ui, desk, part, rect);
                at.x += wide + GAP;
            }
            at = pos2(place.left() + INSET, at.y + HIGH + GAP);
        }
    }
}

fn show(ui: &mut Ui, desk: &mut Desk, part: Part, rect: Rect) {
    match part {
        Part::Line => {
            standing_line(ui.painter(), rect.center().x, rect.top() + 6.0, rect.bottom() - 6.0, tokens::border());
        }
        Part::Command(id, name, on) => {
            let icon = icons::of_command(id);
            command_button(ui, desk, Button::new(&icon).words(app_labels::text(name)).on(on), id, rect);
        }
        Part::Number(which) => number(ui, desk, which, rect),
    }
}

fn number(ui: &mut Ui, desk: &mut Desk, which: Setting, rect: Rect) {
    let ([label, sign], usual) = (which.looks(), Reference::default());
    let sign = icons::of_command(sign);
    let words = app_labels::text(label);
    icon_and_words(ui.painter(), rect, (&sign, tokens::ICON), words, tokens::TEXT_MUTED);
    let set = desk.app.session.view.trace.reference;
    let now = match which {
        Setting::Turn => (set.turn, usual.turn),
        Setting::Zoom => (set.zoom, usual.zoom),
    };
    let field = rect.with_min_x(rect.right() - NUMBER).shrink2(vec2(0.0, (HIGH - tokens::CONTROL_SMALL) / 2.0));
    let ground = |hover: bool, _: Color32| if hover { tokens::surface_overlay() } else { tokens::surface_raised() };
    let to = setting(ui, desk, ui.scope_id().with(label), field, &which.spec(), now, ground);
    let set = &mut desk.app.session.view.trace.reference;
    match which {
        Setting::Turn => set.turn = to,
        Setting::Zoom => set.zoom = to,
    }
}
