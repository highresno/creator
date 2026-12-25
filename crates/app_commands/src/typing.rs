//! Typing in a text where it stands in the picture. The panel reads the keys and the pointer and draws the caret; what
//! they do to the text, and what is one step for undo, is here.

use crate::letters::styled;
use crate::places::corners;
use crate::{App, Letters, ViewTool};
use app_geom::Point;
use app_project::{Address, EditError, LayerId, LayerKind, Thing, Value};
use app_text::{Layout, caret, index_at, line_range, marked_areas, replace, step_from, text_picture};
use app_time::Frame;
use kurbo::Rect;
use std::ops::Range;
use std::sync::Arc;

/// What is done to a text while he types in it. When a new one is left empty these are taken back.
const TYPING: &str = "step.typing";
const WHILE_NEW: &[&str] = &["layer.new", TYPING, "step.value", "step.reset_value"];
/// So the numbers of what is typed in one go are never those of a key that is held.
const BURSTS: u64 = 1 << 63;

/// The text he types in. Only the letters are the project's; this is where he is in them.
#[derive(Debug, Clone, PartialEq)]
pub struct Typing {
    pub layer: LayerId,
    /// Where he began to mark, and where the caret is. In bytes.
    from: usize,
    to: usize,
    /// What he writes without a rest is one step for undo, and has the same number.
    burst: u64,
    /// The number of the last step he wrote.
    written: Option<u64>,
    /// How many steps there were before the text was made. `None` = it was there already.
    before: Option<usize>,
    /// The anchor stood in the middle of the text, so it stays there.
    is_centered: bool,
    /// Where he is on the line while he goes up and down, also past lines that are shorter.
    aim: Option<f64>,
    /// What was marked after each step, with the text as it was then: undo and redo bring it back.
    marks: Vec<Mark>,
}

#[derive(Debug, Clone, PartialEq)]
struct Mark {
    steps: usize,
    text: String,
    from: usize,
    to: usize,
}

impl Typing {
    pub fn caret(&self) -> usize {
        self.to
    }

    pub fn from(&self) -> usize {
        self.from
    }

    pub fn marked(&self) -> Range<usize> {
        self.from.min(self.to)..self.from.max(self.to)
    }
}

/// Where the caret goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaretStep {
    Side { forward: bool, by_word: bool },
    Line { down: bool },
    LineEnd { forward: bool },
    TextEnd { forward: bool },
}

/// What a key means while he types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Typed {
    Write(String),
    /// What is marked, else what the caret would go past.
    Erase(CaretStep),
    /// `marks` = what it goes past is marked.
    Go {
        step: CaretStep,
        marks: bool,
    },
    All,
}

impl App {
    pub fn typing(&self) -> Option<&Typing> {
        self.session.typing.as_ref()
    }

    /// Where the letters stand while he types: still, whatever moves them.
    pub fn text_layout(&self, layer: LayerId) -> Option<Layout> {
        text_picture(&self.eval(), &self.fonts, layer, self.now()?, true).map(|p| p.layout)
    }

    /// The place in the text under a point of the picture.
    pub(crate) fn place_in_text(&self, layer: LayerId, at: Point) -> Option<usize> {
        let own = self.seen_matrix(layer)?.inverse()?.point(at);
        Some(index_at(&self.text_layout(layer)?, own, None))
    }

    /// Gone, or on a locked track.
    fn is_shut(&self, layer: LayerId) -> bool {
        let project = self.store.project();
        let there = project.comp_of(Thing::Layer(layer)).zip(project.layer(layer));
        there.is_none_or(|(comp, layer)| comp.is_locked(layer))
    }

    /// Opens a text for typing. `at` = where the caret stands, `None` = all of it is marked.
    pub fn begin_typing(&mut self, layer: LayerId, at: Option<usize>, before: Option<usize>) -> Result<(), EditError> {
        self.end_typing()?;
        let project = self.store.project();
        let Some(text) = styled(project, Thing::Layer(layer)) else { return Ok(()) };
        if self.is_shut(layer) {
            return Err(EditError::Locked);
        }
        if self.session.active != Some(layer) || self.session.picked.len() != 1 {
            self.pick_one(Some(layer), false);
        }
        // The nearest frame where it can be seen.
        if let Some(span) = self.store.project().layer(layer).map(|l| l.span).filter(|s| s.start < s.end) {
            self.go_to(self.session.frame.clamp(span.start, span.end - Frame(1)));
        }
        let keyed = |param: &str| {
            let prop = self.store.project().prop(&Address::layer(layer, param));
            prop.is_some_and(|p| !p.keys.is_empty() || !p.drivers.is_empty())
        };
        let is_centered = !keyed("anchor") && !keyed("position") && self.off_center_of([layer]).is_empty();
        self.session.view_tool = ViewTool::Select;
        self.session.playing = false;
        self.session.at_work = Some(layer);
        let (burst, end) = (self.next_burst(), text.text.len());
        self.session.typing = Some(Typing {
            layer,
            from: 0,
            to: 0,
            burst,
            written: None,
            before,
            is_centered,
            aim: None,
            marks: Vec::new(),
        });
        self.mark(at.unwrap_or(0), at.unwrap_or(end));
        Ok(())
    }

    /// He is done. A text without letters goes away, and a new one leaves nothing to undo either.
    pub fn end_typing(&mut self) -> Result<(), EditError> {
        if self.store.is_dragging() {
            return Ok(());
        }
        let Some(typing) = self.session.typing.take() else { return Ok(()) };
        (self.session.letters, self.session.at_work) = (None, None);
        let owner = Thing::Layer(typing.layer);
        let Some(text) = styled(self.store.project(), owner) else { return Ok(()) };
        if self.is_shut(typing.layer) {
            return Ok(());
        }
        if !text.text.is_empty() {
            return if typing.is_centered { self.keep_centered(&typing) } else { Ok(()) };
        }
        if let Some(before) = typing.before.filter(|b| self.store.can_forget(*b, WHILE_NEW)) {
            let place = self.store.forget_since(before);
            self.show_after_undo(place.as_ref());
            return Ok(());
        }
        let frame = self.session.frame;
        self.store.edit("layer.delete", self.place(), |e| e.remove(&[owner], frame))?;
        self.tidy_timeline();
        Ok(())
    }

    /// He can no longer see where he writes. An empty text stays: it may be new, made where no viewer is open.
    pub fn leave_typing(&mut self) -> Result<(), EditError> {
        let owner = self.session.typing.as_ref().map(|t| Thing::Layer(t.layer));
        if owner.and_then(|o| styled(self.store.project(), o)).is_some_and(|text| !text.text.is_empty()) {
            return self.end_typing();
        }
        (self.session.typing, self.session.letters, self.session.at_work) = (None, None, None);
        Ok(())
    }

    /// When something else has happened to what he types in: it is gone, or he has picked something else.
    pub fn look_after_typing(&mut self) -> Result<(), EditError> {
        let Some(typing) = self.session.typing.clone() else { return Ok(()) };
        let comp = self.comp().filter(|c| c.layer(typing.layer).is_some());
        let is_open = comp.is_some_and(|c| c.layer(typing.layer).is_some_and(|l| !c.is_locked(l) && self.is_shown(l)));
        if !is_open || self.session.active != Some(typing.layer) || self.session.view_tool != ViewTool::Select {
            return self.end_typing();
        }
        let text = styled(self.store.project(), Thing::Layer(typing.layer)).unwrap_or_default().text.to_string();
        let steps = self.store.steps();
        let is_new_text = typing.marks.last().is_some_and(|last| last.text != text);
        let then = typing.marks.iter().find(|m| is_new_text && m.steps == steps && m.text == text);
        // Undo may have taken letters away.
        let (from, to) = then.map_or((typing.from, typing.to), |m| (m.from, m.to));
        self.set_marked(from, to);
        self.keep_mark(steps, text);
        Ok(())
    }

    /// The last one is always how it is now.
    fn keep_mark(&mut self, steps: usize, text: String) {
        let Some(typing) = &mut self.session.typing else { return };
        typing.marks.retain(|m| m.steps != steps);
        typing.marks.push(Mark { steps, text, from: typing.from, to: typing.to });
    }

    /// What he writes after this is a step of its own.
    pub fn rest_typing(&mut self) {
        let burst = self.next_burst();
        if let Some(typing) = &mut self.session.typing {
            typing.burst = burst;
        }
    }

    fn next_burst(&self) -> u64 {
        BURSTS | self.store.revision()
    }

    /// Marks from one place to another; the caret stands at the last.
    pub fn mark(&mut self, from: usize, to: usize) {
        self.set_marked(from, to);
        if let Some(typing) = &mut self.session.typing {
            typing.aim = None;
        }
    }

    fn set_marked(&mut self, from: usize, to: usize) {
        let Some(typing) = &mut self.session.typing else { return };
        let text = styled(self.store.project(), Thing::Layer(typing.layer)).unwrap_or_default();
        let on_border = |at: usize| (0..=at.min(text.text.len())).rev().find(|i| text.text.is_char_boundary(*i));
        (typing.from, typing.to) = (on_border(from).unwrap_or(0), on_border(to).unwrap_or(0));
        self.session.letters = Some(Letters { layer: typing.layer, range: typing.marked() });
    }

    /// The caret in the picture he sees, from its top to its bottom.
    pub fn caret_line(&self) -> Option<[Point; 2]> {
        let typing = self.session.typing.as_ref()?;
        let (caret, matrix) = (caret(&self.text_layout(typing.layer)?, typing.to), self.seen_matrix(typing.layer)?);
        Some([caret.top, caret.bottom].map(|y| matrix.point([caret.x, y])))
    }

    /// The corners of what lies behind the marked letters, in the picture he sees.
    pub fn marked_areas(&self) -> Vec<[Point; 4]> {
        let Some(typing) = self.session.typing.as_ref().filter(|t| t.from != t.to) else { return Vec::new() };
        let Some((layout, matrix)) = self.text_layout(typing.layer).zip(self.seen_matrix(typing.layer)) else {
            return Vec::new();
        };
        let corners = |r: Rect| corners(&matrix, [r.x0, r.y0, r.x1, r.y1]);
        marked_areas(&layout, &typing.marked()).into_iter().map(corners).collect()
    }

    /// For copy and cut.
    pub fn marked_text(&self) -> Option<String> {
        let typing = self.session.typing.as_ref()?;
        let text = styled(self.store.project(), Thing::Layer(typing.layer))?;
        text.text.get(typing.marked()).filter(|t| !t.is_empty()).map(str::to_owned)
    }

    pub fn type_in(&mut self, typed: Typed) -> Result<(), EditError> {
        let Some(typing) = self.session.typing.clone() else { return Ok(()) };
        let text = styled(self.store.project(), Thing::Layer(typing.layer)).ok_or(EditError::Missing("the text"))?;
        match typed {
            Typed::Write(words) => {
                let words = words.replace("\r\n", "\n").replace('\r', "\n");
                let words: String = words.chars().filter(|c| *c == '\n' || *c == '\t' || !c.is_control()).collect();
                self.write_over(&typing, &text, typing.marked(), &words)
            }
            Typed::Erase(step) => {
                let marked = typing.marked();
                let range = if marked.is_empty() {
                    let to = self.stepped(&typing, &text.text, step).0;
                    to.min(typing.to)..to.max(typing.to)
                } else {
                    marked
                };
                self.write_over(&typing, &text, range, "")
            }
            Typed::Go { step, marks } => {
                let marked = typing.marked();
                let (to, aim) = match step {
                    // Out of what is marked, to the side he goes.
                    CaretStep::Side { forward, by_word: false } if !marks && !marked.is_empty() => {
                        (if forward { marked.end } else { marked.start }, None)
                    }
                    _ => self.stepped(&typing, &text.text, step),
                };
                self.mark(if marks { typing.from } else { to }, to);
                if let Some(typing) = &mut self.session.typing {
                    typing.aim = aim;
                }
                Ok(())
            }
            Typed::All => {
                self.mark(0, text.text.len());
                Ok(())
            }
        }
    }

    /// Where the caret comes to, and where on the line it wants to be when it goes on up or down.
    fn stepped(&self, typing: &Typing, text: &str, step: CaretStep) -> (usize, Option<f64>) {
        let at = typing.to;
        let layout = || self.text_layout(typing.layer);
        match step {
            CaretStep::Side { forward, by_word } => (step_from(text, at, forward, by_word), None),
            CaretStep::TextEnd { forward } => (if forward { text.len() } else { 0 }, None),
            CaretStep::LineEnd { forward } => {
                let Some(layout) = layout() else { return (at, None) };
                let line = line_range(&layout, caret(&layout, at).line);
                (if forward { line.end } else { line.start }, None)
            }
            CaretStep::Line { down } => {
                let Some(layout) = layout() else { return (at, None) };
                let now = caret(&layout, at);
                let x = typing.aim.unwrap_or(now.x);
                let line = if down { Some(now.line + 1) } else { now.line.checked_sub(1) };
                let to = match line {
                    None => 0,
                    Some(line) if line >= layout.lines.len() => text.len(),
                    Some(line) => index_at(&layout, [x, 0.0], Some(line)),
                };
                (to, Some(x))
            }
        }
    }

    fn write_over(
        &mut self,
        typing: &Typing,
        text: &app_project::content::StyledText,
        range: Range<usize>,
        words: &str,
    ) -> Result<(), EditError> {
        if range.is_empty() && words.is_empty() {
            return Ok(());
        }
        let to = range.start + words.len();
        let new = Value::StyledText(Arc::new(replace(text, range, words)));
        let at = Address::layer(typing.layer, "text");
        self.store
            .edit_joined(TYPING, self.place(), Some(typing.burst), |e| e.change_value(&at, Frame(0), &new, false))?;
        if let Some(typing) = &mut self.session.typing {
            typing.written = Some(typing.burst);
        }
        self.mark(to, to);
        let text = styled(self.store.project(), Thing::Layer(typing.layer)).unwrap_or_default().text.to_string();
        self.keep_mark(self.store.steps(), text);
        Ok(())
    }

    /// Part of what he typed last, so undo takes both.
    fn keep_centered(&mut self, typing: &Typing) -> Result<(), EditError> {
        let off = self.off_center_of([typing.layer]);
        self.center_these(&off, TYPING, typing.written, false)
    }

    /// The text at a point of the picture, when `under` is one he may type in.
    pub fn open_text(&self, under: Option<LayerId>) -> Option<LayerId> {
        let (comp, layer) = (self.comp()?, under?);
        comp.layer(layer).filter(|l| l.kind == LayerKind::Text && !comp.is_locked(l)).map(|l| l.id)
    }
}
