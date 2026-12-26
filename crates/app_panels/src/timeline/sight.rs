//! Where everything in the rows is now: the ONE answer for drawing and for the pointer. Clips stand here as they are
//! shown, which while he trims is as they will be.

use super::covered::{Piece, pieces, runs};
use super::rows::{Holds, Row, Rows, is_unfolded};
use super::view::View;
use super::{cutout_rows, fades, time_row, volume, ways};
use app_commands::cuts::{Becomes, Cut, End};
use app_commands::eases::has_a_way;
use app_commands::value_rows::{ValueRow, has_speaker};
use app_commands::{App, Gap, Mode, OnFade, OnTime, drawings_on};
use app_project::{Address, Comp, Key, KeyId, Layer, LayerId, Marker, MarkerId, Project, Prop, Span, Thing, TrackId};
use app_time::Frame;
use app_ui_kit::paint::{dashes, hairline};
use app_ui_kit::{Painter, Pos2, Rect, pos2, tokens, vec2};
use std::collections::BTreeSet;
use std::sync::Arc;

#[derive(Clone)]
pub struct Clip {
    pub layer: Arc<Layer>,
    pub rect: Rect,
    /// Where he takes hold of its start and its end is at the edges of this part.
    pub ends: [bool; 2],
    /// The clip is seen here for the first time from the left, so its name stands here.
    pub is_first: bool,
    /// How much of its lower edge shows what lies under it.
    pub low: f32,
    /// How much of its start is the end of another clip that goes over into it.
    pub into: f32,
    pub picked: bool,
    pub active: bool,
    pub locked: bool,
    pub muted: bool,
}

/// The edge of a clip that lies under another one on the same row.
pub struct Under {
    pub layer: LayerId,
    pub rect: Rect,
}

/// More than one lies under a clip here.
pub struct Pile {
    pub track: TrackId,
    pub count: usize,
    pub rect: Rect,
}

pub struct Sight {
    pub comp: Arc<Comp>,
    pub view: View,
    pub rows: Rows,
    pub(super) project: Arc<Project>,
    /// The part with the clips, right of the names and under the ruler.
    pub room: Rect,
    /// Above it, with the markers of the comp on its bottom edge.
    pub ruler: Rect,
    /// What is seen of the clips, from the bottom up. On a track that is not open one clip may lie over others: then it
    /// may be here in several parts, or not at all.
    pub clips: Vec<Clip>,
    /// Each layer once, as a whole.
    pub layers: Vec<Clip>,
    pub under: Vec<Under>,
    pub piles: Vec<Pile>,
    /// Not in Edit.
    pub shows_keys: bool,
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
    /// On the line of a volume, and the frame there.
    Line {
        layer: LayerId,
        at: Address,
        frame: Frame,
    },
    /// On the line with the time of a clip, on a point of it or on a speed.
    Time(LayerId, OnTime),
    /// A handle that says how soft this point is.
    Soft(LayerId, u32),
    /// Between two keys of a value.
    Way {
        layer: LayerId,
        at: Address,
        keys: [KeyId; 2],
    },
    /// The frames he has put right by hand: the key it begins with, and the one that only ends it.
    Fix {
        layer: LayerId,
        keys: Vec<KeyId>,
        frame: Frame,
    },
    End(LayerId, End),
    /// A handle of a fade.
    Fade(OnFade),
    Clip(LayerId),
    /// The number of clips under another one.
    Pile(TrackId),
    /// Beside the keys on a row of values.
    Row(LayerId),
    /// The empty space before a clip.
    Gap(Gap),
    /// On a locked track.
    Locked,
    Nothing,
}

impl Sight {
    /// The drawings of a paint layer that stand on its clip.
    pub fn drawings(&self, layer: &Layer) -> &[Key] {
        if self.shows_keys { drawings_on(&self.project, layer) } else { &[] }
    }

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
            project: with_moved(app, comp, plan),
            view,
            rows,
            room,
            ruler,
            clips: Vec::new(),
            layers: Vec::new(),
            under: Vec::new(),
            piles: Vec::new(),
            shows_keys: app.mode() == Mode::Composite,
        };
        let mut tracks = comp.by_track();
        for (number, track) in comp.tracks.iter().enumerate() {
            let on = tracks.remove(&track.id).unwrap_or_default();
            let first = sight.layers.len();
            for layer in on.into_iter().filter(|l| app.is_listed(l.id)) {
                let shown = match (cut, plan.iter().find(|b| b.layer == layer.id)) {
                    (Some(cut), Some(becomes)) => Arc::new(becomes.preview(layer, comp.fps, cut)),
                    _ => Arc::clone(layer),
                };
                let Some(rect) = sight.place(shown.span, number, Some(layer.id)) else { continue };
                sight.layers.push(Clip {
                    rect,
                    ends: [true; 2],
                    is_first: true,
                    low: 0.0,
                    into: 0.0,
                    picked: app.session.picked.contains(&layer.id),
                    active: app.session.active == Some(layer.id),
                    locked: track.locked,
                    muted: comp.is_muted(layer),
                    layer: shown,
                });
            }
            let on = sight.layers.get(first..).unwrap_or_default();
            if is_unfolded(app, track.id, on.len()) || !lie_over(on) {
                sight.clips.extend(on.to_vec());
            } else {
                sight.one_over_the_other(track.id, first);
            }
        }
        sight
    }

    /// The clips of a track from `first` on, in one row: what is seen of each, and the edges of what lies under.
    fn one_over_the_other(&mut self, track: TrackId, first: usize) {
        let on = self.layers.get(first..).unwrap_or_default().to_vec();
        let pieces = pieces(&on.iter().map(|c| (c.layer.span, !c.layer.muted)).collect::<Vec<_>>());
        let mut seen = BTreeSet::new();
        for (span, parts) in runs(&pieces) {
            let Some(clip) = parts.first().and_then(|p| on.get(p.top)) else { continue };
            let rect = self.across(span, clip.rect);
            // What goes over into it is seen as that, and not as something that is hidden.
            let cross = self.comp.cross_into(&clip.layer).filter(|c| c.span.start == span.start);
            let into = cross.map_or(0.0, |c| self.at(c.span.end) - rect.left());
            let from = cross.and_then(|c| on.iter().position(|o| o.layer.id == c.from));
            let hides = |p: &Piece| Piece {
                under: p.under.iter().copied().filter(|i| Some(*i) != from).collect(),
                ..p.clone()
            };
            let parts = &parts.iter().map(hides).collect::<Vec<_>>()[..];
            let low = if parts.iter().any(|p| !p.under.is_empty()) {
                (rect.height() * tokens::UNDER_MOST).min(tokens::UNDER).round()
            } else {
                0.0
            };
            let ends = [End::Start, End::Finish].map(|end| {
                let (at, own) = (seen_end(&on, clip, end), if end == End::Start { span.start } else { span.end });
                at == own
            });
            self.clips.push(Clip { rect, ends, is_first: seen.insert(clip.layer.id), low, into, ..clip.clone() });
            for piece in parts {
                let Some(under) = piece.under.first().and_then(|i| on.get(*i)) else { continue };
                let rect = self.across(piece.span, rect);
                self.under.push(Under { layer: under.layer.id, rect: rect.with_min_y(rect.bottom() - low) });
            }
            self.piles.extend(self.pile(track, parts, rect));
        }
    }

    /// The most that lie under the clip somewhere, at its right end when there is room, but
    /// not where he takes hold of the end.
    fn pile(&self, track: TrackId, parts: &[Piece], rect: Rect) -> Option<Pile> {
        let count = parts.iter().map(|p| p.under.len()).max().filter(|n| *n > 1)?;
        let place = rect.intersect(self.room);
        let size = vec2(tokens::PILE_WIDTH, tokens::CONTROL_TINY.min(rect.height() * (1.0 - tokens::UNDER_MOST)));
        let gap = tokens::HAIRLINE * 2.0;
        let room = Rect::from_min_size(pos2(place.right() - tokens::TRIM_HIT - gap - size.x, place.top() + gap), size);
        (place.width() > 2.0 * size.x).then_some(Pile { track, count, rect: room })
    }

    /// As high as `on`, from the start of a time to its end.
    fn across(&self, span: Span, on: Rect) -> Rect {
        let (left, right) = (self.at(span.start), self.at(span.end));
        on.with_min_x(left).with_max_x(right.max(left + 2.0))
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

    /// Where a clip of this length on this track would be: on an open one in the row of the layer, when it has one there.
    pub fn place(&self, span: Span, number: usize, layer: Option<LayerId>) -> Option<Rect> {
        let own = layer.and_then(|l| self.rows.of_layer(number, l));
        let row = own.or_else(|| self.rows.of_track(number))?;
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
        self.layers.iter().find(|c| c.layer.id == layer)
    }

    /// On the striped edge that is the clip under the one he sees.
    pub fn clip_at(&self, at: Pos2) -> Option<&Clip> {
        let under = self.under.iter().find(|u| u.rect.contains(at)).and_then(|u| self.clip(u.layer));
        under.or_else(|| self.clips.iter().rev().find(|c| c.rect.contains(at)))
    }

    /// The keys on a row under a clip. Those of a graph, and of a mask that does not follow the clip, stay where they are when it is moved.
    pub fn keys<'a>(&'a self, clip: &'a Clip, at: &Address) -> &'a [Key] {
        self.prop(clip, at).map_or(&[], |p| &p.keys)
    }

    pub fn prop<'a>(&'a self, clip: &'a Clip, at: &Address) -> Option<&'a Prop> {
        prop_of(&clip.layer, at).or_else(|| self.project.prop(at))
    }

    /// The rows of values where a line shows the volume.
    pub fn lines(&self) -> impl Iterator<Item = (&Clip, &Address, Rect)> {
        self.values().filter(|(clip, at, strip)| {
            strip.height() >= tokens::LEVEL_LEAST && has_speaker(&self.project, &clip.layer, at)
        })
    }

    /// The value on the row here, and the two keys with this place between them, when it can be somewhere between them.
    /// Also on the row with a line.
    pub fn way_at(&self, at: Pos2) -> Option<(&Address, [KeyId; 2])> {
        let (clip, value, _) = self.values().find(|(.., strip)| strip.contains(at))?;
        let prop = self.prop(clip, value).filter(|p| has_a_way(&p.base))?;
        Some((value, ways::around(self, &prop.keys, at.x)?))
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
        if let Some(pile) = self.piles.iter().find(|p| p.rect.contains(at)) {
            return Hit::Pile(pile.track);
        }
        if let Some(on) = fades::hit(app, self, at) {
            return Hit::Fade(on);
        }
        if let Some(clip) = self.clip_at(at) {
            if clip.locked {
                return Hit::Locked;
            }
            if self.under.iter().any(|u| u.rect.contains(at)) {
                return Hit::Clip(clip.layer.id);
            }
            let markers = clip.layer.shown_markers().map(|m| (m, self.marker(m, clip.rect)));
            if let Some(hit) = marker_hit(markers, picked, at) {
                return hit;
            }
            if let Some(key) = self.nearest_key(self.drawings(&clip.layer), at.x) {
                return Hit::Key { layer: clip.layer.id, key: key.id, frame: key.frame };
            }
            let near = tokens::TRIM_HIT.min(clip.rect.width() / 3.0);
            return match () {
                () if clip.ends[0] && at.x < clip.rect.left() + near => Hit::End(clip.layer.id, End::Start),
                () if clip.ends[1] && at.x > clip.rect.right() - near => Hit::End(clip.layer.id, End::Finish),
                () => Hit::Clip(clip.layer.id),
            };
        }
        if let Some(hit) = time_row::hit(app, self, at) {
            return hit;
        }
        if let Some(line) = self.lines().find(|(.., strip)| strip.contains(at)) {
            return if line.0.locked { Hit::Locked } else { volume::hit(app, self, line, at) };
        }
        if let Some((clip, value, _)) = self.values().find(|(_, _, strip)| strip.contains(at)) {
            if clip.locked {
                return Hit::Locked;
            }
            let (layer, keys) = (clip.layer.id, self.keys(clip, value));
            if self.project.is_fixes(value) {
                return cutout_rows::hit(self, clip, value, at);
            }
            if let Some(key) = self.nearest_key(keys, at.x) {
                return Hit::Key { layer, key: key.id, frame: key.frame };
            }
            let way = self.way_at(at);
            return way.map_or(Hit::Row(layer), |(value, keys)| Hit::Way { layer, at: value.clone(), keys });
        }
        let on_row = self.rows.at(at.y - self.room.top());
        match on_row.map(|r| &r.holds) {
            Some(Holds::Values { layer, .. }) => Hit::Row(*layer),
            Some(Holds::Head { .. } | Holds::Layer { .. }) => Hit::Nothing,
            Some(Holds::Clips { number, .. }) => {
                let track = self.comp.tracks.get(*number);
                let gap = track.and_then(|t| app.gap_at(t.id, Frame(self.frame(at.x).floor() as i64)));
                gap.map_or(Hit::Nothing, Hit::Gap)
            }
            None => Hit::Nothing,
        }
    }

    pub fn nearest_key<'a>(&self, keys: &'a [Key], x: f32) -> Option<&'a Key> {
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

fn lie_over(clips: &[Clip]) -> bool {
    let mut spans: Vec<Span> = clips.iter().map(|c| c.layer.span).collect();
    spans.sort_by_key(|s| s.start);
    let mut last = Frame(i64::MIN);
    spans.into_iter().any(|s| {
        let over = s.start < last;
        last = last.max(s.end);
        over
    })
}

/// Where he takes hold of an end. `on` = all on the track from the back.
fn seen_end(on: &[Clip], clip: &Clip, end: End) -> Frame {
    let over = on.iter().rev().take_while(|c| c.layer.id != clip.layer.id).filter(|c| !c.layer.muted);
    app_commands::cuts::seen_end(clip.layer.span, &over.map(|c| c.layer.span).collect::<Vec<_>>(), end)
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

/// The project with the masks and paintings where they will be: they go with the clips they follow, also while he drags.
fn with_moved(app: &App, comp: &Comp, plan: &[Becomes]) -> Arc<Project> {
    let moved = plan.iter().filter(|b| b.moved != Frame(0) && comp.masks().any(|m| m.follows == Some(b.layer)));
    let moved: Vec<_> = moved.map(|b| (b.layer, b.moved)).collect();
    let tried = (!moved.is_empty())
        .then(|| app.store.tried(|e| moved.iter().try_for_each(|(layer, by)| e.move_layer(*layer, *by))));
    tried.and_then(Result::ok).unwrap_or_else(|| Arc::clone(app.store.project()))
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
