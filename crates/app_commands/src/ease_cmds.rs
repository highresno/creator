//! Easing between the picked keyframes.

use crate::keys::Panel;
use crate::needs::when;
use crate::{ActsOn, App, Command, LayoutRequest, Need, Reason, ViewRequest};

pub fn commands() -> Vec<Command> {
    let keys = ActsOn::Picked("keyframes");
    vec![
        Command::new("key.hold", Need::Check(may_hold), keys, App::turn_hold),
        Command::new("ease.copy", Need::Check(App::can_ease), keys, |app| {
            app.copy_eases();
            Ok(())
        }),
        Command::new("ease.paste", Need::Check(may_paste), keys, App::paste_eases),
        Command::new("ease.reverse", Need::Check(may_reverse), keys, App::reverse_eases),
        Command::looks("ease.keep", Need::Check(App::can_ease), |app| {
            let now = app.eases_now().unwrap_or_default();
            app.shelf.eases.add(&now, None);
        }),
        Command::looks("ease.pick", Need::Check(App::can_ease), |app| {
            app.session.eased.picking = !app.session.eased.picking;
        }),
        Command::looks("ease.join", Need::Check(is_one_key), |app| {
            app.session.eased.joined = !app.session.eased.joined;
        }),
        Command::looks(
            "ease.open_panel",
            Need::Check(|a| when(!a.layout.is_seen(Panel::Easing), "already_shown")),
            |app| {
                app.requests.push(ViewRequest::Layout(LayoutRequest::Show(Panel::Easing)));
            },
        ),
    ]
}

fn may_hold(app: &App) -> Result<(), Reason> {
    app.can_ease()?;
    when(!app.holding().is_empty(), "no_next_keyframe")
}

fn may_paste(app: &App) -> Result<(), Reason> {
    app.can_ease()?;
    when(!app.copied_eases.is_empty(), "nothing_copied")?;
    when(app.can_paste_eases(), "already_so")
}

fn may_reverse(app: &App) -> Result<(), Reason> {
    app.can_ease()?;
    when(app.can_reverse_eases(), "already_so")
}

/// It is the way in and the way out of a key that are joined.
fn is_one_key(app: &App) -> Result<(), Reason> {
    app.can_ease()?;
    when(app.has_two_sides(), "no_single_keyframe")
}
