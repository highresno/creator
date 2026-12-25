//! The window: opens it, hands the panels their desk, shows what the engine makes, and looks after the work on disk.

mod ai;
mod beside;
mod export;
mod file_dialogs;
mod half_films;
mod his_file;
mod kept_files;
mod library_files;
mod log_file;
mod moving;
mod one_window;
mod picture;
mod project_files;
mod sound;
mod thumbnails;
mod view_file;
mod window;
mod work_file;

pub use ai::AI_FOLDER;
pub use log_file::write_log_in;
pub use one_window::{Leaving, OneWindow};
pub use picture::graphics_setup;
pub use window::{SCENES_FOLDER, Window};
pub use work_file::let_go_of_file;
