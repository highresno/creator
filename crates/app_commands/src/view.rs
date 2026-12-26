//! How the viewer shows things. His own, not the project's: never saved with it and never an undo step.

use app_geom::Point;
use app_geom::space::Spot;
use app_project::{Axis, RulerGuideId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The parts of a comp that are safe for the picture and for words.
const SAFE: [f64; 2] = [0.93, 0.90];

/// Lines over the comp to compose by. Several can be on at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Guide {
    Thirds,
    /// 0.382 and 0.618.
    Golden,
    Spiral,
    Diagonals,
    Center,
    Safe,
    /// Everything outside a picture of another shape is dimmed.
    Frame(Shape),
}

/// Shapes of pictures, by what they are made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Scope,
    Flat,
    Feed,
    Vertical,
    Square,
}

impl Shape {
    /// Width for each pixel of height.
    pub fn ratio(self) -> f64 {
        match self {
            Self::Scope => 2.39,
            Self::Flat => 1.85,
            Self::Feed => 4.0 / 5.0,
            Self::Vertical => 9.0 / 16.0,
            Self::Square => 1.0,
        }
    }
}

impl Guide {
    /// In the order of the menu. The frames come last.
    pub const ALL: [Self; 11] = [
        Self::Thirds,
        Self::Golden,
        Self::Spiral,
        Self::Diagonals,
        Self::Center,
        Self::Safe,
        Self::Frame(Shape::Scope),
        Self::Frame(Shape::Flat),
        Self::Frame(Shape::Feed),
        Self::Frame(Shape::Vertical),
        Self::Frame(Shape::Square),
    ];

    /// The sizes of the boxes it draws in the middle of a comp, the largest first.
    pub fn boxes(self, [w, h]: Point) -> Vec<Point> {
        match self {
            Self::Safe => SAFE.map(|part| [w * part, h * part]).to_vec(),
            Self::Frame(shape) => {
                let wide = w.min(h * shape.ratio());
                vec![[wide, wide / shape.ratio()]]
            }
            _ => Vec::new(),
        }
    }

    /// Where its straight lines cross the comp, as parts of each side.
    pub fn grid(self) -> Option<[f64; 2]> {
        match self {
            Self::Thirds => Some([1.0 / 3.0, 2.0 / 3.0]),
            Self::Golden => Some([0.382, 0.618]),
            _ => None,
        }
    }

    /// Where its lines stand (x) and lie (y). One that is curved or on a slant has none.
    fn lines(self, size: Point, axis: Axis) -> impl Iterator<Item = f64> {
        let whole = axis.of(size);
        let grid = self.grid().into_iter().flatten().map(move |part| whole * part);
        let sides = move |of: Point| [(whole - axis.of(of)) / 2.0, f64::midpoint(whole, axis.of(of))];
        grid.chain(self.boxes(size).into_iter().flat_map(sides))
    }

    /// The command that turns it on and off is `guide.` and this.
    pub fn code(self) -> &'static str {
        match self {
            Self::Thirds => "thirds",
            Self::Golden => "phi",
            Self::Spiral => "spiral",
            Self::Diagonals => "diag",
            Self::Center => "center",
            Self::Safe => "safe",
            Self::Frame(Shape::Scope) => "r239",
            Self::Frame(Shape::Flat) => "r185",
            Self::Frame(Shape::Feed) => "r45",
            Self::Frame(Shape::Vertical) => "r916",
            Self::Frame(Shape::Square) => "r11",
        }
    }
}

impl crate::App {
    /// Where on one axis there is something to catch on in the comp itself: its edges and middle, and the lines he sees
    /// over it. `without` = the ruler guide that is moving.
    pub fn seen_lines(&self, axis: Axis, without: Option<RulerGuideId>) -> Vec<f64> {
        let Some(comp) = self.comp() else { return Vec::new() };
        let (size, view) = (comp.size.map(f64::from), &self.session.view);
        let whole = axis.of(size);
        let ruled = comp.ruler_guides.iter().filter(|g| view.ruler_guides && g.axis == axis && Some(g.id) != without);
        let guides = view.guides.iter().filter(|_| !view.clean).flat_map(|g| g.lines(size, axis));
        [0.0, whole / 2.0, whole].into_iter().chain(ruled.map(|g| f64::from(g.at))).chain(guides).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewSettings {
    pub rulers: bool,
    /// The edges of the pixels, when they are large enough to be seen.
    pub pixel_grid: bool,
    pub dots: bool,
    /// Only the picture: nothing is drawn over it. Off again when the app opens.
    #[serde(skip)]
    pub clean: bool,
    pub guides: BTreeSet<Guide>,
    /// From 0 to 1.
    pub guide_opacity: f64,
    /// `None` = the light line everything over the picture has.
    pub guide_color: Option<[f64; 4]>,
    pub ruler_guides: bool,
    /// The drawings before and after the one on the picked paint layer are seen faintly.
    pub onion: bool,
    pub ruler_guides_locked: bool,
    pub camera_picture: CameraPicture,
    pub trace: crate::TraceSettings,
    /// The ruler guide that is picked. May be gone; ask `App::picked_guide`.
    #[serde(skip)]
    pub picked_guide: Option<RulerGuideId>,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            rulers: false,
            pixel_grid: true,
            dots: true,
            clean: false,
            guides: BTreeSet::new(),
            guide_opacity: 1.0,
            guide_color: None,
            ruler_guides: true,
            onion: false,
            ruler_guides_locked: false,
            camera_picture: CameraPicture::default(),
            trace: crate::TraceSettings::default(),
            picked_guide: None,
        }
    }
}

/// The film as the camera sees it, small in a corner of the viewer while he looks at space from outside.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraPicture {
    pub is_on: bool,
    /// The corner it is in.
    pub at_right: bool,
    pub at_bottom: bool,
    /// How wide it is, as a part of the viewer.
    pub wide: f32,
}

impl Default for CameraPicture {
    fn default() -> Self {
        Self { is_on: true, at_right: true, at_bottom: true, wide: 0.25 }
    }
}

impl CameraPicture {
    /// Read from a file, it may be anything.
    #[must_use]
    pub fn sound(self) -> Self {
        let wide = if self.wide.is_finite() { self.wide.clamp(0.0, 1.0) } else { Self::default().wide };
        Self { wide, ..self }
    }
}

/// Moving, scaling or turning what is picked with the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Move,
    Scale,
    Turn,
}

impl Operation {
    pub const ALL: [Self; 3] = [Self::Move, Self::Scale, Self::Turn];

    /// The command that starts it. Its key also changes to it in the middle of another one.
    pub fn command(self) -> &'static str {
        match self {
            Self::Move => "layer.move",
            Self::Scale => "layer.scale",
            Self::Turn => "layer.rotate",
        }
    }

    /// What undo calls it.
    pub fn step(self) -> &'static str {
        match self {
            Self::Move => "step.move",
            Self::Scale => "step.scale",
            Self::Turn => "step.turn",
        }
    }
}

/// To the right, down, or away from who looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    X,
    Y,
    Z,
}

impl Way {
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    /// One pixel that way.
    pub fn unit(self) -> Spot {
        match self {
            Self::X => [1.0, 0.0, 0.0],
            Self::Y => [0.0, 1.0, 0.0],
            Self::Z => [0.0, 0.0, 1.0],
        }
    }

    pub fn of(self, [x, y, z]: Spot) -> f64 {
        match self {
            Self::X => x,
            Self::Y => y,
            Self::Z => z,
        }
    }

    /// `None` = it goes out of the picture.
    pub fn axis(self) -> Option<Axis> {
        match self {
            Self::X => Some(Axis::X),
            Self::Y => Some(Axis::Y),
            Self::Z => None,
        }
    }
}

/// The keys that hold a movement to one axis are not commands: they only mean something in the middle of one.
pub const AXIS_KEYS: [(&str, Way); 3] = [("X", Way::X), ("Y", Way::Y), ("Z", Way::Z)];
