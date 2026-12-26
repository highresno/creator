//! Fonts and letters: a value changed on the part of a text he has marked, a font with its styles, a font from a file,
//! and what the next new text begins with.

use crate::{App, FileRequest};
use app_path::{Form, set_form};
use app_project::content::StyledText;
use app_project::schema::AXIS;
use app_project::{Address, Edit, EditError, Expressions, LayerId, LayerKind, Project, Thing, Value};
use app_text::{FontStyle, set_style, style_value};
use app_time::Frame;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The letters he has marked while he types in a text. In bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letters {
    pub layer: LayerId,
    pub range: Range<usize>,
}

/// What a new solid and a new shape have from the last one, in `Shelf::last`.
const KEPT: &[&str] = &["solid_color", "fill", "fill_color", "stroke", "stroke_color", "stroke_width"];

/// The size a letter is read at follows its size, so no style sets it.
const FOLLOWS_SIZE: &str = "opsz";

pub(crate) fn styled(project: &Project, owner: Thing) -> Option<Arc<StyledText>> {
    match &project.prop(&Address::new(owner, "text"))?.base {
        Value::StyledText(text) => Some(Arc::clone(text)),
        _ => None,
    }
}

/// Gives the marked letters a value, `None` = as the rest. When they are all there is, the layer gets it instead, and
/// this says so with `true`.
fn write(
    e: &mut Edit<'_>,
    owner: Thing,
    range: &Range<usize>,
    param: &str,
    value: Option<&Value>,
) -> Result<bool, EditError> {
    let text = styled(e.project(), owner).ok_or(EditError::Missing("the text"))?;
    let all = range.start == 0 && range.end >= text.text.len();
    let new = set_style(&text, range.clone(), param, value.filter(|_| !all));
    if new != *text {
        e.change_value(&Address::new(owner, "text"), Frame(0), &Value::StyledText(new.into()), false)?;
    }
    Ok(all)
}

/// How a value is changed: on the layer, or on the letters he has marked.
pub struct Change {
    pub frame: Frame,
    pub auto_key: bool,
    pub letters: Option<Letters>,
    pub expressions: Option<Arc<dyn Expressions + Send + Sync>>,
}

impl Change {
    /// The marked letters, when it is about them.
    fn range(&self, project: &Project, at: &Address) -> Option<Range<usize>> {
        let letters = self.letters.as_ref().filter(|l| at.owner == Thing::Layer(l.layer) && !l.range.is_empty())?;
        project.spec(at).filter(|s| s.per_letter).map(|_| letters.range.clone())
    }

    pub fn make(&self, e: &mut Edit<'_>, at: &Address, new: impl Fn(&Value) -> Value) -> Result<(), EditError> {
        let layers = e.project().value(at, self.frame).ok_or(EditError::Missing("the value"))?;
        let Some(range) = self.range(e.project(), at) else {
            return self.put(e, at, &new(&layers));
        };
        let param = at.param.as_str();
        let text = styled(e.project(), at.owner);
        let own = text.as_ref().and_then(|t| style_value(t, range.start, param));
        let new = new(own.unwrap_or(&layers));
        let new = e.project().spec(at).and_then(|s| s.accept(&new)).ok_or(EditError::Missing("the value"))?;
        if write(e, at.owner, &range, param, Some(&new).filter(|n| **n != layers))? {
            self.put(e, at, &new)?;
        }
        Ok(())
    }

    pub fn put(&self, e: &mut Edit<'_>, at: &Address, new: &Value) -> Result<(), EditError> {
        // A shape that becomes a path gets its points, and the other way its size.
        if let (Thing::Item(shape), "form", Value::Choice(code)) = (at.owner, at.param.as_str(), new) {
            let form = Form::from_code(code);
            let code = self.expressions.as_deref().map(|e| e as &dyn Expressions);
            return set_form(e, shape, form, self.frame, code);
        }
        e.change_value(at, self.frame, new, self.auto_key)
    }

    pub fn reset(&self, e: &mut Edit<'_>, at: &Address) -> Result<(), EditError> {
        match self.range(e.project(), at) {
            Some(range) if !write(e, at.owner, &range, at.param.as_str(), None)? => Ok(()),
            _ => {
                let new = e.project().default_of(at).ok_or(EditError::Missing("the value"))?;
                self.put(e, at, &new)
            }
        }
    }

    pub fn font(&self, e: &mut Edit<'_>, at: &Address, style: &FontStyle) -> Result<(), EditError> {
        self.make(e, at, |_| Value::Font(style.font.clone().into()))?;
        for axis in style.font.axes.iter().filter(|a| a.tag != FOLLOWS_SIZE) {
            let to = style.axes.iter().find(|(tag, _)| *tag == axis.tag).map_or(axis.default, |(_, to)| *to);
            let (param, to) = (format!("{AXIS}{}", axis.tag), Value::Number(to));
            match self.range(e.project(), at) {
                Some(range) if !write(e, at.owner, &range, &param, Some(&to))? => {}
                _ => e.change_value(&Address::new(at.owner, &param), self.frame, &to, self.auto_key)?,
            }
        }
        Ok(())
    }
}

impl App {
    pub fn change(&self) -> Change {
        let session = &self.session;
        Change {
            frame: session.frame,
            auto_key: session.auto_key,
            letters: session.letters.clone(),
            expressions: self.expressions.clone(),
        }
    }

    /// What a field shows: the value on this frame, or that of the first of the letters he has marked.
    pub fn value_now(&self, at: &Address) -> Option<Value> {
        let project = self.store.project();
        let own = self.change().range(project, at).and_then(|range| {
            let text = styled(project, at.owner)?;
            style_value(&text, range.start, at.param.as_str()).cloned()
        });
        own.or_else(|| self.eval().value(at, self.now()?))
    }

    /// The font at `at` and on all picked texts, with the axes its style has. Part of a drag, so a list can show each
    /// font while the pointer is on it; `Store::end_drag` keeps it.
    pub fn drag_font(&mut self, at: &Address, style: &FontStyle) -> Result<(), EditError> {
        let change = self.change();
        self.drag_same(at, |e, at| change.font(e, at, style))
    }

    /// What the style is called that this font has now. `None` = its axes stand somewhere else than any style.
    pub fn font_style(&self, at: &Address) -> Option<String> {
        let Value::Font(font) = self.value_now(at)? else { return None };
        let face = self.fonts.face(&font).filter(|f| f.font.key == font.key && !f.styles.is_empty());
        let Some(face) = face else { return Some(font.style.clone()) };
        let axis = |tag: &str| Address::new(at.owner, &format!("{AXIS}{tag}"));
        let name = face.style_name(|a| self.value_now(&axis(&a.tag))?.number());
        name.map(str::to_owned)
    }

    /// He has chosen this value and is done with it: the next new text, solid or shape begins with the same.
    pub fn remember(&mut self, at: &Address) {
        if let Some(value) = self.value_now(at).filter(|_| KEPT.contains(&at.param.as_str())) {
            self.shelf.last.insert(at.param.as_str().to_owned(), value);
        }
        let Thing::Layer(layer) = at.owner else { return };
        let is_text = self.store.project().layer(layer).is_some_and(|l| l.kind == LayerKind::Text);
        if !is_text || self.change().range(self.store.project(), at).is_some() {
            return;
        }
        match (at.param.as_str(), self.value_now(at)) {
            ("font", Some(Value::Font(font))) => self.shelf.text_font = Some((*font).clone()),
            ("text_color", Some(Value::Color(color))) => self.shelf.text_color = Some(color),
            _ => {}
        }
    }

    /// Asks for a font file. What comes back goes to [`App::take_font`].
    pub(crate) fn ask_for_font(&mut self) {
        self.file_requests.push(FileRequest::ChooseFont);
    }

    /// The fonts in a file he has chosen: they are in every list from now on, also next time, and the picked texts get
    /// the first of them. `false` = it is no font.
    pub fn take_font(&mut self, file: &Path, bytes: Vec<u8>) -> Result<bool, EditError> {
        let (fonts, new) = self.fonts.with_file(bytes);
        let Some(first) = new.first() else { return Ok(false) };
        self.use_fonts(Arc::new(fonts));
        self.shelf.add_font_file(PathBuf::from(file));
        let style = self.fonts.plain_style(&first.family).filter(|s| s.font.key == first.key);
        let style =
            style.unwrap_or_else(|| FontStyle { name: first.style.clone(), font: first.clone(), axes: Vec::new() });
        let texts = self.target_values("font");
        if let Some(at) = texts.first() {
            self.drag_font(at, &style)?;
            self.store.end_drag()?;
            self.remember(at);
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    fn text(words: &str) -> (App, Address) {
        let mut app = App::default();
        Registry::default().run("text.new", &mut app).unwrap();
        let layer = app.session.active.unwrap();
        let text = StyledText { text: words.to_owned(), runs: Vec::new() };
        app.set_value(&Address::layer(layer, "text"), |_| Value::StyledText(text.clone().into())).unwrap();
        (app, Address::layer(layer, "text_color"))
    }

    fn mark(app: &mut App, range: Range<usize>) {
        let layer = app.session.active.unwrap();
        app.session.letters = Some(Letters { layer, range });
    }

    const RED: Value = Value::Color([1.0, 0.0, 0.0, 1.0]);

    #[test]
    fn marked_letters_change_alone_and_all_of_them_change_the_layer() {
        let (mut app, color) = text("One two");
        mark(&mut app, 0..3);
        app.set_value(&color, |_| RED).unwrap();
        assert_eq!(app.value_now(&color), Some(RED));
        assert_ne!(app.store.project().value(&color, Frame(0)), Some(RED));
        app.reset_value(&color).unwrap();
        assert_eq!(styled(app.store.project(), color.owner).unwrap().runs, []);
        mark(&mut app, 0..7);
        app.set_value(&color, |_| RED).unwrap();
        assert_eq!(app.store.project().value(&color, Frame(0)), Some(RED));
        assert_eq!(styled(app.store.project(), color.owner).unwrap().runs, []);
    }

    #[test]
    fn a_value_all_letters_share_is_the_layers_also_with_letters_marked() {
        let (mut app, color) = text("One two");
        mark(&mut app, 0..3);
        let line = Address::new(color.owner, "line_height");
        app.set_value(&line, |_| Value::Number(90.0)).unwrap();
        assert_eq!(app.store.project().value(&line, Frame(0)), Some(Value::Number(90.0)));
    }

    #[test]
    fn a_style_on_marked_letters_moves_only_their_axes() {
        let (mut app, color) = text("One two");
        let font = Address::new(color.owner, "font");
        let axis = Address::new(color.owner, "axis_wght");
        mark(&mut app, 4..7);
        let bold = app.fonts.styles("Magnus Sans").into_iter().find(|s| s.name == "Bold").unwrap();
        app.drag_font(&font, &bold).unwrap();
        app.store.end_drag().unwrap();
        assert_eq!(app.font_style(&font).as_deref(), Some("Bold"));
        assert_eq!(app.value_now(&axis), Some(Value::Number(700.0)));
        app.session.letters = None;
        assert_eq!(app.font_style(&font).as_deref(), Some("Regular"));
    }

    #[test]
    fn the_next_text_begins_as_the_last_one_ended() {
        let (mut app, color) = text("One");
        app.set_value(&color, |_| RED).unwrap();
        app.remember(&color);
        Registry::default().run("text.new", &mut app).unwrap();
        let next = Address::layer(app.session.active.unwrap(), "text_color");
        assert!(next != color && app.value_now(&next) == Some(RED));
    }

    #[test]
    fn a_new_text_is_in_his_own_font_and_one_from_before_keeps_its_own() {
        let (mut app, color) = text("One");
        let family = |app: &App| app.store.project().font_of(color.owner).unwrap().family.clone();
        assert_eq!(family(&app), "Magnus Sans");
        assert_eq!(app_project::content::Font::built_in().family, "Google Sans Flex", "what old files mean");
        let font = Address::new(color.owner, "font");
        let bold = app.fonts.styles("Google Sans Flex").into_iter().find(|s| s.name == "Bold").unwrap();
        app.drag_font(&font, &bold).unwrap();
        app.store.end_drag().unwrap();
        assert_eq!(family(&app), "Google Sans Flex");
    }

    #[test]
    fn a_file_that_is_no_font_changes_nothing() {
        let (mut app, _) = text("One");
        assert!(!app.take_font(Path::new("a.ttf"), b"no font".to_vec()).unwrap());
        assert!(app.shelf.font_files.is_empty());
    }
}
