//! The project: what Magnus makes, and the one door through which it can change.
//!
//! Anyone may read a [`Project`]. Only [`Store::edit`] and [`Store::drag`] hand out an [`Edit`], the only thing that
//! can change one, and both always leave an undo step. There is no other way in, by construction:
//! nothing public returns a `&mut` to anything inside a project except an `Edit`.

mod address;
mod animation;
mod check;
mod edit;
mod error;
mod id;
mod layer;
mod name;
mod project;
pub mod schema;
mod store;
mod value;

pub use address::{Address, Owner};
pub use animation::{AnimationLayer, Driver, Interpolation, Key, MixMode, Prop};
pub use edit::Edit;
pub use error::EditError;
pub use id::{AnyId, CompId, EffectId, LayerId, MediaId, TrackId};
pub use layer::{Effect, Layer, LayerKind, ParamKey, ParamSet, Span};
pub use name::Name;
pub use project::{Comp, MediaItem, MediaKind, Project, Track};
pub use store::{Place, Step, Store};
pub use value::Value;
