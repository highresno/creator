use app_geom::draw::Drawn;
use app_project::content::BrushStroke;
use kurbo::{Point, Rect};
use std::collections::HashMap;
use std::sync::{Arc, Weak};

/// Thinner than this is never painted, however light the hand is.
const THINNEST: f64 = 0.05;

/// One round touch of the brush.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dab {
    pub at: Point,
    pub radius: f64,
    /// How far along the stroke.
    pub along: f64,
}

/// A stroke worked out: close touches along a smooth line.
#[derive(Debug, Clone, PartialEq)]
pub struct StrokeShape {
    pub dabs: Vec<Dab>,
    /// Never 0, so a single dot also takes its share when a drawing is painted from start to end.
    pub length: f64,
    /// Around the paint.
    pub bounds: Rect,
}

/// A sharp stroke is one shape with a clean edge at any size. Any other is soft dabs that build up.
pub(crate) fn is_sharp(stroke: &BrushStroke) -> bool {
    stroke.flow >= 1.0 && stroke.hardness >= 0.985
}

impl StrokeShape {
    /// The line goes through the middles between the points, so a fast hand still gives a round line.
    pub fn new(stroke: &BrushStroke) -> Self {
        let mut walk = Walk { size: stroke.size, gap: if is_sharp(stroke) { 0.2 } else { 0.1 }, ..Walk::default() };
        let touches: Vec<Touch> = stroke.points.iter().map(|[x, y, p]| (Point::new(*x, *y), *p)).collect();
        let mut from = touches.first().copied().unwrap_or_default();
        walk.start(from);
        let mut corner = from;
        for &next in touches.iter().skip(1) {
            let middle = between(corner, next, 0.5);
            let reach = corner.0.distance(from.0) + middle.0.distance(corner.0);
            let steps = (reach / (stroke.size * 0.1).max(1.0)).ceil().clamp(1.0, 24.0);
            for i in 1..=steps as u32 {
                let t = f64::from(i) / steps;
                walk.to(between(between(from, corner, t), between(corner, middle, t), t));
            }
            (from, corner) = (middle, next);
        }
        if touches.len() > 1 {
            walk.to(corner);
            if walk.dabs.last().is_some_and(|d| d.at.distance(corner.0) > 1e-3) {
                walk.put(corner);
            }
        }
        let boxes = walk.dabs.iter().map(|d| Rect::from_points(d.at, d.at).inflate(d.radius, d.radius));
        let bounds = boxes.reduce(|a, b| a.union(b)).unwrap_or_default();
        Self { length: walk.length.max(1.0), dabs: walk.dabs, bounds }
    }
}

/// Where the brush is, and how hard it is pressed.
type Touch = (Point, f64);

fn between(a: Touch, b: Touch, t: f64) -> Touch {
    (a.0.lerp(b.0, t), a.1 + (b.1 - a.1) * t)
}

#[derive(Default)]
struct Walk {
    size: f64,
    /// Between two dabs, in shares of how wide the brush is there.
    gap: f64,
    at: Touch,
    length: f64,
    next: f64,
    dabs: Vec<Dab>,
}

impl Walk {
    fn start(&mut self, at: Touch) {
        self.at = at;
        self.put(at);
    }

    fn put(&mut self, (at, pressure): Touch) {
        let radius = (self.size / 2.0 * pressure).max(THINNEST);
        self.dabs.push(Dab { at, radius, along: self.length });
        self.next = self.length + (radius * 2.0 * self.gap).max(0.35);
    }

    fn to(&mut self, to: Touch) {
        let (from, start) = (self.at, self.length);
        let way = to.0.distance(from.0);
        if way < 1e-6 {
            return;
        }
        while self.next <= start + way {
            self.length = self.next;
            self.put(between(from, to, (self.next - start) / way));
        }
        self.length = start + way;
        self.at = to;
    }
}

#[derive(Debug)]
struct Known {
    stroke: Weak<BrushStroke>,
    shape: Arc<StrokeShape>,
    /// The outline of the whole stroke, for one tolerance.
    whole: Option<(f64, Drawn)>,
}

/// Keeps what was worked out for each stroke as long as the stroke is in use. One per place that draws.
#[derive(Debug, Default)]
pub struct StrokeShapes {
    known: HashMap<usize, Known>,
    /// Tidy when there are this many.
    most: usize,
}

impl StrokeShapes {
    pub fn of(&mut self, stroke: &Arc<BrushStroke>) -> Arc<StrokeShape> {
        // A stroke we still point at keeps its place in memory, so the same address is the same stroke.
        let place = Arc::as_ptr(stroke).addr();
        if let Some(known) = self.known.get(&place) {
            return Arc::clone(&known.shape);
        }
        if self.known.len() >= self.most {
            self.known.retain(|_, known| known.stroke.strong_count() > 0);
            self.most = (self.known.len() * 2).max(256);
        }
        let shape = Arc::new(StrokeShape::new(stroke));
        let known = Known { stroke: Arc::downgrade(stroke), shape: Arc::clone(&shape), whole: None };
        self.known.insert(place, known);
        shape
    }

    /// The outline of a whole stroke: made once, however often it is drawn.
    pub(crate) fn whole(&mut self, stroke: &Arc<BrushStroke>, tolerance: f64, make: impl FnOnce() -> Drawn) -> Drawn {
        let known = self.known.get_mut(&Arc::as_ptr(stroke).addr());
        match known.as_ref().and_then(|k| k.whole.as_ref()) {
            Some((of, drawn)) if *of == tolerance => drawn.clone(),
            _ => {
                let drawn = make();
                known.into_iter().for_each(|k| k.whole = Some((tolerance, drawn.clone())));
                drawn
            }
        }
    }
}
