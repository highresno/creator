use crate::keys::Panel;
use crate::{App, Need, Reason};
use app_project::EditError;

/// What happens when several layers are picked. Everybody must choose, so nobody forgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActsOn {
    /// It changes no picked layer: it is about something else, or makes something new of all of them.
    NotLayers,
    /// The same on every picked layer that is not locked, in one undo step.
    AllSelected,
    /// What is changed is shared: every layer that uses it follows, picked or not, in one undo step.
    AllUsers,
    /// It changes the comp itself, and the layers that have to follow do so in the same undo step.
    WholeComp,
    /// On all of something else that is picked, and what.
    Picked(&'static str),
    /// Really only for one, and why.
    One(&'static str),
}

pub type Run = Box<dyn Fn(&mut App) -> Result<(), EditError> + Send + Sync>;

pub struct Command {
    /// Code name, `family.verb`. Stable for ever: it is in key settings and tests. The words are in `app_labels`.
    pub id: String,
    pub needs: Need,
    pub acts_on: ActsOn,
    pub run: Run,
    /// In search. Not for what is only there for a key.
    pub listed: bool,
    /// Nothing would be seen of it when this panel is not on the screen.
    pub panel: Option<Panel>,
    /// What must be true too, for a whole family of commands.
    pub also: Option<Check>,
}

/// Why it would do nothing now.
pub type Check = fn(&App) -> Result<(), Reason>;

/// Why a command did not run.
#[derive(Debug, Clone, PartialEq)]
pub enum Refused {
    Unknown,
    /// It is grey now.
    Grey(Reason),
    /// It tried and the project said no. That is a fault in the app: a command that can not run must be grey.
    Failed(EditError),
}

impl Command {
    pub fn new(
        id: impl Into<String>,
        needs: Need,
        acts_on: ActsOn,
        run: impl Fn(&mut App) -> Result<(), EditError> + Send + Sync + 'static,
    ) -> Self {
        Self { id: id.into(), needs, acts_on, run: Box::new(run), listed: true, panel: None, also: None }
    }

    /// Only changes what is seen, never the project, so it can not fail.
    pub fn looks(id: impl Into<String>, needs: Need, run: impl Fn(&mut App) + Send + Sync + 'static) -> Self {
        Self::new(id, needs, ActsOn::NotLayers, move |app| {
            run(app);
            Ok(())
        })
    }

    pub fn only_a_key(self) -> Self {
        Self { listed: false, ..self }
    }

    /// Grey while that panel is not on the screen.
    pub fn in_panel(self, panel: Panel) -> Self {
        Self { panel: Some(panel), ..self }
    }

    pub fn when_also(self, check: Check) -> Self {
        Self { also: Some(check), ..self }
    }

    /// Where its name is in `app_labels`. An effect is added by its own name.
    pub fn label_key(&self) -> String {
        if self.id.starts_with("effect.") { self.id.clone() } else { format!("command.{}", self.id) }
    }
}
