//! Search over every command. The ONLY way to add effects.

use app_ui_kit::icons::of_command;
use app_ui_kit::search_box::{Found, Hit, SearchBox};
use app_ui_kit::{Desk, Ui};

#[derive(Default)]
pub struct Search {
    open: Option<SearchBox>,
}

impl Search {
    pub fn open(&mut self, ui: &Ui) {
        let at = ui.ctx().pointer_latest_pos().unwrap_or(ui.max_rect().center());
        self.open = Some(SearchBox::at(at));
    }

    pub fn show(&mut self, ui: &Ui, desk: &mut Desk) {
        let Some(open) = &mut self.open else { return };
        match open.show(ui.ctx(), |words| hits(desk, words)) {
            Found::Looking => {}
            Found::Closed => self.open = None,
            Found::Chosen(command) => {
                self.open = None;
                desk.run(&command);
            }
        }
    }
}

/// What can be done now first, then the best fit.
fn hits(desk: &Desk, words: &str) -> Vec<Hit> {
    let mut found: Vec<(u32, Hit)> = Vec::new();
    for command in desk.commands.iter().filter(|c| c.listed && c.id != "app.search") {
        let Some(score) = app_labels::find::score(&command.label_key(), words) else { continue };
        let why_not = desk.why_not(&command.id);
        let about = match (&why_not, command.id.strip_prefix("effect.")) {
            (Some(why), _) => app_labels::text(&format!("reason.{}", why.0)).to_owned(),
            (None, Some(kind)) => {
                let group = app_project::schema::item(app_project::Family::Effect, kind).map_or("", |i| i.category);
                app_labels::text(&format!("category.{group}")).to_owned()
            }
            _ => String::new(),
        };
        let grey = why_not.is_some();
        let hit = Hit {
            code: command.id.clone(),
            icon: of_command(&command.id),
            name: desk.name_of(&command.id),
            about,
            grey,
        };
        found.push((score, hit));
    }
    found.sort_by(|(a, x), (b, y)| x.grey.cmp(&y.grey).then(b.cmp(a)).then_with(|| x.name.cmp(&y.name)));
    found.into_iter().map(|(_, hit)| hit).collect()
}
