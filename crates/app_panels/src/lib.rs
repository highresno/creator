//! The panels, put together from `app_ui_kit`. Nothing here draws its own controls, reads a key or keeps a copy of the
//! project: a panel asks the `Desk` what is there, shows it, and hands back commands and changes.

mod docking;
mod kept;
mod layer_menus;
mod playback;
mod properties;
mod search;
mod shell;
mod thumb;
mod timeline;
mod top_bar;
mod viewer;

pub use kept::Kept;
pub use shell::{Shell, ShownPicture};
