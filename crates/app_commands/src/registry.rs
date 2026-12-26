use crate::{App, Command, Reason, Refused};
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
        crate::add_cmds::commands(),
        crate::arrange_cmds::commands(),
        crate::clip_cmds::commands(),
        crate::comp_cmds::commands(),
        crate::routes::commands(),
        crate::assets::commands(),
        crate::cutouts::commands(),
        crate::edit_cmds::commands(),
        crate::export::commands(),
        crate::expose_cmds::commands(),
        crate::file_cmds::commands(),
        crate::gaps::commands(),
        crate::guide_cmds::commands(),
        crate::group_cmds::commands(),
        crate::key_cmds::commands(),
        crate::ease_cmds::commands(),
        crate::layer_cmds::commands(),
        crate::scenes::commands(),
        crate::space_cmds::commands(),
        crate::speed_cmds::commands(),
        crate::fade_cmds::commands(),
        crate::layout_cmds::commands(),
        crate::marker_cmds::commands(),
        crate::mask_cmds::commands(),
        crate::media_cmds::commands(),
        crate::name_cmds::commands(),
        crate::nodes::commands(),
        crate::paint_cmds::commands(),
        crate::part_cmds::commands(),
        crate::preferences::commands(),
        crate::place_cmds::commands(),
        crate::render::commands(),
        crate::shape_cmds::commands(),
        crate::text_cmds::commands(),
        crate::time_cmds::commands(),
        crate::mode::commands(),
        crate::timeline_cmds::commands(),
        crate::track_cmds::commands(),
        crate::traces::commands(),
        crate::surveys::commands(),
        crate::nudge::commands(),
        crate::value_cmds::commands(),
        crate::view_cmds::commands(),
        crate::view_tools::commands(),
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
        let (command, before) = (self.check(id, app)?, app.store.made());
        (command.run)(app).map_err(Refused::Failed)?;
        if app.store.made() != before {
            app.store.moved_to(app.place());
        }
        Ok(())
    }

    fn check(&self, id: &str, app: &App) -> Result<&Command, Refused> {
        let command = self.get(id).ok_or(Refused::Unknown)?;
        // In the middle of a drag nothing else may happen: keys do not reach commands until it is let go or cancelled.
        if app.store.is_dragging() || app.session.hangs {
            return Err(Refused::Grey(Reason("busy")));
        }
        command.needs.check(app).map_err(Refused::Grey)?;
        command.also.map_or(Ok(()), |also| also(app)).map_err(Refused::Grey)?;
        command.also.map_or(Ok(()), |also| also(app)).map_err(Refused::Grey)?;
        if let Some(panel) = command.panel.filter(|p| app.layout.is_away(*p)) {
            return Err(Refused::Grey(Reason(panel.not_open())));
        }
        Ok(command)
    }
}

#[cfg(test)]
mod tests {
    use super::all;
    use crate::Command;
    use std::collections::BTreeSet;

    #[test]
    fn no_two_commands_share_a_name() {
        let mut ids: Vec<_> = all().into_iter().map(|c| c.id).collect();
        let count = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), count);
    }

    /// The keys he sets, what he has pinned and what he used last are kept by code name.
    #[test]
    fn a_command_that_has_been_built_keeps_its_code_name() {
        let now: BTreeSet<_> = all().iter().map(Command::label_key).collect();
        let rows = include_str!("../../../reference/ledger.tsv").lines().map(|l| l.split('\t').collect::<Vec<_>>());
        let built = rows.filter(|r| r[0].starts_with("command.") && !["open", "dropped"].contains(&r[2]));
        let gone: Vec<_> = built.map(|r| r[0].to_owned()).filter(|id| !now.contains(id)).collect();
        assert!(gone.is_empty(), "code names never change, only labels.txt does. Put these back: {gone:?}");
    }
}
