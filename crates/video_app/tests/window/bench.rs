//! The real window with a real engine, driven like he would. No screen needed.

use egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, TouchPhase, pos2, vec2};
use egui_kittest::Harness;
use std::path::Path;
use video_app::{Window, graphics_setup};

pub struct Bench {
    pub harness: Harness<'static, Window>,
}

impl Bench {
    /// As large as the pictures of the prototype in `reference/pictures`.
    pub fn open() -> Self {
        let builder = Harness::builder().with_size(vec2(1600.0, 900.0)).wgpu_setup(graphics_setup().wgpu_setup);
        let harness = builder.build_eframe(|cc| Window::new(cc, None).unwrap());
        Self { harness }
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
        let at = pos2(x, y);
        self.button(at, true);
        self.button(at, false);
        self.settle();
    }

    pub fn drag(&mut self, from: [f32; 2], to: [f32; 2]) {
        let [from, to] = [from, to].map(|[x, y]| pos2(x, y));
        self.button(from, true);
        for step in 1..=4 {
            self.harness.event(Event::PointerMoved(from.lerp(to, step as f32 / 4.0)));
            self.harness.step();
        }
        self.button(to, false);
        self.settle();
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.harness.event(Event::PointerMoved(pos));
        self.harness.step();
        let modifiers = Modifiers::NONE;
        self.harness.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers });
        self.harness.step();
    }

    pub fn point(&mut self, x: f32, y: f32) {
        self.harness.hover_at(pos2(x, y));
        self.harness.step();
    }

    pub fn wheel(&mut self, notches: f32, modifiers: Modifiers) {
        let delta = vec2(0.0, notches);
        let wheel = Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta,
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers,
        };
        self.harness.event_modifiers(wheel, modifiers);
        self.settle();
    }

    pub fn key(&mut self, modifiers: Modifiers, key: Key) {
        self.harness.key_press_modifiers(modifiers, key);
        self.settle();
    }

    pub fn write(&mut self, words: &str) {
        self.harness.event(Event::Text(words.to_owned()));
        self.settle();
    }

    /// Until the engine has had time to answer.
    pub fn settle(&mut self) {
        for _ in 0..6 {
            self.harness.step();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }

    /// What is on screen, also written to `target/window/<name>.png` to hold up against `reference/pictures`.
    pub fn picture(&mut self, name: &str) -> Seen {
        self.settle();
        let picture = self.harness.render().unwrap();
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/window");
        std::fs::create_dir_all(&folder).unwrap();
        picture.save(folder.join(format!("{name}.png"))).unwrap();
        Seen { width: picture.width(), bytes: picture.into_raw() }
    }
}

pub struct Seen {
    width: u32,
    bytes: Vec<u8>,
}

impl Seen {
    pub fn at(&self, x: u32, y: u32) -> [u8; 3] {
        let start = ((y * self.width + x) * 4) as usize;
        [0, 1, 2].map(|i| self.bytes[start + i])
    }
}
