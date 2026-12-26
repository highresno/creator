//! The brush and the eraser over the picture: the ring in their size, a colour from the picture, size and hardness by
//! dragging, and the menu with how they are set. The painting itself is a drag like that of the other tools.

use crate::viewer::lines::Line;
use crate::viewer::stage::Stage;
use app_commands::{App, Brush, BrushPart, Brushes, ViewTool};
use app_ui_kit::paint::{arc, tag};
use app_ui_kit::{
    Desk, Id, Painter, Pos2, Rect, Response, Ui, keys, menu, menu_rows, numbers, picker, pointer, tokens, vec2,
};

const MENU: f32 = 260.0;
const ROUND: [f32; 2] = [0.0, 360.0];
/// The ring is never smaller than this across.
const LEAST: f32 = 3.0;
/// The hand goes this far for all of the hardness.
const HARDNESS: f64 = 385.0;
const DASH: [f32; 2] = [3.0, 3.0];
/// A smaller ring is only a dot.
const DOT: f32 = 3.0;

#[derive(Default)]
pub(super) struct BrushTool {
    now: Option<Doing>,
    /// The place he let go of while he took a colour: its pixels are on their way.
    waits: Option<[f64; 2]>,
}

enum Doing {
    /// Takes a colour from the picture.
    Taking { before: [f64; 4] },
    /// Drags one of the numbers. The ring stays where the drag began.
    Setting { part: BrushPart, before: f64, from: Pos2 },
}

fn is_on(app: &App) -> bool {
    matches!(app.session.view_tool, ViewTool::Brush | ViewTool::Eraser | ViewTool::Cutout)
}

impl BrushTool {
    pub fn is_busy(&self) -> bool {
        self.now.is_some()
    }

    /// `true` = this has the pointer now.
    pub fn use_pointer(&mut self, ui: &Ui, desk: &mut Desk, stage: &Stage, response: &Response) -> bool {
        let app = &mut desk.app;
        if !is_on(app) {
            (self.now, self.waits) = (None, None);
            return false;
        }
        if self.now.is_none() {
            self.begin(ui, app, response);
        }
        match self.now {
            Some(Doing::Taking { before }) => self.take(ui, app, stage, before),
            Some(Doing::Setting { part, before, from }) => {
                if keys::lets_go(ui.ctx()) {
                    app.set_brush(part, before);
                    self.now = None;
                } else if ui.input(|i| i.pointer.secondary_down()) {
                    let by = ui.ctx().pointer_latest_pos().map_or(0.0, |at| f64::from(at.x - from.x));
                    let by = if part == BrushPart::Size { 2.0 * by / stage.zoom } else { by * 100.0 / HARDNESS };
                    app.set_brush(part, (before + by).round());
                } else {
                    self.now = None;
                }
            }
            None => {
                let Some(at) = keys::menu_wanted(response) else { return false };
                menu::open(ui.ctx(), menu_id(), at, MENU);
            }
        }
        true
    }

    fn begin(&mut self, ui: &Ui, app: &App, response: &Response) {
        let held = keys::held_keys(ui.ctx());
        let paints = app.session.view_tool.paints();
        if held.alt && paints && pointer::pressed(response).is_some() {
            self.now = Some(Doing::Taking { before: app.shelf.brushes.color });
            return;
        }
        let part = match (held.alt, held.ctrl) {
            (true, false) => BrushPart::Size,
            (false, true) if paints => BrushPart::Hardness,
            _ => return,
        };
        let over = response.hover_pos().filter(|_| pointer::pressed_right(ui, response.rect));
        if let Some(from) = over {
            keys::no_menu_now(ui.ctx());
            self.now = Some(Doing::Setting { part, before: part.of(app.brush()), from });
        }
    }

    fn take(&mut self, ui: &Ui, app: &mut App, stage: &Stage, before: [f64; 4]) {
        if keys::cancelled(ui.ctx()) {
            app.shelf.brushes.color = before;
            (self.now, self.waits) = (None, None);
        } else if !ui.input(|i| i.pointer.primary_down()) {
            self.now = None;
        } else if let Some(sheet) = sheet(app, stage) {
            let at = ui.ctx().pointer_latest_pos().filter(|at| sheet.contains(*at));
            self.waits = at.map(|at| picker::place_on(sheet, at)).or(self.waits);
        }
    }

    pub fn draw(&mut self, ui: &Ui, desk: &mut Desk, stage: &Stage, response: &Response) {
        self.look(ui, desk, stage);
        settings(ui, desk);
        if !is_on(&desk.app) || self.waits.is_some() {
            return;
        }
        let painter = ui.painter().with_clip_rect(stage.open);
        let (at, part) = match self.now {
            Some(Doing::Setting { part, from, .. }) => (Some(from), Some(part)),
            _ if response.is_pointer_button_down_on() => (ui.ctx().pointer_latest_pos(), None),
            _ => (response.hover_pos(), None),
        };
        if let Some(at) = at {
            ring(&painter, at, desk.app.brush(), part, stage.zoom);
        }
    }

    /// The colour he takes, as soon as its pixels are here.
    fn look(&mut self, ui: &Ui, desk: &mut Desk, stage: &Stage) {
        let (Some(wanted), Some(at)) = (self.waits, ui.ctx().pointer_latest_pos()) else { return };
        let Some(sheet) = sheet(&desk.app, stage) else { return };
        let on_sheet = sheet.min + sheet.size() * vec2(wanted[0] as f32, wanted[1] as f32);
        let at = if self.now.is_some() && sheet.contains(at) { at } else { on_sheet };
        let Some((place, color)) = picker::glass_over(ui, desk, sheet, at) else { return };
        if let Some(color) = color {
            desk.app.shelf.brushes.color = color;
        }
        if self.now.is_none() && is_near(place, wanted) {
            self.waits = None;
        }
    }
}

/// Where the comp lies.
fn sheet(app: &App, stage: &Stage) -> Option<Rect> {
    app.comp().map(|comp| stage.sheet(comp.size))
}

fn is_near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) < 1e-4
}

fn ring(painter: &Painter, at: Pos2, brush: &Brush, part: Option<BrushPart>, zoom: f64) {
    let radius = ((brush.size * zoom) as f32).max(LEAST) / 2.0;
    let line = Line::new(1.0, tokens::TEXT);
    line.open(painter, &arc(at, radius, ROUND));
    let Some(part) = part else { return };
    if part == BrushPart::Hardness {
        let hard = radius * (brush.hardness / 100.0) as f32;
        if hard > DOT {
            line.dashed(painter, &arc(at, hard, ROUND), DASH);
        }
    }
    let words = format!("{:.0} {}", part.of(brush), numbers::unit(part.spec().unit));
    tag(painter, at + vec2(0.0, radius + tokens::SPACE_2 + tokens::TAG / 2.0), &words);
}

fn menu_id() -> Id {
    Id::unique("brush_settings")
}

fn settings(ui: &Ui, desk: &mut Desk) {
    let color_id = menu_id().with("color");
    let usual = Brushes::default();
    menu::show(ui.ctx(), menu_id(), |m| {
        let tool = desk.app.session.view_tool;
        if tool == ViewTool::Brush {
            let title = app_labels::text("brush.color");
            if menu_rows::color(m, color_id, title, desk.app.shelf.brushes.color) {
                desk.app.shelf.brushes.color = usual.color;
            }
        }
        let first = usual.of(tool);
        for part in BrushPart::ALL.into_iter().filter(|p| p.is_for(tool)) {
            let (words, now) = (app_labels::of("brush", part.code()), part.of(desk.app.brush()));
            let to =
                menu_rows::number(m, desk, menu_id().with(part.code()), words, &part.spec(), (now, part.of(first)));
            desk.app.set_brush(part, to);
        }
    });
    if let Some(color) = menu_rows::color_change(ui.ctx(), color_id) {
        desk.app.shelf.brushes.color = color;
    }
}
