//! What is picked: a preview he can go through, and all that is known about it.

use super::menus::Which;
use super::{Media, quiet_icon, thumbs};
use app_commands::Entry;
use app_commands::media::{Column, bytes, profile_label, short_time};
use app_labels::{of, text};
use app_media::CopyState;
use app_project::{EntryKind, Thing};
use app_time::{Fps, Frame, format_timecode};
use app_ui_kit::buttons::{self, Button, tip};
use app_ui_kit::tokens::Type;
use app_ui_kit::{Align2, Color32, Desk, Rect, Sense, Ui, icons, paint, pos2, rename, scroll, tokens, vec2};
use std::path::Path;

#[derive(Default)]
pub struct Details {
    of: Option<Thing>,
    /// How far through it he is, 0 to 1.
    along: f32,
    playing: bool,
}

const NAME: f32 = 30.0;

impl Media {
    pub(super) fn details(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        let picked = &desk.app.session.media.picked;
        let picked: Vec<&Entry> = self.seen.all.iter().filter(|e| picked.contains(&e.thing)).collect();
        match picked.as_slice() {
            [] => quiet_icon(ui, rect, "panel_media", tokens::ICON),
            [one] => {
                let one = (*one).clone();
                scroll::down(ui, "one", |ui| self.one(ui, desk, &one));
            }
            several => scroll::down(ui, "several", |ui| sum(ui, several)),
        }
    }

    fn one(&mut self, ui: &mut Ui, desk: &mut Desk, entry: &Entry) {
        if self.details.of != Some(entry.thing) {
            self.details = Details { of: Some(entry.thing), ..Details::default() };
        }
        self.preview(ui, desk, entry);
        let name = room(ui, NAME);
        let inside = name.shrink2(vec2(tokens::SPACE_3, 0.0)).with_max_y(name.bottom() - tokens::SPACE_1);
        let sign = pos2(inside.left() + tokens::ICON / 2.0, inside.center().y);
        icons::icon(ui.painter(), thumbs::kind_icon(entry.kind), sign, tokens::ICON, tokens::TEXT);
        let words = inside.with_min_x(inside.left() + tokens::ICON + tokens::SPACE_2);
        rename::name(ui, desk, entry.thing, words, Type::MenuStrong, tokens::TEXT);

        let project = desk.app.store.project().clone();
        let view = desk.app.session.media.view.clone();
        let cell = |column| entry.cell(column, &project, &view);
        let label = |code: &'static str| of("media_column", code);
        if entry.item.is_some() {
            line(ui, label("source_name"), entry.source_name(), Type::Label);
        }
        line(ui, label("kind"), &cell(Column::Kind), Type::Label);
        line(ui, label("size"), &cell(Column::Size), Type::Number);
        let rate = cell(Column::Rate);
        let rate = if rate.is_empty() { rate } else { format!("{rate} {}", text("viewer.fps")) };
        line(ui, text("media.frame_rate"), &rate, Type::Number);
        let fps = entry.fps.unwrap_or(Fps::FPS_25);
        let length =
            if entry.seconds > 0.0 { format_timecode(fps.frame_at(entry.seconds), fps) } else { String::new() };
        line(ui, label("length"), &length, Type::Number);
        line(ui, label("format"), &cell(Column::Format), Type::Label);
        self.color(ui, desk, entry);
        if let Some(scene) = entry.item.as_ref().and_then(|i| i.scene.as_ref()) {
            line(ui, text("media.scene"), &scene.scene, Type::Label);
            line(
                ui,
                text("media.scene_camera"),
                scene.camera.as_deref().unwrap_or(text("media.scene_own_camera")),
                Type::Label,
            );
            line(ui, text("media.scene_pass"), of("scene_pass", scene.pass.code()), Type::Label);
        }
        if let Some(item) = &entry.item {
            if entry.kind != EntryKind::Audio {
                let alpha = if item.about.alpha { "media.yes" } else { "media.no" };
                line(ui, text("filter_value.alpha"), text(alpha), Type::Label);
            }
            line(ui, label("sound"), &cell(Column::Sound), Type::Label);
            line(ui, label("bytes"), &cell(Column::Bytes), Type::Number);
        }
        line(ui, label("added"), &cell(Column::Added), Type::Label);
        let bin = entry.filing.bin.map(|b| app_labels::media::bin_path(&project, b));
        line(ui, label("bin"), &bin.unwrap_or_else(|| text("media_place.no_bin").to_owned()), Type::Label);
        if let Some(item) = &entry.item {
            let (rect, value) = keyed(ui, label("file"), tokens::TEXT_MUTED);
            let short = paint::end_of(ui.painter(), &item.path, value.width(), Type::Label);
            paint::text_in(ui.painter(), value, Align2::RIGHT_CENTER, &short, Type::Label, tokens::TEXT);
            tip(ui.interact(rect, ui.scope_id().with("file"), Sense::hover()), &item.path, None);
            light_copy(ui, desk, Path::new(&item.path));
        }
        if entry.missing {
            missing(ui, desk);
        }
        if !entry.used_in.is_empty() {
            keyed(ui, text("media.used_in"), tokens::TEXT_MUTED);
        }
        for comp in &entry.used_in {
            let rect = ruled(ui, tokens::MEDIA_ROW);
            let row = ui.interact(rect, ui.scope_id().with(("used_in", comp)), Sense::click());
            let inside = rect.shrink2(vec2(tokens::SPACE_3, 0.0));
            let color = if row.hovered() { tokens::ACCENT } else { tokens::TEXT };
            let sign = inside.with_max_x(inside.left() + tokens::ICON);
            icons::icon_in(ui.painter(), "command.media.comp", sign, tokens::TEXT_MUTED);
            let words = inside.with_min_x(sign.right() + tokens::SPACE_2);
            let name = app_labels::thing(&project, Thing::Comp(*comp));
            paint::text_in(ui.painter(), words, Align2::LEFT_CENTER, &name, Type::Label, color);
            if row.clicked() {
                desk.app.open_comp(*comp);
            }
        }
    }

    fn preview(&mut self, ui: &mut Ui, desk: &mut Desk, entry: &Entry) {
        let wide = ui.available_width() - 2.0 * tokens::SPACE_2;
        let height = (wide * 9.0 / 16.0).round();
        let whole = room(ui, tokens::SPACE_2 + height);
        let picture = Rect::from_min_size(whole.min + vec2(tokens::SPACE_2, tokens::SPACE_2), vec2(wide, height));
        let has_time = thumbs::has_time(entry);
        let state = &mut self.details;
        let over = ui.interact(picture, ui.scope_id().with("preview"), Sense::click_and_drag());
        let pointer = over.interact_pointer_pos().or(over.hover_pos()).filter(|_| has_time && !state.playing);
        if let Some(at) = pointer {
            state.along = ((at.x - picture.left()) / picture.width()).clamp(0.0, 1.0);
        }
        if state.playing {
            let far = ui.input(|i| i.stable_dt) / entry.seconds as f32;
            state.along = if state.along + far >= 1.0 { 0.0 } else { state.along + far };
            ui.ctx().request_repaint();
        }
        let shown = has_time && (state.playing || state.along > 0.0);
        thumbs::picture(ui.painter(), desk, entry, picture, shown.then_some(state.along));
        if entry.missing {
            thumbs::missing_sign(ui.painter(), picture);
        }
        paint::frame(ui.painter(), picture, tokens::RADIUS, tokens::border());
        if !has_time {
            return;
        }
        let bar = room(ui, tokens::CONTROL).shrink2(vec2(tokens::SPACE_2, 0.0));
        let small = vec2(tokens::CONTROL_SMALL, tokens::CONTROL_SMALL);
        let play = Align2::LEFT_CENTER.align_size_within_rect(small, bar);
        let icon = if state.playing { "pause" } else { "play" };
        if Button::new(icon).show(ui, ui.scope_id().with("play"), play).clicked() {
            state.playing = !state.playing;
        }
        let fps = entry.fps.unwrap_or(Fps::FPS_25);
        let end = fps.frame_at(entry.seconds);
        let now = Frame((f64::from(state.along) * end.0 as f64).floor() as i64);
        let at = pos2(play.right() + tokens::SPACE_2, bar.center().y);
        paint::text(ui.painter(), at, Align2::LEFT_CENTER, format_timecode(now, fps), Type::Number, tokens::TEXT);
        let (at, words) = (bar.right_center(), format_timecode(end, fps));
        paint::text(ui.painter(), at, Align2::RIGHT_CENTER, words, Type::Number, tokens::TEXT_MUTED);
    }

    fn color(&mut self, ui: &mut Ui, desk: &mut Desk, entry: &Entry) {
        let name = text("media_column.color");
        let Some(item) = &entry.item else { return line(ui, name, entry.color_text(), Type::Label) };
        if entry.kind == EntryKind::Audio {
            return;
        }
        let (rect, value) = keyed(ui, name, tokens::TEXT_MUTED);
        let name = profile_label(item.color().0.code);
        let id = ui.scope_id().with("color");
        let wide = paint::width(ui.painter(), name, Type::LabelStrong) + tokens::ICON + tokens::SPACE_2;
        let field = value.with_min_x((value.right() - wide).max(value.left()));
        if buttons::dropdown(ui, id, field, name).clicked() {
            self.menus.open(ui.ctx(), Which::Colors, pos2(field.left(), rect.bottom()));
        }
        if item.color().0.is_bright() {
            let (_, value) = keyed(ui, text("media.soft_highlights"), tokens::TEXT_MUTED);
            let soft = item.color.soft_highlights;
            let end = value.right_center();
            if buttons::switch(ui, ui.scope_id().with("soft"), end, soft).clicked() {
                let done = desk.app.soften_highlights(!soft);
                desk.check(done);
            }
        }
    }
}

/// How far the light copy is that plays instead of a heavy film.
fn light_copy(ui: &mut Ui, desk: &Desk, path: &Path) {
    let (words, color): (String, Color32) = match desk.app.files.copy_state(path) {
        CopyState::Unknown | CopyState::NotNeeded => return,
        CopyState::Waiting => (text("media.copy_waiting").to_owned(), tokens::TEXT),
        CopyState::Making(part) => {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            (format!("{} %", (part * 100.0).floor()), tokens::TEXT)
        }
        CopyState::Ready(_) => (text("media.copy_ready").to_owned(), tokens::TEXT),
        CopyState::Failed(why) => (text(why.code()).to_owned(), tokens::DANGER),
    };
    let (_, value) = keyed(ui, text("media.light_copy"), tokens::TEXT_MUTED);
    paint::text_in(ui.painter(), value, Align2::RIGHT_CENTER, &words, Type::Label, color);
}

fn missing(ui: &mut Ui, desk: &mut Desk) {
    let rect = ruled(ui, tokens::CONTROL);
    let inside = rect.shrink2(vec2(tokens::SPACE_3, 0.0));
    let words = text("media_place.missing");
    paint::text_in(ui.painter(), inside, Align2::LEFT_CENTER, words, Type::Label, tokens::DANGER);
    let name = text("in_menu.media.relink");
    let wide = paint::width(ui.painter(), name, Type::LabelStrong) + 2.0 * tokens::SPACE_2;
    let button = Align2::RIGHT_CENTER.align_size_within_rect(vec2(wide, tokens::CONTROL_SMALL), inside);
    if buttons::word_tab(ui, ui.scope_id().with("relink"), button, name, false).clicked() {
        desk.run("media.relink");
    }
}

/// Several at once: how many of each, how long and how large together.
fn sum(ui: &mut Ui, all: &[&Entry]) {
    let top = room(ui, 2.0 * tokens::SPACE_3 + tokens::ICON);
    let at = pos2(top.left() + tokens::SPACE_3, top.center().y);
    let number = paint::text(ui.painter(), at, Align2::LEFT_CENTER, all.len(), Type::Number, tokens::TEXT);
    let at = pos2(number.right() + tokens::SPACE_1, top.center().y);
    paint::text(ui.painter(), at, Align2::LEFT_CENTER, text("media.items"), Type::Menu, tokens::TEXT);
    for kind in EntryKind::ALL {
        let count = all.iter().filter(|e| e.kind == kind).count();
        if count > 0 {
            line(ui, of("media_kind", kind.code()), &count.to_string(), Type::Number);
        }
    }
    let length = short_time(all.iter().map(|e| e.seconds).sum());
    line(ui, text("media_column.length"), &length, Type::Number);
    let size = all.iter().filter_map(|e| e.item.as_ref()).map(|i| i.about.bytes).sum();
    line(ui, text("media_column.bytes"), &bytes(size), Type::Number);
}

fn room(ui: &mut Ui, height: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover()).0
}

/// A row with a line over it.
fn ruled(ui: &mut Ui, height: f32) -> Rect {
    let rect = room(ui, height);
    paint::bottom_line(ui.painter(), rect.with_max_y(rect.top() + tokens::HAIRLINE), tokens::border());
    rect
}

/// A row with a name to the left. Gives the row and the room for what it says.
fn keyed(ui: &mut Ui, name: &str, color: Color32) -> (Rect, Rect) {
    let rect = ruled(ui, tokens::MEDIA_ROW);
    let inside = rect.shrink2(vec2(tokens::SPACE_3, 0.0));
    let key = inside.with_max_x(inside.left() + tokens::MEDIA_KEYS);
    paint::text_in(ui.painter(), key, Align2::LEFT_CENTER, name, Type::Label, color);
    (rect, inside.with_min_x(key.right() + tokens::SPACE_2))
}

/// Nothing to say = no row.
fn line(ui: &mut Ui, name: &str, words: &str, look: Type) {
    if !words.is_empty() {
        let (rect, value) = keyed(ui, name, tokens::TEXT_MUTED);
        paint::text_in(ui.painter(), value, Align2::RIGHT_CENTER, words, look, tokens::TEXT);
        if paint::width(ui.painter(), words, look) > value.width() {
            tip(ui.interact(rect, ui.scope_id().with(("line", name)), Sense::hover()), words, None);
        }
    }
}
