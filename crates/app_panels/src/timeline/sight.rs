//! Where everything in the rows is now: the ONE answer for drawing and for the pointer. Clips stand here as they are
//! shown, which while he trims is as they will be.

use super::rows::{Holds, Row, Rows};
use super::view::View;
use app_commands::cuts::{Becomes, Cut, End};
use app_commands::value_rows::ValueRow;
use app_commands::{App, Gap};
use app_project::{Address, Comp, Key, KeyId, Layer, LayerId, LayerKind, Marker, MarkerId, Project, Prop, Span, Thing};
use app_time::Frame;
use app_ui_kit::paint::{dashes, hairline};
use app_ui_kit::{Painter, Pos2, Rect, pos2, tokens};
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct Clip {
    pub layer: Arc<Layer>,
    pub rect: Rect,
    pub picked: bool,
    pub active: bool,
    pub locked: bool,
    pub muted: bool,
}

pub struct Sight {
    pub comp: Arc<Comp>,
    pub view: View,
    pub rows: Rows,
    project: Arc<Project>,
    /// The part with the clips, right of the names and under the ruler.
    pub room: Rect,
    /// Above it, with the markers of the comp on its bottom edge.
    pub ruler: Rect,
    /// From the bottom up.
    pub clips: Vec<Clip>,
}

/// What is under the pointer.
#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    Marker(MarkerId),
    /// The handle that gives a marker its length.
    MarkerEnd(MarkerId),
    Key {
        layer: LayerId,
        key: KeyId,
        frame: Frame,
    },
    End(LayerId, End),
    Clip(LayerId),
    /// Beside the keys on a row of values.
    Row(LayerId),
    /// The empty space before a clip.
    Gap(Gap),
    /// On a locked track.
    Locked,
    Nothing,
}

impl Sight {
    pub fn new(
        app: &App,
        comp: &Arc<Comp>,
        view: View,
        rows: Rows,
        [ruler, room]: [Rect; 2],
        cut: Option<(Cut, &[Becomes])>,
    ) -> Self {
        let (cut, plan) = cut.map_or((None, &[][..]), |(cut, plan)| (Some(cut), plan));
        let mut sight = Self {
            comp: Arc::clone(comp),
            project: Arc::clone(app.store.project()),
            view,
            rows,
            room,
            ruler,
            clips: Vec::new(),
        };
        let numbers: BTreeMap<_, _> = comp.tracks.iter().enumerate().map(|(number, t)| (t.id, number)).collect();
        for layer in comp.draw_order().into_iter().filter(|l| app.is_listed(l.id)) {
            let Some(number) = numbers.get(&layer.track).copied() else { continue };
            let shown = match (cut, plan.iter().find(|b| b.layer == layer.id)) {
                (Some(cut), Some(becomes)) => Arc::new(becomes.preview(layer, comp.fps, cut)),
                _ => Arc::clone(layer),
            };
            let Some(rect) = sight.place(shown.span, number) else { continue };
            sight.clips.push(Clip {
                rect,
                picked: app.session.picked.contains(&layer.id),
                active: app.session.active == Some(layer.id),
                locked: comp.is_locked(layer),
                muted: comp.is_muted(layer),
                layer: shown,
            });
        }
        sight
    }

    pub fn x(&self, frame: f64) -> f32 {
        self.room.left() + self.view.x(frame)
    }

    pub fn at(&self, frame: Frame) -> f32 {
        self.x(frame.0 as f64)
    }

    pub fn frame(&self, x: f32) -> f64 {
        self.view.frame(x - self.room.left())
    }

    /// Where a row is in the window, across the room with the clips.
    pub fn strip(&self, row: &Row) -> Rect {
        let top = self.room.top() + row.top;
        Rect::from_min_max(pos2(self.room.left(), top), pos2(self.room.right(), top + row.height))
    }

    /// Where a clip of this length on this track would be.
    pub fn place(&self, span: Span, number: usize) -> Option<Rect> {
        let row = self.rows.clips(number)?;
        let (left, right) = (self.at(span.start), self.at(span.end));
        let top = self.room.top() + row.top + tokens::CLIP_INSET;
        let bottom = top + row.height - 2.0 * tokens::CLIP_INSET - tokens::HAIRLINE;
        Some(Rect::from_min_max(pos2(left, top), pos2(right.max(left + 2.0), bottom)))
    }

    /// The track at a height, counted from the lowest. `None` = under all of them.
    pub fn number_at(&self, y: f32) -> Option<usize> {
        self.rows.at((y - self.room.top()).max(0.0)).map(|r| r.holds.number())
    }

    pub fn clip(&self, layer: LayerId) -> Option<&Clip> {
        self.clips.iter().find(|c| c.layer.id == layer)
    }

    pub fn clip_at(&self, at: Pos2) -> Option<&Clip> {
        self.clips.iter().rev().find(|c| c.rect.contains(at))
    }

    /// The keys on a row under a clip. Those of a mask or a graph stay where they are when the clip is moved.
    pub fn keys<'a>(&'a self, clip: &'a Clip, at: &Address) -> &'a [Key] {
        prop_of(&clip.layer, at).or_else(|| self.project.prop(at)).map_or(&[], |p| &p.keys)
    }

    /// The rows of values with keys on them: whose they are, the value, and where the row is.
    pub fn values(&self) -> impl Iterator<Item = (&Clip, &Address, Rect)> {
        self.rows.all.iter().filter_map(|row| match &row.holds {
            Holds::Values { layer, row: ValueRow::Value { at, .. }, .. } => {
                Some((self.clip(*layer)?, at, self.strip(row)))
            }
            _ => None,
        })
    }

    /// What a press takes. Right beside a clip that is its end.
    pub fn hit(&self, app: &App, at: Pos2) -> Hit {
        match self.under(app, at) {
            free @ (Hit::Gap(_) | Hit::Nothing) if !self.ruler.contains(at) => {
                self.end_beside(at).map_or(free, |(layer, end)| Hit::End(layer, end))
            }
            hit => hit,
        }
    }

    /// The nearest end beside the pointer. The middle third of a gap stays free, so that he can pick the gap.
    fn end_beside(&self, at: Pos2) -> Option<(LayerId, End)> {
        let row = || self.clips.iter().filter(|c| c.rect.y_range().contains(at.y));
        let before = row().filter(|c| c.rect.right() <= at.x).max_by(|a, b| a.rect.right().total_cmp(&b.rect.right()));
        let after = row().filter(|c| c.rect.left() >= at.x).min_by(|a, b| a.rect.left().total_cmp(&b.rect.left()));
        let begins = before.map(|c| c.rect.right()).or_else(|| Some(self.at(Frame(0))).filter(|zero| *zero <= at.x));
        let gap = begins.zip(after).map_or(f32::INFINITY, |(begins, after)| after.rect.left() - begins);
        let near = tokens::TRIM_BESIDE.min(gap / 3.0);
        let end =
            |clip: Option<&Clip>, far: f32, end| clip.filter(|c| far <= near && !c.locked).map(|c| (c.layer.id, end));
        end(before, before.map_or(0.0, |c| at.x - c.rect.right()), End::Finish)
            .or_else(|| end(after, after.map_or(0.0, |c| c.rect.left() - at.x), End::Start))
    }

    /// What the pointer is on.
    pub fn under(&self, app: &App, at: Pos2) -> Hit {
        let picked = |m: &Marker| app.session.timeline.markers.contains(&m.id);
        if self.ruler.contains(at) {
            let markers = self.comp.markers.iter().map(|m| (m, self.marker(m, self.ruler)));
            return marker_hit(markers, picked, at).unwrap_or(Hit::Nothing);
        }
        if let Some(clip) = self.clip_at(at) {
            if clip.locked {
                return Hit::Locked;
            }
            let markers = clip.layer.shown_markers().map(|m| (m, self.marker(m, clip.rect)));
            if let Some(hit) = marker_hit(markers, picked, at) {
                return hit;
            }
            if let Some(key) = self.nearest_key(drawings(&clip.layer), at.x) {
                return Hit::Key { layer: clip.layer.id, key: key.id, frame: key.frame };
            }
            let near = tokens::TRIM_HIT.min(clip.rect.width() / 3.0);
            return match () {
                () if at.x < clip.rect.left() + near => Hit::End(clip.layer.id, End::Start),
                () if at.x > clip.rect.right() - near => Hit::End(clip.layer.id, End::Finish),
                () => Hit::Clip(clip.layer.id),
            };
        }
        if let Some((clip, value, _)) = self.values().find(|(_, _, strip)| strip.contains(at)) {
            if clip.locked {
                return Hit::Locked;
            }
            return match self.nearest_key(self.keys(clip, value), at.x) {
                Some(key) => Hit::Key { layer: clip.layer.id, key: key.id, frame: key.frame },
                None => Hit::Row(clip.layer.id),
            };
        }
        let on_row = self.rows.at(at.y - self.room.top());
        match on_row.map(|r| &r.holds) {
            Some(Holds::Values { layer, .. }) => Hit::Row(*layer),
            Some(Holds::Clips { number, .. }) => {
                let track = self.comp.tracks.get(*number);
                let gap = track.and_then(|t| app.gap_at(t.id, Frame(self.frame(at.x).floor() as i64)));
                gap.map_or(Hit::Nothing, Hit::Gap)
            }
            None => Hit::Nothing,
        }
    }

    fn nearest_key<'a>(&self, keys: &'a [Key], x: f32) -> Option<&'a Key> {
        let far = |k: &&Key| (self.at(k.frame) - x).abs();
        keys.iter().min_by(|a, b| far(a).total_cmp(&far(b))).filter(|k| far(k) <= tokens::KEY_SIZE)
    }

    /// Where a marker stands on the bottom edge of `on`: from its frame to its end.
    pub fn marker(&self, marker: &Marker, on: Rect) -> Rect {
        let (left, right) = (self.at(marker.frame), self.at(marker.end()));
        Rect::from_min_max(pos2(left, on.bottom() - tokens::MARKER_HEIGHT), pos2(right, on.bottom()))
    }

    /// A quiet line through all tracks where what he holds would start.
    pub fn landing_line(&self, painter: &Painter, start: Frame) {
        let x = self.at(start) + tokens::HAIRLINE / 2.0;
        let line = hairline(tokens::faded(tokens::TEXT, tokens::LAND_LINE));
        dashes(painter, pos2(x, self.room.top()), pos2(x, self.room.bottom()), line);
    }

    /// How many frames are so many pixels.
    pub fn frames(&self, pixels: f32) -> f64 {
        f64::from(pixels) / self.view.scale
    }
}

/// The marker under the pointer, the last drawn first. Its handle is there when it has a length or is picked.
pub fn marker_hit<'a>(
    markers: impl Iterator<Item = (&'a Marker, Rect)>,
    picked: impl Fn(&Marker) -> bool,
    at: Pos2,
) -> Option<Hit> {
    let mut found = None;
    for (marker, rect) in markers.filter(|(_, r)| at.y >= r.top() && at.y <= r.bottom()) {
        let (half, handle) = (tokens::MARKER / 2.0, tokens::MARKER_HANDLE);
        let long = marker.length > Frame(0);
        let end = if long { rect.right() - handle / 2.0 } else { rect.left() + half };
        if (long || picked(marker)) && at.x >= end && at.x <= end + handle {
            found = Some(Hit::MarkerEnd(marker.id));
        } else if at.x >= rect.left() - half && at.x <= rect.right().max(rect.left() + half) {
            found = Some(Hit::Marker(marker.id));
        }
    }
    found
}

/// A value of a layer as it is shown, its own or that of one of its parts.
fn prop_of<'a>(layer: &'a Layer, at: &Address) -> Option<&'a Prop> {
    let key = at.param.as_str();
    match at.owner {
        Thing::Layer(id) if id == layer.id => layer.params.get(key),
        Thing::Item(id) => layer.items.get(id).and_then(|(_, item)| item.params.get(key)),
        _ => None,
    }
}

/// The drawings of a paint layer: their keyframes stand on the clip itself, as they are what it shows.
pub fn drawings(layer: &Layer) -> &[Key] {
    let drawing = (layer.kind == LayerKind::Paint).then(|| layer.params.get("drawing")).flatten();
    drawing.map_or(&[], |prop| &prop.keys)
}
