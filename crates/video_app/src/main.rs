#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use video_app::{Window, graphics_setup, write_log_in};

/// The app's own folder. A code name, so that a new name for the app never loses his work.
const FOLDER: &str = "video_app";

fn main() -> eframe::Result {
    let folder = own_folder();
    if let Some(folder) = &folder {
        write_log_in(folder);
    }
    let title = app_labels::text("app.name");
    let viewport = app_ui_kit::ViewportBuilder::default().with_title(title).with_maximized(true).with_app_id(FOLDER);
    let options = eframe::NativeOptions { viewport, wgpu_options: graphics_setup(), ..Default::default() };
    let result = eframe::run_native(FOLDER, options, Box::new(|cc| Ok(Box::new(Window::new(cc, folder)?))));
    if let Err(why) = &result {
        log::error!("the window could not open: {why}");
    }
    result
}

fn own_folder() -> Option<PathBuf> {
    let home = std::env::var_os("APPDATA").or_else(|| std::env::var_os("XDG_DATA_HOME")).map(PathBuf::from);
    let home = home.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?;
    Some(home.join(FOLDER))
}
