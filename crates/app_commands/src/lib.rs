//! Everything the app can do. A key, a menu row, a button and search all run the same command, so each thing is
//! built once. Every command says when it can run; what would do nothing is grey, with the reason.

mod add_cmds;
mod app;
mod command;
mod comp_cmds;
mod drawing;
mod edit_cmds;
mod export;
mod file_cmds;
mod files;
mod guide_cmds;
pub mod habits;
mod ink;
mod key_cmds;
pub mod keys;
mod layer_cmds;
mod layout_cmds;
mod letters;
pub mod media;
mod media_cmds;
mod name_cmds;
mod needs;
pub mod nodes;
mod paint_cmds;
mod part_cmds;
mod place_cmds;
mod place_media;
pub mod places;
mod preferences;
mod registry;
mod routes;
mod shape_cmds;
pub mod shelf;
mod space_cmds;
mod text_cmds;
mod time_cmds;
mod value_cmds;
mod values;
mod view;
mod view_cmds;
mod view_tools;

pub use app::{App, Copied, Notice, Pointed, Session, ViewRequest, Zoom};
pub use app_media::FilmKind;
pub use command::{ActsOn, Command, Refused};
pub use comp_cmds::Tabs;
pub use drawing::{
    DragView, GradientLine, GuideLine, HeldKeys, Landed, MASK, Pointer, Pressed, Target, ToolDrag, ToolShape, Under,
};
pub use export::{ExportChoice, ExportDesk, ExportProgress};
pub use files::{AppFiles, FileRequest, FilesFor};
pub use habits::Habits;
pub use layout_cmds::{LayoutFacts, LayoutRequest};
pub use letters::Letters;
pub use media::{Column, Entry, MediaPlace, MediaSession, MediaView, Offered, Pick, Search};
pub use needs::{Need, Reason};
pub use place_media::{add_media_layer, covering, media_length};
pub use preferences::{Preferences, SettingsPage};
pub use registry::Registry;
pub use routes::{Route, Routes, Step};
pub use shelf::Shelf;
pub use values::{Link, Part, frame_rates};
pub use view::{AXIS_KEYS, Guide, Operation, Shape, ViewSettings};
pub use view_tools::ViewTool;
