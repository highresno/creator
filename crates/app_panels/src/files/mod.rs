//! The window where he chooses files and places, instead of those of the system. What it knows is in `App::browse`.

mod face;
mod foot;
mod grid;
mod head;
mod keyboard;
mod large;
mod list;
mod menus;
mod shown;
mod side;

use app_browse::Trouble;
use app_labels::{filled, of, text};
use app_ui_kit::buttons::word_button;
use app_ui_kit::dialog::{Dialog, veil};
use app_ui_kit::panel::{divider, inside, pulled};
use app_ui_kit::tokens::Type;
use app_ui_kit::{Align2, Context, Desk, Pos2, Rect, Ui, icons, keys, landing, paint, pos2, rename, tokens, vec2};
use menus::Which;
use shown::{Boxed, Places};
use std::path::{Path, PathBuf};

const SIZE: [f32; 2] = [960.0, 620.0];
const HEAD: f32 = 36.0;
const FOOT: f32 = 44.0;
/// Dragged narrower than this the side closes.
const SIDE_CLOSES: f32 = 70.0;

/// The field he writes in, of those that share the keys with the files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Field {
    #[default]
    None,
    Search,
    Name,
}

/// What he drags to a folder or to the pins.
struct Carried {
    paths: Vec<PathBuf>,
    are_folders: bool,
    words: String,
    /// Let go in this picture.
    let_go: bool,
}

#[derive(Default)]
pub struct FilesWindow {
    pub dialog: Dialog,
    is_open: bool,
    /// The folder in the last picture. Another one begins at the top.
    folder: PathBuf,
    /// How far down he has scrolled.
    moved: f32,
    writes: Field,
    /// The keyboard goes there in the next picture.
    wanted: Field,
    /// The path he writes, and whether it is wrong.
    path: Option<(String, bool)>,
    menu: Option<Which>,
    carried: Option<Carried>,
    boxed: Option<Boxed>,
    /// A field for a new name was drawn in this picture.
    has_name_field: bool,
    /// Where the files stood in the last picture.
    places: Places,
    /// The file fills the window.
    is_large: bool,
}

impl FilesWindow {
    pub fn show(&mut self, ctx: &Context, desk: &mut Desk) {
        let Some(open) = &desk.app.browse.open else {
            if self.is_open {
                *self = Self { dialog: self.dialog, ..Self::default() };
                rename::drop_word(ctx);
            }
            return;
        };
        // He closes the app, and is asked about that first.
        if desk.app.stays.is_some() {
            return;
        }
        if !self.is_open {
            self.is_open = true;
            self.wanted = if open.what.ending().is_some() { Field::Name } else { Field::None };
        }
        if self.folder != open.folder() {
            self.folder = open.folder().to_path_buf();
            (self.moved, self.boxed) = (0.0, None);
            rename::drop_word(ctx);
        }
        let title = of("browse_title", open.what.code());
        veil(ctx, NAME);
        self.carry(ctx);
        self.leave_box(ctx, desk);
        self.keyboard(ctx, desk);
        if desk.app.browse.open.is_none() {
            return;
        }
        let mut dialog = self.dialog;
        let ((), stays) = dialog.show(ctx, NAME, title, SIZE.into(), |ui, body| self.inside(ui, desk, body));
        self.dialog = dialog;
        self.show_menus(ctx, desk);
        self.carried_along(ctx);
        if !stays {
            desk.app.browse.close();
        }
    }

    fn inside(&mut self, ui: &mut Ui, desk: &mut Desk, body: Rect) {
        let had_field = self.path.is_some() || rename::is_writing_word(ui.ctx());
        let (head, rest) = body.split_top_bottom_at_y(body.top() + HEAD);
        let (rest, foot) = rest.split_top_bottom_at_y(rest.bottom() - FOOT);
        let says = self.has_said(desk);
        let (rest, line) = rest.split_top_bottom_at_y(rest.bottom() - if says { tokens::CONTROL } else { 0.0 });
        let kept = &mut desk.app.browse.kept;
        let width = if kept.shows_side { kept.side_width } else { 0.0 };
        let (side, files) = rest.split_left_right_at_x(rest.left() + width.min(rest.width() / 2.0));
        if self.is_large && self.large(ui, desk, rest) {
            inside(ui, head, "head", |ui| self.head(ui, desk, head));
        } else {
            self.is_large = false;
            self.has_name_field = false;
            inside(ui, head, "head", |ui| self.head(ui, desk, head));
            if desk.app.browse.kept.shows_side {
                inside(ui, side, "side", |ui| self.side(ui, desk, side));
            }
            inside(ui, files, "files", |ui| self.files(ui, desk, files));
            if !self.has_name_field {
                rename::drop_word(ui.ctx());
            }
            Self::side_edge(ui, desk, files.with_max_x(files.left() + tokens::HAIRLINE));
        }
        paint::bottom_line(ui.painter(), head, tokens::border());
        if says {
            inside(ui, line, "said", |ui| Self::said(ui, desk, line));
        }
        inside(ui, foot, "foot", |ui| self.foot(ui, desk, foot));
        if had_field {
            // It was for the field: the window stays.
            keys::lets_go(ui.ctx());
        }
    }

    fn side_edge(ui: &Ui, desk: &mut Desk, edge: Rect) {
        let kept = &mut desk.app.browse.kept;
        if !kept.shows_side {
            return;
        }
        ui.painter().rect_filled(edge, tokens::SQUARE, tokens::border());
        let id = ui.scope_id().with("side_edge");
        let held = ui.ctx().is_being_dragged(id);
        let wide = pulled(&divider(ui, id, edge, held), kept.side_width, 1.0);
        if wide != kept.side_width {
            kept.shows_side = wide >= SIDE_CLOSES;
            let [least, most] = tokens::MEDIA_BINS;
            kept.side_width = wide.clamp(least, most);
        }
    }

    /// What stands in the middle when there are no files to show.
    fn nothing(ui: &Ui, room: Rect, icon: &str, words: &str, button: Option<&str>) -> bool {
        let center = room.center() - vec2(0.0, tokens::SPACE_6);
        icons::icon(ui.painter(), icon, center, tokens::ICON_EMPTY / 2.0, tokens::TEXT_MUTED);
        let line = Rect::from_center_size(center + vec2(0.0, tokens::TILE), vec2(room.width(), tokens::CONTROL));
        paint::text_in(ui.painter(), line, Align2::CENTER_CENTER, words, Type::Menu, tokens::TEXT_MUTED);
        let Some(words) = button else { return false };
        let size = vec2(foot::BUTTON + tokens::SPACE_4, tokens::CONTROL);
        let place = Rect::from_center_size(pos2(center.x, line.bottom() + tokens::SPACE_4), size);
        word_button(ui, ui.scope_id().with("nothing"), place, words, false).clicked()
    }

    fn trouble(ui: &Ui, desk: &mut Desk, room: Rect, why: Trouble) {
        let icon = if why == Trouble::Offline { "drive_offline" } else { "warning" };
        let words = desk.app.browse.open.as_ref().map(|o| shown::name_of(o.folder())).unwrap_or_default();
        let words = trouble_words(&words, why);
        if Self::nothing(ui, room, icon, &words, Some(text("browse.try_again"))) {
            desk.app.browse.look_again();
        }
    }
}

const NAME: &str = "files";

fn trouble_words(name: &str, why: Trouble) -> String {
    filled(&format!("file_trouble.{}", why.code()), name)
}

/// What he drags.
impl FilesWindow {
    fn carry(&mut self, ctx: &Context) {
        let Some(carried) = &mut self.carried else { return };
        if keys::cancelled(ctx) {
            self.carried = None;
            return;
        }
        carried.let_go = !ctx.input(|i| i.pointer.primary_down());
    }

    /// The files he holds over this place, which would take them in.
    fn over(&self, ui: &Ui, rect: Rect) -> Option<&Carried> {
        let at = ui.ctx().pointer_latest_pos().filter(|at| rect.intersect(ui.clip_rect()).contains(*at));
        self.carried.as_ref().filter(|_| at.is_some())
    }

    /// Files let go over a folder go into it.
    fn onto_folder(&mut self, ui: &Ui, desk: &mut Desk, rect: Rect, folder: &Path) {
        let takes = |c: &&Carried| c.paths.iter().all(|p| p != folder && p.parent() != Some(folder));
        if self.over(ui, rect).filter(takes).is_none() {
            return;
        }
        lit(ui, rect);
        if let Some(carried) = self.carried.take_if(|c| c.let_go) {
            desk.app.move_files_to(carried.paths, folder.to_path_buf());
        }
    }

    fn carried_along(&mut self, ctx: &Context) {
        let Some(carried) = &self.carried else { return };
        if carried.let_go {
            self.carried = None;
            return;
        }
        if let Some(at) = ctx.pointer_latest_pos() {
            let sign = if carried.are_folders { "bin" } else { "file" };
            landing::carried(&landing::over_all(ctx), at, sign, &carried.words);
        }
        ctx.request_repaint();
    }

    fn open_menu(&mut self, ctx: &Context, which: Which, at: Pos2) {
        self.menu = Some(which);
        menus::open(ctx, at);
    }
}

/// It will land here.
fn lit(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, tokens::RADIUS, tokens::faded(tokens::accent(), tokens::TINT));
    paint::frame(ui.painter(), rect, tokens::RADIUS, tokens::accent());
}
