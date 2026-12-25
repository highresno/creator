//! What must be made of the 3D scenes a comp shows: which frames of which scene, how far they are, and why one will not
//! come.

use app_labels::text as label;
use app_project::CompId;
use app_scenes::RunState;
use app_ui_kit::buttons::{tip, word_button};
use app_ui_kit::dialog::Opened;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Context, Desk, Rect, Sense, Ui, paint, scroll, vec2};

const SIZE: [f32; 2] = [620.0, 320.0];
const BUTTON: f32 = 116.0;
/// For how many are made.
const COUNT: f32 = 120.0;

#[derive(Default)]
pub struct ScenesWindow(pub Opened);

impl ScenesWindow {
    pub fn show(&mut self, ctx: &Context, desk: &mut Desk) {
        self.0.show(ctx, "scenes", label("scenes.title"), SIZE, |ui, body| inside(ui, desk, body));
    }
}

fn inside(ui: &mut Ui, desk: &mut Desk, body: Rect) {
    let Some(comp) = desk.app.session.comp else { return };
    let room = body.shrink(tokens::SPACE_2);
    let (list, end) = room.split_top_bottom_at_y(room.bottom() - tokens::TILE - tokens::SPACE_2);
    app_ui_kit::panel::inside(ui, list, "scene_list", |ui| {
        scroll::down(ui, "scene_list", |ui| rows(ui, desk, comp));
    });
    foot(ui, desk, comp, end.with_min_y(room.bottom() - tokens::TILE));
}

/// One row for each scene, wherever such a list is wanted.
pub fn rows(ui: &mut Ui, desk: &mut Desk, comp: CompId) {
    for state in desk.app.scene_list(comp).unwrap_or_default().iter() {
        let size = vec2(ui.available_width(), tokens::CONTROL + tokens::SPACE_1);
        let (rect, over) = ui.allocate_exact_size(size, Sense::hover());
        let rect = rect.with_max_y(rect.top() + tokens::CONTROL);
        ui.painter().rect_filled(rect, tokens::RADIUS_SMALL, tokens::surface_raised());
        let inside = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
        let (words, count) = inside.split_left_right_at_x(inside.right() - COUNT);
        let (name, frames) = words.split_left_right_at_x(words.center().x);
        let part = |place: Rect, text: &str, look| {
            let place = place.with_max_x(place.right() - tokens::SPACE_2);
            let painter = ui.painter().with_clip_rect(place.intersect(ui.clip_rect()));
            paint::text_in(&painter, place, Align2::LEFT_CENTER, text, look, tokens::TEXT);
        };
        let (called, numbers) = (name_of(state), numbers(state));
        part(name, &called, Type::LabelStrong);
        part(frames, &numbers, Type::Number);
        let all = state.run.frames.len();
        let (far, look, color) = match &state.fault {
            Some(why) => (label(why.code()).to_owned(), Type::Label, tokens::DANGER),
            None if !state.missing.is_empty() => (
                format!("{} \u{b7} {} / {all}", label("scenes.missing"), all - state.left),
                Type::Label,
                tokens::DANGER,
            ),
            None => (format!("{} / {all}", all - state.left), Type::Number, tokens::TEXT),
        };
        let painter = ui.painter().with_clip_rect(count.intersect(ui.clip_rect()));
        // A fault is longer than its room: it is read from its beginning.
        let align = if state.fault.is_some() { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER };
        paint::text_in(&painter, count, align, &far, look, color);
        if state.fault.is_none() && state.left > 0 && state.left < all {
            let bar = rect.with_min_y(rect.bottom() - tokens::HAIRLINE);
            paint::progress(ui.painter(), bar, (all - state.left) as f32 / all as f32);
        }
        let why = state.fault.as_ref().map(|f| [label(f.code()), f.about()].join(": "));
        let gone =
            (!state.missing.is_empty()).then(|| format!("{}: {}", label("scenes.missing"), state.missing.join(", ")));
        let whole = [state.run.file.display().to_string(), called, numbers].into_iter().chain(why).chain(gone);
        let whole = whole.collect::<Vec<_>>().join(" \u{b7} ");
        tip(over.with_new_rect(rect), &whole, None);
    }
}

/// The scene and the camera, by the names he gave them, and the passes when there are others than the picture.
fn name_of(state: &RunState) -> String {
    let camera = state.run.camera().map(|c| format!(" \u{b7} {c}")).unwrap_or_default();
    let passes: Vec<_> = state.run.passes.iter().map(|p| app_labels::of("scene_pass", p.code())).collect();
    let is_plain = state.run.passes.iter().all(|p| *p == app_project::ScenePass::Picture);
    let passes = if is_plain { String::new() } else { format!(" \u{b7} {}", passes.join(", ")) };
    format!("{}{camera}{passes}", state.run.scene())
}

/// `12–40, 60–75`, as he would type them where he renders.
fn numbers(state: &RunState) -> String {
    let one = |r: &std::ops::RangeInclusive<i64>| {
        if r.start() == r.end() { r.start().to_string() } else { format!("{}\u{2013}{}", r.start(), r.end()) }
    };
    state.run.ranges().iter().map(one).collect::<Vec<_>>().join(", ")
}

/// The frame the 3D program has been at for long, and how long: `Blender is at frame 12 · Room · 4:05`.
pub(crate) fn waits(desk: &Desk) -> Option<String> {
    let now = desk.app.scenes.waits_for()?;
    let frame = app_labels::filled("scenes.at_frame", &now.frame.to_string());
    Some(format!("{frame} \u{b7} {} \u{b7} {}", now.scene, crate::export::length(now.seconds)))
}

/// How many are left, and the button that makes them.
fn foot(ui: &Ui, desk: &mut Desk, comp: CompId, room: Rect) {
    let finals = desk.app.scenes.finals();
    let list = desk.app.scene_list(comp).unwrap_or_default();
    let left: usize = list.iter().map(|s| s.left).sum();
    let can_be_made = list.iter().any(app_scenes::RunState::can_be_made);
    let button = room.with_min_x(room.right() - BUTTON);
    let words = room.with_max_x(button.left() - tokens::SPACE_3);
    let press =
        |words: &str, strong| word_button(ui, ui.scope_id().with("make"), button, label(words), strong).clicked();
    if finals.waiting > 0 {
        // How long it has been at a frame is seen, also when nothing comes.
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
        let (far, bar) = words.split_top_bottom_at_y(words.bottom() - tokens::SPACE_2);
        let all = finals.waiting + finals.done + finals.failed;
        let far_text = [format!("{} / {all}", finals.done)].into_iter().chain(waits(desk)).collect::<Vec<_>>();
        let far_text = far_text.join(" \u{b7} ");
        paint::text_in(ui.painter(), far, Align2::LEFT_CENTER, &far_text, Type::Number, tokens::TEXT);
        paint::progress(ui.painter(), bar, finals.done as f32 / all as f32);
        if press("scenes.stop", false) {
            desk.app.stop_scenes();
        }
    } else if left > 0 {
        let far_text = format!("{left} {}", label("scenes.left"));
        paint::text_in(ui.painter(), words, Align2::LEFT_CENTER, &far_text, Type::Label, tokens::TEXT_MUTED);
        // What has something wrong with it is not made by asking once more: that must be put right first.
        let (words, command) = match can_be_made {
            true => ("scenes.make", "scene.make_all"),
            false => ("scenes.again", "scene.retry"),
        };
        if press(words, true) {
            desk.run(command);
        }
    }
}
