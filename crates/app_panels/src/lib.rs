//! The panels, put together from `app_ui_kit`. Nothing here draws its own controls, reads a key or keeps a copy of the
//! project: a panel asks the `Desk` what is there, shows it, and hands back commands and changes.

mod assets;
mod beside;
mod closing;
mod comp_menus;
mod corner;
mod cutouts;
mod docking;
mod easing;
mod export;
mod files;
mod kept;
mod label_menu;
mod layer_menus;
mod linked;
mod media;
mod media_drop;
mod nodes;
mod notices;
mod picking_box;
mod play_through;
mod properties;
mod scenes;
mod search;
mod settings;
mod shell;
mod thumb;
mod timeline;
mod top_bar;
mod updates;
mod viewer;
mod viewer_tools;

pub use kept::Kept;
pub use shell::{Shell, ShownPicture, ShownPictures, WantedPicture};
