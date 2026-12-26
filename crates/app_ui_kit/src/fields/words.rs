//! A line of words, and a folder: that one is chosen in the window for files.

use super::{Field, follows, put, touched};
use crate::buttons::{small_dropdown, tip};
use crate::{Desk, text_input, tokens};
use app_project::Value;
use egui::{Id, Rect, Response, Ui, vec2};
use std::path::{Path, PathBuf};

/// Gives where it begins.
pub(super) fn words(ui: &mut Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, now: &str) -> f32 {
    let high = tokens::CONTROL_SMALL.min(rect.height());
    let place = Rect::from_center_size(rect.center(), vec2(rect.width(), high));
    let (response, typed) = text_input::field(ui, field.id, place, now);
    if let Some(response) = response {
        touched(ui, desk, field, &response, None);
    }
    if let Some(typed) = typed {
        put(desk, field, false, Value::Text(typed.into()));
    }
    place.left()
}

pub(super) fn folder(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, now: &str) -> f32 {
    let response = folder_button(ui, desk, field.id, rect, now);
    touched(ui, desk, field, &response, None);
    if response.clicked() {
        if follows(desk, field.at) {
            desk.say("reason.follows_another");
        } else {
            let all = desk.app.same_value(field.at);
            desk.app.choose_folder(all);
        }
    }
    response.rect.left()
}

/// What the folder is called, and all of its path when the pointer rests on it. Until he has chosen one it is the one
/// films go to.
pub fn folder_button(ui: &Ui, desk: &Desk, id: Id, rect: Rect, now: &str) -> Response {
    let usual = || desk.app.export.choice.folder.clone().unwrap_or_default();
    let folder = if now.is_empty() { usual() } else { PathBuf::from(now) };
    tip(small_dropdown(ui, id, rect, &name_of(&folder)), &folder.display().to_string(), None)
}

/// A drive has no name but its path.
fn name_of(folder: &Path) -> String {
    folder.file_name().map_or_else(|| folder.display().to_string(), |n| n.to_string_lossy().into_owned())
}
