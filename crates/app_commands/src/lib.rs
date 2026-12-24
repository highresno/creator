//! Everything the app can do. A key, a menu row, a button and search all run the same command, so each thing is
//! built once. Every command says when it can run; what would do nothing is grey, with the reason.

mod add_cmds;
mod app;
mod command;
mod comp_cmds;
mod edit_cmds;
mod files;
mod key_cmds;
pub mod keys;
mod layer_cmds;
mod layout_cmds;
mod media;
mod name_cmds;
mod needs;
mod paint_cmds;
mod part_cmds;
mod registry;
mod shape_cmds;
mod text_cmds;
mod time_cmds;
mod value_cmds;
mod values;
mod view_cmds;
mod view_tools;

pub use app::{App, Copied, Notice, Pointed, Session, ViewRequest};
pub use command::{ActsOn, Command, Refused};
pub use comp_cmds::Tabs;
pub use files::{AppFiles, FilesFor};
pub use layout_cmds::{LayoutFacts, LayoutRequest};
pub use media::{MediaPlace, MediaSession};
pub use needs::{Need, Reason};
pub use registry::Registry;
pub use values::{Link, Part, frame_rates};
pub use view_tools::ViewTool;
