//! The menu with label colours, for a layer, a node and whatever gets one later. Any colour comes from the ONE picker.

use crate::layer_menus::by_the_pointer;
use app_commands::App;
use app_project::EditError;
use app_ui_kit::menu::{self, Label};
use app_ui_kit::picker::{self, Answer, Asked};
use app_ui_kit::{Context, Desk, Id, Rect, Vec2, tokens};

/// By the pointer. `id` = whose colour.
pub fn open(ctx: &Context, id: Id) {
    menu::open(ctx, id, by_the_pointer(ctx), tokens::MENU_MIN_WIDTH);
}

/// Each picture. `now` = the colour it has, `set` = gives it another.
pub fn show(
    ctx: &Context,
    desk: &mut Desk,
    id: Id,
    now: Option<&str>,
    set: impl Fn(&mut App, Option<&str>) -> Result<(), EditError>,
) {
    menu::show(ctx, id, |m| {
        let done = match m.labels(now) {
            None => return,
            Some(Label::None) => set(&mut desk.app, None),
            Some(Label::Of(code)) => set(&mut desk.app, Some(code)),
            Some(Label::Own) => return own(ctx, id, now),
        };
        desk.check(done);
    });
    let picked = id.with("own");
    while let Some(answer) = picker::answer(ctx, picked) {
        match answer {
            Answer::Going(color) => ctx.data_mut(|d| {
                d.insert_temp(picked, color);
            }),
            Answer::Dropped => ctx.data_mut(|d| d.remove::<[f64; 4]>(picked)),
            Answer::Kept => {
                let Some(color) = ctx.data_mut(|d| d.remove_temp::<[f64; 4]>(picked)) else { continue };
                let done = set(&mut desk.app, Some(&picker::written(color)));
                desk.check(done);
            }
        }
    }
}

fn own(ctx: &Context, id: Id, now: Option<&str>) {
    let start = now.and_then(tokens::label).unwrap_or(tokens::ACCENT);
    let [r, g, b, _] = start.to_array().map(|n| f64::from(n) / 255.0);
    let anchor = Rect::from_min_size(by_the_pointer(ctx), Vec2::ZERO);
    let (id, title) = (id.with("own"), app_labels::text("step.label"));
    picker::open(ctx, &Asked { id, title, anchor, color: [r, g, b, 1.0], alpha: false, bright: false });
}
