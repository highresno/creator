//! What the keys do in the window for files.

use super::{Field, FilesWindow};
use app_commands::browse::Browse;
use app_commands::keys::FileKey;
use app_ui_kit::{Context, Desk, keys, rename};

impl FilesWindow {
    pub(super) fn keyboard(&mut self, ctx: &Context, desk: &mut Desk) {
        // A field that is only for one thing has all the keys.
        if self.path.is_some() || rename::is_writing_word(ctx) {
            return;
        }
        let (pressed, letters) = keys::in_files(ctx, self.writes != Field::None);
        if !letters.is_empty() && !self.is_large {
            let browse = &mut desk.app.browse;
            let typed = browse.open.as_ref().map_or("", |o| o.typed());
            browse.search(format!("{typed}{letters}"));
            self.wanted = Field::Search;
        }
        for key in pressed {
            self.press(desk, key);
        }
    }

    fn press(&mut self, desk: &mut Desk, key: FileKey) {
        let browse = &mut desk.app.browse;
        match key {
            FileKey::Close => self.escape(browse),
            FileKey::Open if self.writes == Field::Name => browse.accept(false),
            FileKey::Open => browse.enter_picked(),
            FileKey::Walk(..) if self.writes == Field::Name => {}
            FileKey::Walk(x, y) => {
                if let Some(next) = self.next(browse, x, y) {
                    browse.walk_to(next);
                }
            }
            FileKey::Look => self.is_large = !self.is_large && browse.at().is_some(),
            // These are about the files, which he does not see now.
            _ if self.is_large => {}
            FileKey::Back => browse.back(),
            FileKey::Forward => browse.forward(),
            FileKey::Up => browse.up(),
            FileKey::Path => self.write_path(browse),
            FileKey::Search => self.wanted = Field::Search,
            FileKey::PickAll => browse.pick_all(),
            FileKey::Rename => {
                if let Some(open) = &mut browse.open {
                    open.rename = open.picked.first().cloned().filter(|_| open.picked.len() == 1);
                }
            }
            FileKey::NewFolder => desk.app.new_folder(),
            FileKey::Delete => desk.app.delete_picked_files(),
        }
    }

    /// One thing at a time, and the window last.
    fn escape(&mut self, browse: &mut Browse) {
        let Some(open) = &mut browse.open else { return };
        if self.is_large {
            self.is_large = false;
        } else if open.asks.take().is_some() {
            // The question is gone, and nothing is deleted.
        } else if open.typed().is_empty() {
            browse.close();
        } else {
            browse.search(String::new());
        }
    }

    pub(super) fn write_path(&mut self, browse: &Browse) {
        self.path = browse.open.as_ref().map(|o| (o.folder().display().to_string(), false));
    }
}
