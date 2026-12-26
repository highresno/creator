//! Values, keyframes, expressions, and values that follow others.

use super::{Done, Given, When, Work, said};
use crate::refs::written_address;
use crate::values::nearest;
use app_project::{Address, Driver, Handle, Swing, SwingKind, Thing, Value};
use app_text::FontStyle;
use app_time::Frame;
use serde::Deserialize;
use serde_json::Value as Json;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Set {
    on: String,
    values: Given,
    /// For a value that has keyframes: the frame that gets one.
    at: Option<When>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keys {
    value: String,
    keys: Vec<OneKey>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OneKey {
    at: When,
    to: Json,
    #[serde(default)]
    ease: Ease,
    /// From 0 to 1: how much of the time to the next keyframe the easing takes.
    strength: Option<f64>,
}

/// How the value moves at a keyframe.
#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Ease {
    #[default]
    Linear,
    /// It arrives softly.
    In,
    /// It leaves softly.
    Out,
    Both,
    /// It stays until the next one.
    Hold,
    /// On the way to the next one it swings past, or bounces.
    Spring,
    Bounce,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveKeys {
    value: String,
    by: When,
    /// These alone. None = all of them.
    at: Option<Vec<When>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoveKeys {
    value: String,
    at: Vec<When>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClearKeys {
    value: String,
    at: Option<When>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reset {
    value: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Code {
    value: String,
    code: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Follow {
    value: String,
    source: Option<String>,
    component: Option<u8>,
    source_component: Option<u8>,
}

const USUAL_STRENGTH: f64 = 0.33;

impl Work<'_, '_> {
    pub(super) fn value_at(&self, typed: &str) -> Result<Address, String> {
        self.names.address(self.edit.project(), typed)
    }

    /// The value as it was written, and a word to the AI when it could not be exactly that.
    fn asked(&mut self, at: &Address, given: &Json) -> Result<Value, String> {
        let project = self.edit.project();
        let spec = project.spec(at).ok_or("the value is gone")?;
        let value = self.read().value(given, &spec, project.prop(at).map(|p| &p.base))?;
        let note = nearest(at, &value, &spec);
        self.notes.extend(note);
        Ok(value)
    }

    pub(super) fn set_all(&mut self, owner: Thing, values: &Given, at: Option<&When>) -> Done {
        // A font goes first: it brings the values it has with it.
        let is_font = |(key, _): &(&String, &Json)| *key == "font";
        let first = values.iter().filter(is_font);
        for (key, given) in first.chain(values.iter().filter(|v| !is_font(v))) {
            let at_value = self.names.value_of(self.edit.project(), owner, key)?;
            self.set_one(&at_value, given, at)?;
        }
        Ok(())
    }

    fn set_one(&mut self, at: &Address, given: &Json, when: Option<&When>) -> Done {
        let value = self.asked(at, given)?;
        let prop = self.edit.project().prop(at).ok_or("the value is gone")?;
        let name = written_address(at);
        if prop.expression.as_ref().is_some_and(|e| e.enabled) || !prop.drivers.is_empty() {
            return Err(format!(
                "{name} is worked out by an expression or follows another value. Take that away first"
            ));
        }
        let frame = when.map(|w| self.at(w, at.owner)).transpose()?;
        match (prop.is_animated(), frame) {
            (true, Some(frame)) => return self.edit.set_key(at, frame, &value).map_err(said),
            (true, None) => {
                let frames: Vec<_> = prop.keys.iter().map(|k| k.frame.0.to_string()).collect();
                let frames = frames.join(", ");
                return Err(format!(
                    "{name} has keyframes at {frames}. Say in at which frame to set, use key, or take them away with \
                     clear_keys"
                ));
            }
            (false, _) => {}
        }
        if let Value::Font(font) = &value {
            let styles = self.fonts.styles(&font.family);
            let style = styles.into_iter().find(|s| s.name == font.style);
            let style =
                style.unwrap_or_else(|| FontStyle { name: String::new(), font: (**font).clone(), axes: vec![] });
            return self.how.font(self.edit, at, &style).map_err(said);
        }
        self.how.put(self.edit, at, &value).map_err(said)
    }

    fn frames(&self, all: &[When], about: Thing) -> Result<Vec<Frame>, String> {
        all.iter().map(|w| self.at(w, about)).collect()
    }
}

impl Set {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let owner = work.thing(&self.on)?;
        work.set_all(owner, &self.values, self.at.as_ref())
    }
}

impl Keys {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let at = work.value_at(&self.value)?;
        if self.keys.is_empty() {
            return Err("say which keyframes".to_owned());
        }
        for key in &self.keys {
            let (frame, value) = (work.at(&key.at, at.owner)?, work.asked(&at, &key.to)?);
            let strength = key.strength.unwrap_or(USUAL_STRENGTH);
            if !(0.0..=1.0).contains(&strength) {
                return Err("strength is from 0 to 1".to_owned());
            }
            work.edit.set_key(&at, frame, &value).map_err(said)?;
            let count = value.numbers().len().max(1);
            let soft = |on: bool| if on { vec![Handle { time: strength, value: 0.0 }; count] } else { Vec::new() };
            let prop = work.edit.prop(&at).map_err(said)?;
            if let Some(made) = prop.keys.iter_mut().find(|k| k.frame == frame) {
                made.hold = key.ease == Ease::Hold;
                made.after = soft(matches!(key.ease, Ease::Out | Ease::Both));
                made.before = soft(matches!(key.ease, Ease::In | Ease::Both));
                let kind = match key.ease {
                    Ease::Spring => Some(SwingKind::Spring),
                    Ease::Bounce => Some(SwingKind::Bounce),
                    _ => None,
                };
                made.swings = kind.map_or_else(Vec::new, |kind| vec![Some(Swing::new(kind)); count]);
            }
        }
        Ok(())
    }
}

impl MoveKeys {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let at = work.value_at(&self.value)?;
        let by = work.at(&self.by, at.owner)?;
        let these = self.at.as_ref().map(|all| work.frames(all, at.owner)).transpose()?;
        let prop = work.edit.prop(&at).map_err(said)?;
        let is_there = |f: &Frame| prop.key_at(*f).is_some();
        if !prop.is_animated() || !these.iter().flatten().all(is_there) {
            return Err(format!("{} has no keyframe there", self.value));
        }
        prop.move_keys(|k| these.as_ref().is_none_or(|t| t.contains(&k.frame)).then_some(k.frame + by));
        Ok(())
    }
}

impl RemoveKeys {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let at = work.value_at(&self.value)?;
        let frames = work.frames(&self.at, at.owner)?;
        work.edit.remove_keys(&at, |k| frames.contains(&k.frame)).map_err(said)
    }
}

impl ClearKeys {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let at = work.value_at(&self.value)?;
        let frame = work.at_or_now(self.at.as_ref(), at.owner)?;
        work.edit.clear_keys(&at, frame).map_err(said)
    }
}

impl Reset {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let at = work.value_at(&self.value)?;
        work.edit.reset_value(&at).map_err(said)
    }
}

impl Code {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let at = work.value_at(&self.value)?;
        let code = self.code.unwrap_or_default();
        if !code.trim().is_empty() {
            app_expr::check(&code).map_err(|fault| app_expr::fault_text(&fault))?;
        }
        app_expr::set(work.edit, &at, &code, None).map_err(said)?;
        let runner = work.expressions.clone();
        let moment = work.edit.project().comp_of(at.owner).map(|c| app_project::Moment::new(c.id, work.frame));
        if let (Some(runner), Some(moment)) = (&runner, moment) {
            let eval = app_project::Eval::new(work.edit.project()).with_expressions(runner.as_ref());
            // It may name something that is made later, so this is a word and not a refusal.
            if let Some(fault) = eval.fault(&at, moment) {
                let why = app_expr::fault_text(&fault);
                work.notes.push(format!("the expression on {} gives nothing now: {why}", self.value));
            }
        }
        Ok(())
    }
}

impl Follow {
    pub fn run(self, work: &mut Work<'_, '_>) -> Done {
        let at = work.value_at(&self.value)?;
        let Some(source) = &self.source else {
            // It keeps what it shows now.
            let shown = work.edit.project().value(&at, work.frame);
            let prop = work.edit.prop(&at).map_err(said)?;
            prop.drivers.clear();
            if let Some(shown) = shown.filter(|_| !prop.is_animated()) {
                prop.base = shown;
            }
            return Ok(());
        };
        let source = work.value_at(source)?;
        let driver = Driver { component: self.component, source, source_component: self.source_component };
        work.edit.add_driver(&at, driver).map_err(said)
    }
}
