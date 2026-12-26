use crate::content::{RoomLay, Survey, Trace};
use crate::schema::{self, ParamSpec};
use crate::{ClipTime, CompId, Fades, Items, LayerId, Marker, MediaId, Name, ParamSet, TrackId};
use app_time::{Fps, Frame};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// When a layer is there: frames of its comp, `end` is the first frame without it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub start: Frame,
    pub end: Frame,
}

impl Span {
    pub fn contains(self, frame: Frame) -> bool {
        self.start <= frame && frame < self.end
    }
    /// The same between two frames, for sound and for comps in other rates. A frame that is a hair away has begun, as
    /// in `Fps::frame_at`.
    pub fn holds(self, frame: f64) -> bool {
        self.start.0 as f64 <= frame + 1e-6 && frame + 1e-6 < self.end.0 as f64
    }
    pub fn moved(self, by: Frame) -> Self {
        Self { start: self.start + by, end: self.end + by }
    }
    /// With at least one frame on both sides of it: a cut there leaves two pieces.
    pub fn has_inside(self, frame: Frame) -> bool {
        self.start < frame && frame < self.end
    }
    /// The shortest one that holds both, with what is between them.
    pub fn around(self, other: Self) -> Self {
        Self { start: self.start.min(other.start), end: self.end.max(other.end) }
    }
    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type", deny_unknown_fields)]
pub enum LayerKind {
    Solid,
    Empty,
    Adjustment,
    Image {
        media: MediaId,
    },
    Video {
        media: MediaId,
    },
    Audio {
        media: MediaId,
    },
    Comp {
        comp: CompId,
    },
    /// Its text and style are its own values, what moves the letters are its animators.
    Text,
    /// Drawn from its shapes.
    Vector,
    /// Painted with the brush.
    Paint,
    /// Where the comp is seen from. It shows nothing itself.
    Camera,
    /// Something flat that is followed through the film it hangs on. It shows nothing itself; what hangs on it goes along.
    Trace,
    /// How the camera of the film it hangs on moved. It shows nothing itself; a camera that hangs on it goes along.
    Survey,
}

impl LayerKind {
    /// Those that show nothing from outside themselves, so they can be made without choosing anything first.
    pub fn plain() -> [Self; 7] {
        [Self::Solid, Self::Empty, Self::Adjustment, Self::Text, Self::Vector, Self::Paint, Self::Camera]
    }

    /// It is found out from the film it hangs on, frame by frame, and has no time or place of its own.
    pub fn is_from_film(&self) -> bool {
        matches!(self, Self::Trace | Self::Survey)
    }

    /// There is something of it to see, for an effect or a mask to work on.
    pub fn has_picture(&self) -> bool {
        !matches!(self, Self::Audio { .. } | Self::Empty | Self::Camera | Self::Trace | Self::Survey)
    }

    /// It shows something that goes on by itself, so its speed can be another.
    pub fn has_time(&self) -> bool {
        matches!(self, Self::Video { .. } | Self::Audio { .. } | Self::Comp { .. })
    }

    /// The code name of the kind, for names, icons and search.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Empty => "empty",
            Self::Adjustment => "adjustment",
            Self::Image { .. } => "image",
            Self::Video { .. } => "video",
            Self::Audio { .. } => "audio",
            Self::Comp { .. } => "comp",
            Self::Text => "text",
            Self::Vector => "vector",
            Self::Paint => "paint",
            Self::Camera => "camera",
            Self::Trace => "trace",
            Self::Survey => "survey",
        }
    }

    /// The file or comp it shows.
    pub fn shows(&self) -> Option<crate::Thing> {
        match self {
            Self::Comp { comp } => Some(crate::Thing::Comp(*comp)),
            other => other.media().map(crate::Thing::Media),
        }
    }

    /// The file it shows, if it shows one.
    pub fn media(&self) -> Option<MediaId> {
        match self {
            Self::Image { media } | Self::Video { media } | Self::Audio { media } => Some(*media),
            Self::Solid
            | Self::Empty
            | Self::Adjustment
            | Self::Comp { .. }
            | Self::Text
            | Self::Vector
            | Self::Paint
            | Self::Camera
            | Self::Trace
            | Self::Survey => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub id: LayerId,
    pub kind: LayerKind,
    pub name: Name,
    pub track: TrackId,
    /// How far up it lies among the layers on its track, the highest in front. Of those with the same, the one that
    /// begins later is in front. Only `edit::stack` writes it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub place: u32,
    pub span: Span,
    /// Where in its own time (`Layer::clip_time`) `span.start` is, in seconds. Seconds, because the source has its own
    /// frame rate. Never count with it yourself: ask `Layer::source_time`.
    #[serde(default)]
    pub source_start: f64,
    /// Which moment of the source is seen when. Only `Edit::set_clip_time` writes it.
    #[serde(default, skip_serializing_if = "ClipTime::is_plain")]
    pub time: ClipTime,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<LayerId>,
    /// What it hangs on is a trace: the frame of the film they were tied in. There it lies as its own values say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tied_at: Option<i64>,
    /// Out of the result: no picture and no sound.
    #[serde(default)]
    pub muted: bool,
    /// Only the sound is off.
    #[serde(default)]
    pub sound_off: bool,
    /// How it comes and goes. Read them with `Layer::fades_now` and `Comp::faded`.
    #[serde(default, skip_serializing_if = "Fades::is_none")]
    pub fades: Fades,
    pub params: ParamSet,
    /// Effects, shapes, animators.
    #[serde(default, skip_serializing_if = "Items::is_empty")]
    pub items: Items,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
    /// Code name of one of the label colours, or `#rrggbb` for one of his own. None = the usual look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Arc<str>>,
}

fn is_zero(place: &u32) -> bool {
    *place == 0
}

impl Layer {
    /// How it moves, when it is a trace.
    pub fn trace(&self) -> Option<&Arc<Trace>> {
        match self.params.get(schema::TRACED).map(|p| &p.base) {
            Some(crate::Value::Trace(trace)) if self.kind == LayerKind::Trace => Some(trace),
            _ => None,
        }
    }

    /// How the camera of its film moved, when it is a survey.
    pub fn survey(&self) -> Option<&Arc<Survey>> {
        match self.params.get(schema::SURVEYED).map(|p| &p.base) {
            Some(crate::Value::Survey(survey)) if self.kind == LayerKind::Survey => Some(survey),
            _ => None,
        }
    }

    /// How the room of a survey lies in the comp.
    pub fn room_lay(&self) -> Option<RoomLay> {
        let length = self.params.get(schema::SURVEY_LENGTH).and_then(|p| p.base.number());
        self.survey()?.lay_with(length.unwrap_or(0.0))
    }

    /// The markers that are on the clip now. Trimming leaves the others where they are, outside it.
    pub fn shown_markers(&self) -> impl Iterator<Item = &Marker> {
        self.markers.iter().filter(|m| self.span.contains(m.frame))
    }

    /// Does it stand in space, or does it lie flat in the picture? A camera always stands in space.
    pub fn is_in_space(&self) -> bool {
        let on = || matches!(self.params.get(schema::IN_SPACE).map(|p| &p.base), Some(crate::Value::Bool(true)));
        self.kind == LayerKind::Camera || on()
    }

    pub fn spec(&self, key: &str) -> Option<&'static ParamSpec> {
        schema::layer_params(&self.kind).find(|s| s.key == key)
    }

    /// Every set of values on the layer: its own and those of its parts.
    pub fn param_sets(&self) -> impl Iterator<Item = &ParamSet> {
        std::iter::once(&self.params).chain(self.items.all().map(|(_, i)| &i.params))
    }

    pub fn param_sets_mut(&mut self) -> impl Iterator<Item = &mut ParamSet> {
        std::iter::once(&mut self.params).chain(self.items.all_mut().map(|(_, i)| &mut i.params))
    }

    /// The time of the clip itself, in seconds, at `frame` of the comp. It goes on evenly whatever the film does, and
    /// what is done to the ends of a clip only changes where on it they are.
    pub fn clip_time(&self, frame: f64, comp: Fps) -> f64 {
        self.source_start + (frame - self.span.start.0 as f64) / comp.per_second()
    }

    /// The way back from `source_time`: the first frame of the comp on which this moment in the source is on screen. A
    /// hair beside a whole frame is that frame, or a keyframe that holds would come one too late.
    pub fn frame_showing(&self, source_time: f64, comp: Fps) -> f64 {
        let ends = [self.span.start, self.span.end].map(|f| self.clip_time(f.0 as f64, comp));
        let time = if self.time.is_plain() { source_time } else { self.time.first_time(source_time, ends) };
        let frame = self.frame_of(time, comp);
        if (frame - frame.round()).abs() < 1e-6 { frame.round() } else { frame }
    }

    /// The frame of the comp at a time of the clip: the way back from `clip_time`.
    pub fn frame_of(&self, time: f64, comp: Fps) -> f64 {
        self.span.start.0 as f64 + (time - self.source_start) * comp.per_second()
    }

    /// The moment in the source, in seconds, that is on screen at `frame` of the comp. The ONE place for this, for
    /// picture, sound, thumbnails, nested comps and export.
    pub fn source_time(&self, frame: f64, comp: Fps) -> f64 {
        self.time.film(self.clip_time(frame, comp))
    }

    /// The moment in the source whose picture is on screen at `frame`: what a frame of a film or a comp is found by. It
    /// differs from `source_time` only where the film goes backwards. See `ClipTime::picture`.
    pub fn picture_time(&self, frame: f64, comp: Fps) -> f64 {
        self.time.picture(self.clip_time(frame, comp))
    }

    /// The first and the last moment of the source that is seen from one frame to another. With another speed these need
    /// not be the ones at the two frames.
    pub fn source_between(&self, from: f64, to: f64, comp: Fps) -> [f64; 2] {
        self.time.film_between(self.clip_time(from, comp), self.clip_time(to, comp))
    }

    /// Its time as he sees it, with a point at each end of the clip. See `ClipTime::over`.
    pub fn time_now(&self, comp: Fps) -> ClipTime {
        let [from, to] = [self.span.start, self.span.end].map(|f| self.clip_time(f.0 as f64, comp));
        self.time.over(from, to)
    }
}
