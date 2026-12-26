//! The window: opens it, hands the panels their desk, shows what the engine makes, and looks after the work on disk.

mod ai;
mod along;
mod beside;
mod choosing;
mod clock;
mod export;
mod film_queue;
mod first_start;
mod going;
mod half_films;
mod his_file;
mod kept_files;
mod library_files;
mod log_file;
mod moving;
mod one_window;
mod picture;
mod project_files;
mod quick_work;
mod sign;
mod sound;
mod this_build;
mod thumbnails;
mod view_file;
mod window;
mod work_file;

pub use ai::AI_FOLDER;
pub use first_start::begin_with_a_copy;
pub use log_file::write_log_in;
pub use one_window::{Leaving, OneWindow};
pub use picture::graphics_setup;
pub use quick_work::bring_quick_work;
pub use this_build::{name_of_this_build, own_build, quick_build};
pub use window::{CLEAN_FOLDER, CUTOUTS_FOLDER, SCENES_FOLDER, SURVEYS_FOLDER, Window};
