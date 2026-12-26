//! The real window with a real engine, driven like he would. No screen needed.

use egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, Rect, TouchPhase, pos2, vec2,
};
use egui_kittest::Harness;
use egui_wgpu::{WgpuSetup, WgpuSetupExisting};
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use video_app::{Window, graphics_setup};

/// Seconds between two pictures: two clicks after each other are one double-click, but not when it has settled.
const STEP: f32 = 0.09;

/// Only what will never come takes this long.
const LONGEST_WAIT: Duration = Duration::from_secs(240);

/// Kept to the end: drivers may fall over when they are loaded and let go of again by several tests at once.
static INSTANCE: OnceLock<wgpu::Instance> = OnceLock::new();

/// What the app itself asks for, on the instance all tests have in common.
fn graphics() -> WgpuSetup {
    let WgpuSetup::CreateNew(create) = graphics_setup().wgpu_setup else { panic!("the app makes its own") };
    // Not OpenGL: just being asked what it has, it falls over when several tests ask at once.
    let wanted = wgpu::InstanceDescriptor { backends: wgpu::Backends::PRIMARY, ..create.instance_descriptor };
    let instance = INSTANCE.get_or_init(|| wgpu::Instance::new(wanted)).clone();
    let wanted = wgpu::RequestAdapterOptions { power_preference: create.power_preference, ..Default::default() };
    let adapter = pollster::block_on(instance.request_adapter(&wanted)).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&(create.device_descriptor)(&adapter))).unwrap();
    WgpuSetup::Existing(WgpuSetupExisting { instance, adapter, device, queue })
}

pub struct Bench {
    pub harness: Harness<'static, Window>,
    held: Modifiers,
    /// The clipboard of the computer.
    pub clipboard: String,
}

impl Bench {
    /// As large as the pictures of the prototype in `reference/pictures`.
    pub fn open() -> Self {
        Self::open_in(None)
    }

    /// With his work kept in this folder.
    pub fn open_in(folder: Option<std::path::PathBuf>) -> Self {
        Self::open_as(folder, 1.0)
    }

    /// `scaling` = how large Windows draws everything: 1.5 is 150 %.
    pub fn open_as(folder: Option<std::path::PathBuf>, scaling: f32) -> Self {
        let builder = Harness::builder().with_size(vec2(1600.0, 900.0)).with_pixels_per_point(scaling);
        let builder = builder.with_step_dt(STEP).wgpu_setup(graphics());
        let harness = builder.build_eframe(|cc| Window::new(cc, folder).unwrap());
        Self { harness, held: Modifiers::NONE, clipboard: String::new() }
    }

    /// The window with these commands already run.
    pub fn with(commands: &[&str]) -> Self {
        let mut bench = Self::open();
        commands.iter().for_each(|c| bench.window().desk.run(c));
        bench.settle();
        bench
    }

    pub fn window(&mut self) -> &mut Window {
        self.harness.state_mut()
    }

    pub fn press(&mut self, x: f32, y: f32) {
        self.click(PointerButton::Primary, pos2(x, y));
    }

    pub fn click(&mut self, button: PointerButton, at: Pos2) {
        self.button(button, at, true);
        self.button(button, at, false);
        self.settle();
    }

    pub fn press_twice(&mut self, x: f32, y: f32) {
        let pos = pos2(x, y);
        self.point(x, y);
        for _ in 0..2 {
            for pressed in [true, false] {
                let (button, modifiers) = (PointerButton::Primary, Modifiers::NONE);
                self.harness.event(Event::PointerButton { pos, button, pressed, modifiers });
            }
        }
        self.settle();
    }

    /// What a double-click here asks the system for. It is taken before a window for files opens.
    pub fn asked_by_two_presses(&mut self, x: f32, y: f32) -> Vec<app_commands::FileRequest> {
        let pos = pos2(x, y);
        self.point(x, y);
        for pressed in [true, false, true, false] {
            let (button, modifiers) = (PointerButton::Primary, Modifiers::NONE);
            self.harness.event(Event::PointerButton { pos, button, pressed, modifiers });
        }
        let mut asked = Vec::new();
        for _ in 0..8 {
            self.harness.step();
            asked.append(&mut self.window().desk.app.file_requests);
        }
        asked
    }

    /// The menu of what is there.
    pub fn press_right(&mut self, x: f32, y: f32) {
        self.click(PointerButton::Secondary, pos2(x, y));
    }

    pub fn drag(&mut self, from: [f32; 2], to: [f32; 2]) {
        self.carry(from, to);
        self.let_go(to);
    }

    /// Takes hold and moves, but does not let go.
    pub fn carry(&mut self, from: [f32; 2], to: [f32; 2]) {
        let [from, to] = [from, to].map(|[x, y]| pos2(x, y));
        self.button(PointerButton::Primary, from, true);
        for step in 1..=4 {
            self.harness.event(Event::PointerMoved(from.lerp(to, step as f32 / 4.0)));
            self.harness.step();
        }
    }

    pub fn let_go(&mut self, [x, y]: [f32; 2]) {
        self.button(PointerButton::Primary, pos2(x, y), false);
        self.settle();
    }

    /// How much room the words of a label take, for what stands after them.
    pub fn wide(&self, label: &str, look: app_ui_kit::tokens::Type) -> f32 {
        let painter = self.harness.ctx.layer_painter(egui::LayerId::background());
        app_ui_kit::paint::width(&painter, app_labels::text(label), look)
    }

    /// How far to the right the tabs of the comps begin, after Edit and Composite.
    pub fn after_modes(&self) -> f32 {
        let most = app_ui_kit::tokens::MODE_TAB_MAX;
        let wide = |label| (self.wide(label, app_ui_kit::tokens::Type::Menu) + 24.0).min(most);
        wide("in_menu.mode.edit") + wide("in_menu.mode.composite") + app_ui_kit::tokens::SPACE_2
    }

    /// Every track in one row, also with several clips.
    pub fn close_tracks(&mut self) {
        let app = &mut self.window().desk.app;
        let tracks: Vec<_> = app.comp().into_iter().flat_map(|c| &c.tracks).map(|t| t.id).collect();
        app.open_tracks(&tracks, false);
        self.settle();
    }

    /// The middle of these words on the screen. The topmost, when they stand there more than once.
    pub fn find(&self, words: &str) -> Option<Pos2> {
        self.room_of(words).map(|room| room.center())
    }

    /// The room they take there.
    pub fn room_of(&self, words: &str) -> Option<Rect> {
        let shown = self.harness.output().shapes.iter().rev();
        shown.filter(|one| one.clip_rect.is_positive()).find_map(|one| match &one.shape {
            egui::Shape::Text(text) if text.galley.text() == words => Some(text.visual_bounding_rect()),
            _ => None,
        })
    }

    /// The same, for what stands in a column at the left.
    pub fn find_left_of(&self, words: &str, right: f32) -> Option<Pos2> {
        self.find_all_left_of(words, right).first().copied()
    }

    /// Every place where they stand there, the topmost first.
    pub fn find_all_left_of(&self, words: &str, right: f32) -> Vec<Pos2> {
        let shown = self.harness.output().shapes.iter().rev();
        let shown = shown.filter(|one| one.clip_rect.is_positive()).filter_map(|one| match &one.shape {
            egui::Shape::Text(text) if text.galley.text() == words => {
                Some(text.visual_bounding_rect().center()).filter(|at| at.x < right)
            }
            _ => None,
        });
        shown.collect()
    }

    /// The row with this label in the menu that stands open.
    pub fn choose(&mut self, label: &str) {
        let words = app_labels::text(label);
        let at = self.find(words).unwrap_or_else(|| panic!("{words} is not there"));
        self.press(at.x, at.y);
    }

    /// Ctrl, Alt or Shift, held until the next call.
    pub fn held(&mut self, modifiers: Modifiers) {
        self.harness.event(Event::ModifiersChanged(modifiers));
        self.held = modifiers;
    }

    pub fn button(&mut self, button: PointerButton, pos: Pos2, pressed: bool) {
        self.harness.event(Event::PointerMoved(pos));
        self.harness.step();
        self.harness.event(Event::PointerButton { pos, button, pressed, modifiers: self.held });
        self.harness.step();
    }

    pub fn point(&mut self, x: f32, y: f32) {
        self.harness.hover_at(pos2(x, y));
        self.harness.step();
    }

    pub fn wheel(&mut self, notches: f32, modifiers: Modifiers) {
        self.turn(notches, modifiers);
        self.settle();
    }

    /// The wheel, without waiting for the picture.
    pub fn turn(&mut self, notches: f32, modifiers: Modifiers) {
        let delta = vec2(0.0, notches);
        let wheel = Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta,
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers,
        };
        self.harness.event_modifiers(wheel, modifiers);
    }

    pub fn key(&mut self, modifiers: Modifiers, key: Key) {
        // The window itself says this for these three, and nothing of the keys. Without anything to paste it says nothing.
        let event = match key {
            Key::C if modifiers.ctrl => Some(Event::Copy),
            Key::X if modifiers.ctrl => Some(Event::Cut),
            Key::V if modifiers.ctrl && self.clipboard.is_empty() => return,
            Key::V if modifiers.ctrl => Some(Event::Paste(self.clipboard.clone())),
            _ => None,
        };
        match event {
            Some(event) => {
                for one in [Event::ModifiersChanged(modifiers), event, Event::ModifiersChanged(Modifiers::NONE)] {
                    self.harness.event(one);
                    self.step();
                }
            }
            None => self.harness.key_press_modifiers(modifiers, key),
        }
        self.settle();
    }

    pub fn write(&mut self, words: &str) {
        self.harness.event(Event::Text(words.to_owned()));
        self.settle();
    }

    /// Media instead of the panel with its head at `y`, from the list behind its sign.
    pub fn show_media(&mut self, y: f32) {
        self.press(21.0, y);
        // The list opens upwards where there is no room under it.
        self.press(42.0, if y < 450.0 { y + 144.0 } else { y - 351.0 });
        assert!(!app_ui_kit::menu::any_open(&self.harness.ctx), "a panel was chosen");
    }

    fn step(&mut self) {
        self.harness.step();
        for command in &self.harness.output().platform_output.commands {
            if let egui::OutputCommand::CopyText(words) = command {
                self.clipboard.clone_from(words);
            }
        }
    }

    /// Until the engine has had time to answer.
    pub fn settle(&mut self) {
        // On a busy machine the engine needs longer for its picture. While it plays there is always one more coming.
        let most = if self.window().desk.app.session.playing { 100 } else { 2000 };
        for n in 0..most {
            if n >= 6 && !self.window().is_picture_coming() {
                break;
            }
            self.step();
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    /// For what is made on another thread: however long a slow machine needs, but not forever.
    pub fn until(&mut self, what: &str, there: impl Fn(&mut Self) -> bool) {
        let began = Instant::now();
        while !there(self) {
            assert!(began.elapsed() < LONGEST_WAIT, "never: {what}. {:?}", self.window().shell.messages());
            self.settle();
        }
    }

    /// What is on screen, also written to `target/window/<name>.png` to hold up against `reference/pictures`.
    pub fn picture(&mut self, name: &str) -> Seen {
        self.settle();
        self.picture_now(name)
    }

    /// As it is after the last step, also when something still moves.
    pub fn picture_now(&mut self, name: &str) -> Seen {
        // It gives up after ten seconds, and a graphics card made of software among many tests can need more.
        let began = Instant::now();
        let picture = loop {
            match self.harness.render() {
                Ok(picture) => break picture,
                Err(error) => assert!(began.elapsed() < LONGEST_WAIT, "no picture of {name}: {error}"),
            }
        };
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/window");
        std::fs::create_dir_all(&folder).unwrap();
        picture.save(folder.join(format!("{name}.png"))).unwrap();
        Seen { width: picture.width(), bytes: picture.into_raw() }
    }
}

#[derive(PartialEq)]
pub struct Seen {
    width: u32,
    bytes: Vec<u8>,
}

impl Seen {
    pub fn size(&self) -> [u32; 2] {
        [self.width, self.bytes.len() as u32 / 4 / self.width]
    }

    pub fn at(&self, x: u32, y: u32) -> [u8; 3] {
        let start = ((y * self.width + x) * 4) as usize;
        [0, 1, 2].map(|i| self.bytes[start + i])
    }
}
