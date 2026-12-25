//! The window: opens it, hands the panels their desk, shows what the engine makes, and looks after the work on disk.

mod ai;
mod beside;
mod export;
mod file_dialogs;
mod first_start;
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
pub use first_start::begin_with_a_copy;
pub use log_file::write_log_in;
pub use one_window::{Leaving, OneWindow};
pub use picture::graphics_setup;
pub use window::{SCENES_FOLDER, Window};

/// The name of the app. A quick build says which one it is, as several can lie side by side.
pub fn name_of_this_build() -> String {
    let name = app_labels::text("app.name");
    app_update::quick_build().map_or_else(|| name.to_owned(), |quick| format!("{name} {quick}"))
}
