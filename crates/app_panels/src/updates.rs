//! New versions of the app: a round button at the far right of the top bar, and what hangs under it.

use app_commands::Notice;
use app_labels::{filled, text as label};
use app_ui_kit::buttons::{nav_row, round, switch, tip, word_button};
use app_ui_kit::dialog::under;
use app_ui_kit::icons::icon;
use app_ui_kit::paint::{bottom_line, frame, progress, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, UiBuilder, scroll, vec2};
use app_update::{Channel, Fault, Look, Note, Step, Updates};
use std::time::{SystemTime, UNIX_EPOCH};

const WIDTH: f32 = 340.0;
const LINE: f32 = 18.0;
/// More changes than this are only counted.
const MOST: usize = 3;
/// Seconds he has to say no before an update that comes by itself.
const WARNING: f64 = 3.0;
const HISTORY: f32 = 220.0;

#[derive(Default)]
pub struct UpdateButton {
    open: bool,
    history: bool,
    /// The build he has been told about, so it is said once.
    told: Option<String>,
    welcomed: bool,
    /// The build that comes by itself, and when.
    soon: Option<(String, f64)>,
    /// He said no to this one.
    stopped: Option<String>,
}

/// The hash as people write it.
fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

fn name_of(channel: Channel) -> &'static str {
    match channel {
        Channel::Stable => label("channel.stable"),
        Channel::Experimental => label("channel.experimental"),
    }
}

/// What went wrong with one version does not stop the next one from coming by itself.
fn is_in_the_way(look: &Look) -> bool {
    look.fault.as_ref().is_some_and(|f| !matches!(f, Fault::WentBack(_) | Fault::NotBuilt(_)))
}

/// How far it has come. Nobody knows how many parts a change will touch, so building comes nearer the end all the time.
fn share(step: Step) -> f32 {
    match step {
        Step::Idle | Step::Fetching => 0.0,
        Step::Downloading { done, all } => done as f32 / all.max(1) as f32,
        Step::Building { seconds, .. } => 1.0 - 1.0 / (1.0 + seconds as f32 / 15.0),
        Step::Verifying | Step::Restarting => 1.0,
    }
}

/// Seconds since 1970.
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn ago(then: u64, now: u64) -> String {
    let minutes = now.saturating_sub(then) / 60;
    match minutes {
        0 => label("time_ago.now").to_owned(),
        1..60 => filled("time_ago.minutes", &minutes.to_string()),
        60..1440 => filled("time_ago.hours", &(minutes / 60).to_string()),
        _ => filled("time_ago.days", &(minutes / 1440).to_string()),
    }
}

impl UpdateButton {
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Gives the room that is left for the rest of the bar.
    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk, bar: Rect) -> Rect {
        let look = desk.app.updates.look();
        if look.installed.is_none() {
            return bar;
        }
        self.tell(desk, &look);
        self.by_itself(ui, desk, &look);
        let size = tokens::TAB;
        let center = bar.right_center() - vec2(tokens::SPACE_2 + size / 2.0, 0.0);
        let rect = Rect::from_center_size(center, vec2(size, size));
        let (part, words) = match look.step {
            Step::Idle if look.next().is_some() => (None, "updates.update_available"),
            Step::Idle => (None, "updates.title"),
            step => (Some(share(step)), "updates.updating"),
        };
        let was_open = self.open;
        let state = (was_open, look.next().is_some(), part);
        let button = round(ui, ui.scope_id().with("updates"), rect, "command.app.updates", state);
        let clicked = tip(button, label(words), None).clicked();
        if self.open {
            let corner = rect.right_bottom() + vec2(0.0, tokens::SPACE_1);
            self.open = under(ui.ctx(), "updates", corner, WIDTH, |ui| self.inside(ui, &desk.app.updates, &look));
        }
        if clicked {
            self.open = !was_open;
        }
        bar.with_max_x(rect.left())
    }

    fn tell(&mut self, desk: &mut Desk, look: &Look) {
        let mut say = |label, about: &str| desk.app.notices.push(Notice::new(label, about.to_owned()));
        if look.is_first_time && !self.welcomed {
            self.welcomed = true;
            say("message.updated", look.installed.as_ref().map_or("", |(_, commit)| short(commit)));
        }
        let new = look.next().filter(|_| !look.is_switch()).map(|b| b.commit.clone());
        if new.is_some() && new != self.told {
            say("message.new_change", name_of(look.channel));
            self.told = new;
        }
    }

    /// Counts down, unless he is in the middle of something.
    fn by_itself(&mut self, ui: &Ui, desk: &Desk, look: &Look) {
        let app = &desk.app;
        let busy = app.session.playing || app.export.is_working() || app.store.is_dragging();
        let commit = look.next().map(|b| b.commit.clone()).filter(|_| look.may_come_by_itself());
        let commit = commit.filter(|_| !busy && look.step == Step::Idle && !is_in_the_way(look));
        let Some(commit) = commit.filter(|c| self.stopped.as_ref() != Some(c)) else {
            self.soon = None;
            return;
        };
        let time = ui.input(|i| i.time);
        ui.ctx().request_repaint_after_secs(0.2);
        match &self.soon {
            Some((soon, at)) if *soon == commit => {
                if time >= *at {
                    self.soon = None;
                    self.open = false;
                    app.updates.update();
                }
            }
            _ => {
                self.soon = Some((commit, time + WARNING));
                self.open = true;
            }
        }
    }

    fn inside(&mut self, ui: &mut Ui, updates: &Updates, look: &Look) {
        let mut rows = Rows { ui };
        rows.space(tokens::SPACE_1);
        let head = rows.row(tokens::CONTROL_SMALL);
        rows.words(head, Align2::LEFT_CENTER, label("updates.title"), Type::MenuStrong, true);
        let checked = match look.checked {
            _ if look.checking => label("updates.checking").to_owned(),
            Some(at) => filled("updates.checked", &ago(at, now())),
            None => String::new(),
        };
        rows.words(head, Align2::RIGHT_CENTER, &checked, Type::Label, false);
        rows.space(tokens::SPACE_1);
        if look.step == Step::Idle {
            channels(&mut rows, updates, look);
        }
        if let Some(fault) = &look.fault {
            fault_box(&mut rows, updates, look, fault);
        }
        match (look.step, &self.soon) {
            (Step::Idle, Some((commit, at))) => {
                let left = (at - rows.ui.input(|i| i.time)).ceil().max(0.0);
                let line = rows.row(tokens::CONTROL_SMALL);
                rows.words(line, Align2::LEFT_CENTER, &filled("updates.soon", &left.to_string()), Type::Menu, true);
                if rows.button("updates.stop", false) {
                    self.stopped = Some(commit.clone());
                }
            }
            // What can be done about it stands with what went wrong.
            (Step::Idle, None) if matches!(look.fault, Some(Fault::NotBuilt(_))) => {}
            (Step::Idle, None) => self.idle(&mut rows, updates, look),
            _ => {
                if updating(&mut rows, look) {
                    updates.cancel();
                    // Else it would come by itself again at once.
                    self.stopped = look.taking.as_ref().map(|b| b.commit.clone());
                }
            }
        }
        if look.step == Step::Idle {
            if look.channel == Channel::Experimental {
                let row = rows.row(tokens::TILE);
                rows.words(row, Align2::LEFT_CENTER, label("updates.automatic"), Type::Label, true);
                if switch(rows.ui, rows.ui.scope_id().with("automatic"), row.right_center(), look.automatic).clicked() {
                    updates.set_automatic(!look.automatic);
                }
            }
            self.history(&mut rows, look);
        }
        rows.space(tokens::SPACE_2);
    }

    fn idle(&mut self, rows: &mut Rows<'_>, updates: &Updates, look: &Look) {
        if look.next().is_none() {
            let line = rows.row(tokens::CONTROL);
            let none = look.newest.is_none() && look.checked.is_some();
            let words = if none { "updates.no_build" } else { "updates.up_to_date" };
            rows.words(line, Align2::LEFT_CENTER, label(words), Type::MenuStrong, true);
            if let Some(note) = look.newest.as_ref().and_then(|b| b.notes.first()) {
                rows.note(note, "");
            }
            if rows.button("updates.check", false) {
                updates.check();
            }
            return;
        }
        let notes = look.new_notes();
        if !look.is_switch() {
            let words = match notes.len() {
                1 => label("updates.one_new").to_owned(),
                n => filled("updates.many_new", &n.to_string()),
            };
            let line = rows.row(tokens::CONTROL);
            rows.words(line, Align2::LEFT_CENTER, &words, Type::MenuStrong, true);
        }
        for note in notes.iter().take(MOST) {
            let crashed = look.bad.contains(&note.commit);
            rows.note(note, if crashed { label("updates.crashed_last_time") } else { "" });
        }
        if notes.len() > MOST {
            let line = rows.row(tokens::CONTROL_SMALL);
            let more = filled("updates.older", &(notes.len() - MOST).to_string());
            rows.words(line, Align2::LEFT_CENTER, &more, Type::Label, false);
        }
        rows.space(tokens::SPACE_1);
        if rows.button(if look.is_switch() { "updates.switch" } else { "updates.update" }, true) {
            updates.update();
        }
        if rows.button("updates.not_now", false) {
            self.open = false;
        }
    }

    /// What was put in place before, the newest first.
    fn history(&mut self, rows: &mut Rows<'_>, look: &Look) {
        if look.history.is_empty() {
            return;
        }
        let row = rows.row(tokens::CONTROL_SMALL);
        let response = rows.ui.interact(row, rows.ui.scope_id().with("history"), Sense::click());
        rows.words(row, Align2::LEFT_CENTER, label("updates.history"), Type::Label, response.hovered());
        let sign = if self.history { "chevron_down" } else { "chevron_right" };
        let at = row.right_center() - vec2(tokens::ICON / 2.0, 0.0);
        icon(rows.ui.painter(), sign, at, tokens::ICON_SMALL, tokens::TEXT_MUTED);
        if response.clicked() {
            self.history = !self.history;
        }
        if !self.history {
            return;
        }
        let lines: usize = look.history.iter().map(|e| e.words.len() + 1).sum();
        let room = rows.row((lines as f32 * LINE + tokens::SPACE_2).min(HISTORY));
        let mut list = rows.ui.new_child(UiBuilder::new().max_rect(room.expand2(vec2(tokens::SPACE_3, 0.0))));
        list.shrink_clip_rect(room);
        let now = now();
        scroll::down(&mut list, "history", |ui| {
            let mut rows = Rows { ui };
            for entry in &look.history {
                let about =
                    format!("{} \u{b7} {} \u{b7} {}", ago(entry.at, now), name_of(entry.channel), short(&entry.commit));
                let line = rows.row(LINE);
                rows.words(line, Align2::LEFT_CENTER, &about, Type::Label, false);
                for words in &entry.words {
                    let line = rows.row(LINE);
                    rows.words(line, Align2::LEFT_CENTER, words, Type::Label, true);
                }
            }
        });
    }
}

fn channels(rows: &mut Rows<'_>, updates: &Updates, look: &Look) {
    let row = rows.row(tokens::CONTROL);
    let (left, right) = row.split_left_right_at_fraction(0.5);
    for (channel, rect) in Channel::ALL.into_iter().zip([left, right]) {
        let id = rows.ui.scope_id().with(channel.code());
        if nav_row(rows.ui, id, rect, name_of(channel), channel == look.channel).clicked() && channel != look.channel {
            updates.choose(channel);
        }
    }
    frame(rows.ui.painter(), row, tokens::RADIUS, tokens::border());
    rows.space(tokens::SPACE_1);
}

/// `true` = he wants it to stop.
fn updating(rows: &mut Rows<'_>, look: &Look) -> bool {
    let commit = look.taking.as_ref().map_or("", |b| short(&b.commit));
    let line = rows.row(tokens::CONTROL);
    rows.words(line, Align2::LEFT_CENTER, &filled("updates.updating_to", commit), Type::MenuStrong, true);
    let megabytes = |n: u64| (n / 1_000_000).to_string();
    let (step, words, about) = match look.step {
        Step::Downloading { done, all } => {
            let about = filled("updates.megabytes", &megabytes(done)).replacen("{}", &megabytes(all), 1);
            (1, "updates.downloading", about)
        }
        Step::Fetching => (1, "updates.fetching", String::new()),
        Step::Verifying => (2, "updates.verifying", String::new()),
        Step::Building { parts: 0, .. } => (2, "updates.building", String::new()),
        Step::Building { parts: 1, .. } => (2, "updates.building", label("updates.one_part").to_owned()),
        Step::Building { parts, .. } => (2, "updates.building", filled("updates.many_parts", &parts.to_string())),
        Step::Restarting | Step::Idle => (3, "updates.restarting", String::new()),
    };
    let bar = rows.row(tokens::SPACE_3);
    progress(rows.ui.painter(), bar, share(look.step));
    let line = rows.row(tokens::CONTROL_SMALL);
    let said = if about.is_empty() { label(words).to_owned() } else { format!("{} \u{b7} {about}", label(words)) };
    rows.words(line, Align2::LEFT_CENTER, &said, Type::Label, true);
    rows.words(line, Align2::RIGHT_CENTER, &filled("updates.step", &step.to_string()), Type::Label, false);
    let can_stop = matches!(look.step, Step::Downloading { .. } | Step::Fetching | Step::Building { .. });
    can_stop && rows.button("updates.cancel", false)
}

fn fault_box(rows: &mut Rows<'_>, updates: &Updates, look: &Look, fault: &Fault) {
    let (words, about) = match fault {
        Fault::Offline => ("updates.offline", String::new()),
        Fault::Damaged => ("updates.damaged", String::new()),
        Fault::Disk => ("updates.disk", String::new()),
        Fault::NotBuilt(_) => {
            let installed = look.installed.as_ref().map_or("", |(_, commit)| short(commit));
            ("updates.not_built", filled("updates.still_on", installed))
        }
        Fault::WentBack(commit) => ("updates.went_back", filled("updates.went_back_from", short(commit))),
    };
    let line = rows.row(tokens::CONTROL);
    let edge = line.with_max_x(line.left() + 3.0).shrink2(vec2(0.0, tokens::SPACE_1));
    rows.ui.painter().rect_filled(edge, tokens::SQUARE, tokens::DANGER);
    rows.words(line.with_min_x(line.left() + tokens::SPACE_2), Align2::LEFT_CENTER, label(words), Type::Menu, true);
    if !about.is_empty() {
        let line = rows.row(tokens::CONTROL_SMALL);
        rows.words(line.with_min_x(line.left() + tokens::SPACE_2), Align2::LEFT_CENTER, &about, Type::Label, false);
    }
    if matches!(fault, Fault::NotBuilt(_)) {
        if look.finished.is_some() && rows.button("updates.take_finished", true) {
            updates.take_finished();
        }
        if rows.button("updates.try_again", false) {
            updates.update();
        }
        if rows.button("updates.show_log", false) {
            updates.show_log();
        }
    }
    if rows.button("updates.dismiss", false) {
        updates.dismiss();
    }
}

/// One thing under the other.
struct Rows<'a> {
    ui: &'a mut Ui,
}

impl Rows<'_> {
    fn space(&mut self, high: f32) {
        self.ui.add_space(high);
    }

    fn row(&mut self, high: f32) -> Rect {
        let (row, _) = self.ui.allocate_exact_size(vec2(self.ui.available_width(), high), Sense::hover());
        row.shrink2(vec2(tokens::SPACE_3, 0.0))
    }

    fn words(&self, place: Rect, align: Align2, words: &str, look: Type, bright: bool) {
        let color = if bright { tokens::TEXT } else { tokens::TEXT_MUTED };
        text_in(self.ui.painter(), place, align, words, look, color);
    }

    fn note(&mut self, note: &Note, more: &str) {
        let (words, about) = (self.row(LINE + 2.0), self.row(LINE + 2.0));
        self.words(words, Align2::LEFT_CENTER, &note.words, Type::Menu, true);
        let more = if more.is_empty() { String::new() } else { format!(" \u{b7} {more}") };
        let line = format!("{} \u{b7} {}{more}", short(&note.commit), ago(note.made, now()));
        self.words(about, Align2::LEFT_CENTER, &line, Type::Label, false);
        bottom_line(self.ui.painter(), about, tokens::border());
        self.space(tokens::SPACE_1);
    }

    fn button(&mut self, words: &str, strong: bool) -> bool {
        let row = self.row(tokens::CONTROL);
        self.space(tokens::SPACE_1);
        word_button(self.ui, self.ui.scope_id().with(words), row, label(words), strong).clicked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_is_told_as_people_do() {
        let times = [59, 60, 3599, 7200, 200_000].map(|s| ago(1_000_000 - s, 1_000_000));
        let min = |n: &str| filled("time_ago.minutes", n);
        assert_eq!(times[0], label("time_ago.now"));
        assert_eq!((&times[1], &times[2]), (&min("1"), &min("59")));
        assert_eq!(times[3], filled("time_ago.hours", "2"));
        assert_eq!(times[4], filled("time_ago.days", "2"));
        assert_eq!(ago(10, 5), label("time_ago.now"), "a clock that is wrong does no harm");
    }
}
