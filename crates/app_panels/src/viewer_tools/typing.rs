//! Typing in the picture: the keys go to the text, and here the caret and what is marked are drawn. What they do to the
//! text is in `app_commands::typing`.

use super::on_comp;
use super::overlay::Overlay;
use crate::viewer::stage::Stage;
use app_commands::keys::Panel;
use app_commands::{App, Typed, ViewTool};
use app_project::{EditError, LayerId};
use app_ui_kit::keys::Written;
use app_ui_kit::{
    Context, Desk, Pos2, Rect, Response, Shape, Stroke, Ui, cursors, keys, menu, picker, text_input, tokens,
};

/// Two presses this soon after each other, and this near, are a double-click.
const AGAIN: f64 = 0.4;
const NEAR: f32 = 5.0;
/// When he has not written for so long, what he writes next is another step for undo.
const REST: f64 = 0.7;
/// The caret comes and goes.
const BLINK: f64 = 1.06;
const SEEN: f64 = 0.53;
const CARET: f32 = 2.0;
const CARET_HALO: f32 = 4.0;
const MARKED: f32 = 0.35;

#[derive(Default)]
pub(super) struct TypingTool {
    last: Option<Press>,
    /// When he wrote last, until he rests.
    wrote: Option<f64>,
    /// Where the caret was, and since when: it is always seen right after it moved.
    stood: Option<((LayerId, usize, usize), f64)>,
}

struct Press {
    time: f64,
    at: Pos2,
    clicks: u8,
}

fn write(app: &mut App, ctx: &Context, written: Written) -> Result<(), EditError> {
    match written {
        Written::Typed(typed) => app.type_in(typed),
        Written::Copy | Written::Cut => {
            let Some(words) = app.marked_text() else { return Ok(()) };
            ctx.copy_text(words);
            if written == Written::Cut { app.type_in(Typed::Write(String::new())) } else { Ok(()) }
        }
        Written::Done => app.end_typing(),
        Written::Run(_) => Ok(()),
    }
}

impl TypingTool {
    /// The keys, before anything else in the viewer uses them.
    pub fn keys(&mut self, ui: &Ui, desk: &mut Desk) {
        if desk.app.typing().is_none() {
            return self.wrote = None;
        }
        let looked = desk.app.look_after_typing();
        desk.check(looked);
        let ctx = ui.ctx();
        let elsewhere = !matches!(desk.app.panel, None | Some(Panel::Viewer | Panel::Properties));
        let busy = menu::any_open(ctx) || picker::is_open(ctx);
        if elsewhere && !busy && ctx.input(|i| i.pointer.any_pressed()) {
            let done = desk.app.end_typing();
            return desk.check(done);
        }
        let now = ctx.input(|i| i.time);
        for written in keys::written_in_picture(ctx, &desk.app) {
            match written {
                Written::Run(command) => {
                    desk.app.rest_typing();
                    desk.run(command);
                }
                written => {
                    self.wrote = matches!(written, Written::Typed(_) | Written::Cut).then_some(now).or(self.wrote);
                    let done = write(&mut desk.app, ctx, written);
                    desk.check(done);
                }
            }
        }
        if let Some(wrote) = self.wrote {
            let left = REST - (now - wrote);
            if left <= 0.0 {
                self.wrote = None;
                desk.app.rest_typing();
            } else {
                ctx.request_repaint_after_secs(left as f32);
            }
        }
    }

    /// Which press after each other this is, at this place.
    pub fn count(&mut self, ui: &Ui, at: Pos2) -> u8 {
        let time = ui.input(|i| i.time);
        let again = self.last.as_ref().filter(|l| time - l.time < AGAIN && l.at.distance(at) < NEAR);
        // The fourth begins again.
        let clicks = again.map_or(1, |l| l.clicks % 3 + 1);
        self.last = Some(Press { time, at, clicks });
        clicks
    }

    /// The sign for typing, over the text he types in and over all he could type in with the tool.
    pub fn cursor(ui: &Ui, app: &App, stage: &Stage, response: &Response, under: Option<LayerId>) {
        let Some(at) = response.hover_pos().filter(|p| stage.open.contains(*p)) else { return };
        let is_tool = app.session.view_tool == ViewTool::Text;
        let in_text = app.typing().is_some_and(|t| app.is_in_text(t.layer, &on_comp(ui, stage, at)));
        if app.range_under(&on_comp(ui, stage, at)).is_some() {
            cursors::scale(ui.ctx(), cursors::Along::Across);
        } else if in_text || (is_tool && app.open_text(under).is_some()) {
            cursors::typing(ui.ctx());
        }
    }

    pub fn draw(&mut self, ui: &Ui, app: &App, overlay: &Overlay) {
        let Some(typing) = app.typing() else { return self.stood = None };
        for area in app.marked_areas() {
            let corners = area.map(|p| overlay.stage.to_screen(p));
            if corners.iter().all(|c| c.is_finite()) {
                let tint = tokens::faded(tokens::accent(), MARKED);
                overlay.painter.add(Shape::convex_polygon(corners.into(), tint, Stroke::NONE));
            }
        }
        let now = ui.input(|i| i.time);
        let stands = (typing.layer, typing.from(), typing.caret());
        let since = match self.stood.filter(|(was, _)| *was == stands && self.wrote != Some(now)) {
            Some((_, since)) => since,
            None => self.stood.insert((stands, now)).1,
        };
        let part = (now - since) % BLINK;
        ui.ctx().request_repaint_after_secs((if part < SEEN { SEEN - part } else { BLINK - part }) as f32);
        let ends = app.caret_line().map(|line| line.map(|p| overlay.stage.to_screen(p)));
        let Some(ends) = ends.filter(|e| e.iter().all(|e| e.is_finite())) else { return };
        text_input::writing_at(ui, Rect::from_two_pos(ends[0], ends[1]));
        if part < SEEN {
            overlay.painter.line_segment(ends, Stroke::new(CARET_HALO, tokens::HALO));
            overlay.painter.line_segment(ends, Stroke::new(CARET, tokens::accent()));
        }
    }
}
