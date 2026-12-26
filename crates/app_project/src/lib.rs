//! The project: what Magnus makes, and the one door through which it can change.
//!
//! Anyone may read a [`Project`]. Only [`Store::edit`] and [`Store::drag`] hand out an [`Edit`], the only thing that
//! can change one, and both always leave an undo step. There is no other way in, by construction:
//! nothing public returns a `&mut` to anything inside a project except an `Edit`.

mod animation;
mod bars;
mod check;
mod check_change;
pub mod clip_time;
pub mod content;
mod ease;
mod edit;
mod error;
mod eval;
mod exposed;
mod fades;
mod film_use;
mod flare;
pub mod graph;
mod guide;
mod id;
mod item;
mod layer;
mod library;
mod marker;
mod mask;
mod name;
mod project;
pub mod refs;
pub mod schema;
mod space;
mod store;
mod thing;
mod value;
mod vignette;

pub use animation::{Driver, Expression, Handle, Key, Prop};
pub use bars::CineBars;
pub use clip_time::{ClipTime, FilmPlace, TimePoint};
pub use ease::{Ease, Swing, SwingKind};
pub use edit::{Between, CopyTo, Edit, Laid, Lands, SwapTo};
pub use error::EditError;
pub use eval::{Eval, Expressions, Fault, Memory, Moment, Outside, Runner, Values};
pub use exposed::{CompInput, SOURCE_FILE};
pub use fades::{Cross, End, Fade, Faded, Fades};
pub use film_use::{FilmUse, used_of};
pub use flare::{LampPlace, LensFlare};
pub use graph::{Graph, Link, Socket};
pub use guide::{Axis, RulerGuide};
pub use id::{
    AnyId, BinId, CompId, GraphId, GroupId, ItemId, KeyId, LayerId, MarkerId, MaskId, MediaId, RulerGuideId,
    SmartBinId, TrackId,
};
pub use item::{Family, Item, Items, ParamKey, ParamSet};
pub use layer::{Layer, LayerKind, Span};
pub use library::{
    Bin, ColorChoice, EntryKind, FileAbout, Filing, Filter, LABEL_COLORS, NewMedia, Resolution, Rule, ScenePass,
    SceneSource, SmartBin, SoundAbout,
};
pub use marker::{LayerGroup, Marker};
pub use mask::{CUTOUT, FIXES, Mask};
pub use name::Name;
pub use project::{ColorView, Comp, MediaFacts, MediaItem, MediaKind, Project, Track};
pub use space::{Focus, LARGEST_BLUR};
pub use store::{Place, Request, Step, Store, StoreId};
pub use thing::{Address, Home, Thing, ThingKind};
pub use value::{Value, ValueKind};
pub use vignette::Vignette;
