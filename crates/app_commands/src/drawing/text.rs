//! The pointer in a text: click for the caret, twice for a word, three times for a paragraph, drag to mark. And the
//! text tool: a click makes a new text, a drag a new box for one.

use super::{DragView, Kind, Pointer, Pressed, ToolDrag};
use crate::text_cmds::{NewText, make_text};
use crate::{App, ViewTool};
use app_geom::Point;
use app_project::{EditError, LayerId, Thing};
use app_text::{paragraph_at, word_at};
use std::ops::Range;

/// How far beside the letters a press still is in the text, on the screen.
const BESIDE: f64 = 6.0;
/// A new box is never smaller than this.
const LEAST_BOX: f64 = 20.0;

/// He marks letters.
pub(super) struct MarkDrag {
    layer: LayerId,
    clicks: u8,
    /// What the press took.
    first: Range<usize>,
}

/// He makes a new text.
pub(super) struct TextDrag {
    from: Point,
    to: Option<Point>,
}

impl App {
    /// The button goes down with the text tool, while he types, or twice on a text. `clicks` = how many times now, at
    /// this place.
    pub fn text_press(&mut self, pointer: Pointer, under: Option<LayerId>, clicks: u8) -> Result<Pressed, EditError> {
        let is_tool = self.session.view_tool == ViewTool::Text;
        let before = self.session.clone();
        let drag = |kind| Ok(Pressed::Drag(Box::new(ToolDrag::new(kind, pointer, before))));
        if let Some(layer) = self.typing().map(|t| t.layer) {
            if self.is_in_text(layer, &pointer) {
                return drag(Kind::Mark(self.press_in_text(layer, &pointer, clicks)));
            }
            self.end_typing()?;
            if !is_tool {
                // Beside everything it only ends.
                return Ok(if under.is_none() { Pressed::Done } else { Pressed::Nothing });
            }
        }
        let text = self.open_text(under).filter(|l| is_tool || (clicks == 2 && self.session.active == Some(*l)));
        if let Some(layer) = text {
            let at = self.place_in_text(layer, pointer.at).unwrap_or(0);
            self.begin_typing(layer, Some(at), None)?;
            let kind = Kind::Mark(MarkDrag { layer, clicks: 1, first: at..at });
            let before = self.session.clone();
            return Ok(Pressed::Drag(Box::new(ToolDrag::new(kind, pointer, before))));
        }
        if is_tool { drag(Kind::Text(TextDrag { from: pointer.at, to: None })) } else { Ok(Pressed::Nothing) }
    }

    /// Is the pointer in the box of this text?
    pub fn is_in_text(&self, layer: LayerId, pointer: &Pointer) -> bool {
        let found = || {
            let matrix = self.seen_matrix(layer)?;
            let ([x, y], [x0, y0, x1, y1]) = (matrix.inverse()?.point(pointer.at), self.layer_box(layer)?);
            let [wide, high] = matrix.scale_at([x, y]).map(|s| BESIDE * pointer.pixel / s.max(1e-6));
            Some(x >= x0 - wide && x <= x1 + wide && y >= y0 - high && y <= y1 + high)
        };
        found().unwrap_or(false)
    }

    fn press_in_text(&mut self, layer: LayerId, pointer: &Pointer, clicks: u8) -> MarkDrag {
        let at = self.place_in_text(layer, pointer.at).unwrap_or(0);
        let from = self.typing().filter(|_| pointer.held.shift && clicks < 2).map_or(at, crate::Typing::from);
        let first = if clicks < 2 { from..at } else { self.taken_with(layer, at, clicks) };
        self.rest_typing();
        self.mark(first.start, first.end);
        MarkDrag { layer, clicks, first }
    }

    fn taken_with(&self, layer: LayerId, at: usize, clicks: u8) -> Range<usize> {
        let text = crate::letters::styled(self.store.project(), Thing::Layer(layer)).unwrap_or_default();
        if clicks == 2 { word_at(&text.text, at) } else { paragraph_at(&text.text, at) }
    }
}

impl MarkDrag {
    pub fn moved(&self, app: &mut App, to: &Pointer) {
        let Some(at) = app.place_in_text(self.layer, to.at) else { return };
        if self.clicks < 2 {
            return app.mark(self.first.start, at);
        }
        // Whole words or paragraphs, and never less than the first.
        let more = app.taken_with(self.layer, at, self.clicks);
        if more.start < self.first.start {
            app.mark(self.first.end, more.start);
        } else {
            app.mark(self.first.start, more.end.max(self.first.end));
        }
    }
}

impl TextDrag {
    pub fn moved(&mut self, to: &Pointer) {
        self.to = Some(to.at);
    }

    fn corners(&self) -> Option<[Point; 2]> {
        let ([x0, y0], [x1, y1]) = (self.from, self.to?);
        Some([[x0.min(x1), y0.min(y1)], [x0.max(x1), y0.max(y1)]])
    }

    pub fn end(self, app: &mut App) -> Result<(), EditError> {
        let new = match self.corners() {
            None => NewText::At(self.from),
            Some([[x0, y0], [x1, y1]]) => {
                NewText::Box { corner: [x0, y0], size: [(x1 - x0).max(LEAST_BOX), (y1 - y0).max(LEAST_BOX)] }
            }
        };
        make_text(app, new)
    }

    pub fn view(&self) -> DragView {
        DragView { box_: self.corners(), ..DragView::default() }
    }
}
