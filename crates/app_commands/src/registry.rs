use crate::{App, Command, Reason, Refused};
use crate::{
    add_cmds, edit_cmds, key_cmds, layer_cmds, paint_cmds, shape_cmds, text_cmds, time_cmds, view_cmds, view_tools,
};
use std::collections::BTreeMap;

/// The one list of commands. A new family is a new file with a `commands()` and a line in `all`.
pub struct Registry {
    commands: BTreeMap<String, Command>,
}

impl Default for Registry {
    fn default() -> Self {
        let commands = all().into_iter().map(|c| (c.id.clone(), c)).collect();
        Self { commands }
    }
}

fn all() -> Vec<Command> {
    let families = [
        add_cmds::commands(),
        edit_cmds::commands(),
        key_cmds::commands(),
        layer_cmds::commands(),
        paint_cmds::commands(),
        shape_cmds::commands(),
        text_cmds::commands(),
        time_cmds::commands(),
        view_cmds::commands(),
        view_tools::commands(),
    ];
    families.into_iter().flatten().collect()
}

impl Registry {
    pub fn iter(&self) -> impl Iterator<Item = &Command> {
        self.commands.values()
    }

    pub fn get(&self, id: &str) -> Option<&Command> {
        self.commands.get(id)
    }

    /// `None` = it can run now. The ONE answer for keys, menus, buttons and search.
    pub fn why_not(&self, id: &str, app: &App) -> Option<Reason> {
        match self.check(id, app) {
            Ok(_) => None,
            Err(Refused::Grey(why)) => Some(why),
            Err(_) => Some(Reason("unknown_command")),
        }
    }

    pub fn run(&self, id: &str, app: &mut App) -> Result<(), Refused> {
        let (command, before) = (self.check(id, app)?, app.store.revision());
        (command.run)(app).map_err(Refused::Failed)?;
        let made_a_step = app.store.revision() != before && app.store.next_redo().is_none();
        if made_a_step {
            app.store.moved_to(app.place());
        }
        Ok(())
    }

    fn check(&self, id: &str, app: &App) -> Result<&Command, Refused> {
        let command = self.get(id).ok_or(Refused::Unknown)?;
        // In the middle of a drag nothing else may happen: keys do not reach commands until it is let go or cancelled.
        if app.store.is_dragging() {
            return Err(Refused::Grey(Reason("busy")));
        }
        command.needs.check(app).map_err(Refused::Grey)?;
        Ok(command)
    }
}

#[cfg(test)]
mod tests {
    use super::all;

    #[test]
    fn no_two_commands_share_a_name() {
        let mut ids: Vec<_> = all().into_iter().map(|c| c.id).collect();
        let count = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), count);
    }
}
