use app_commands::{App, Pointed, Reason, Refused, Registry};
use app_project::EditError;

/// What every panel is handed: the project with what is picked, everything the app can do, and what is going on under
/// the pointer.
#[derive(Default)]
pub struct Desk {
    pub app: App,
    pub commands: Registry,
    /// What the pointer was on in the picture before this one, when all panels had said so.
    pub pointed_before: Pointed,
    /// He pulls a line to something (`whip`).
    pub pulling: bool,
    /// Texts for him, newest last. The window shows them and takes them away.
    pub messages: Vec<String>,
}

impl Desk {
    pub fn why_not(&self, command: &str) -> Option<Reason> {
        self.commands.why_not(command, &self.app)
    }

    /// Keys, menus, buttons and search all go through here.
    pub fn run(&mut self, command: &str) {
        match self.commands.run(command, &mut self.app) {
            Ok(()) => log::info!("ran {command}"),
            Err(Refused::Grey(why)) => log::info!("{command} is grey: {}", why.0),
            Err(why) => {
                log::error!("{command} failed: {why:?}");
                self.say("message.failed");
            }
        }
    }

    pub fn name_of(&self, command: &str) -> String {
        let key = self.commands.get(command).map_or_else(|| command.to_owned(), |c| c.label_key());
        app_labels::text(&key).to_owned()
    }

    /// For a change made straight from a panel. What the project refuses (a locked track) is said, never lost.
    pub fn check(&mut self, result: Result<(), EditError>) {
        match result {
            Ok(()) => {}
            Err(EditError::Locked) => self.say("reason.locked"),
            Err(why) => {
                log::error!("a change was refused: {why}");
                self.say("message.failed");
            }
        }
    }

    pub fn say(&mut self, label: &str) {
        self.messages.push(app_labels::text(label).to_owned());
    }
}
