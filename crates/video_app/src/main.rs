#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use video_app::{AI_FOLDER, OneWindow, SCENES_FOLDER, Window, graphics_setup, let_go_of_file, write_log_in};

/// The app's own folder. A code name, so that a new name for the app never loses his work.
const FOLDER: &str = "video_app";
/// Experimental has its own, so that it can never harm what Stable has.
const FOLDER_EXPERIMENTAL: &str = "video_app_experimental";

const SIGN: &[u8] = include_bytes!("../icon/app.png");

fn main() -> eframe::Result {
    if app_update::finish() {
        return Ok(());
    }
    let folder = own_folder();
    // A file he has double-clicked, or let go of on the sign of the app.
    let files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).filter(|f| f.is_file()).collect();
    let files: Vec<PathBuf> = files.into_iter().filter_map(|f| std::path::absolute(f).ok()).collect();
    let mut only = None;
    if let Some(folder) = &folder {
        let begun = begin_with_what_stable_has(folder);
        only = OneWindow::open(folder, &files);
        if only.is_none() {
            return Ok(());
        }
        write_log_in(folder);
        if let Err(why) = begun {
            log::error!("what Stable has could not be copied: {why}");
        }
    }
    let title = app_labels::text("app.name");
    let viewport = app_ui_kit::ViewportBuilder::default().with_title(title).with_maximized(true).with_app_id(FOLDER);
    let viewport = viewport.with_min_inner_size(app_ui_kit::tokens::WINDOW_LEAST);
    // The top bar has what the frame of Windows had: `app_ui_kit::window_frame`.
    let viewport = viewport.with_decorations(false);
    let viewport = match eframe::icon_data::from_png_bytes(SIGN) {
        Ok(sign) => viewport.with_icon(sign),
        Err(_) => viewport,
    };
    let options = eframe::NativeOptions { viewport, wgpu_options: graphics_setup(), ..Default::default() };
    let result = eframe::run_native(
        FOLDER,
        options,
        Box::new(|cc| {
            let mut window = Window::new(cc, folder)?;
            window.leaving = only.map(|o| o.watch(&cc.egui_ctx)).unwrap_or_default();
            window.dropped(files);
            Ok(Box::new(window))
        }),
    );
    if let Err(why) = &result {
        log::error!("the window could not open: {why}");
    }
    result
}

fn own_folder() -> Option<PathBuf> {
    let home = app_format::data_home()?;
    Some(match app_update::own_build() {
        Some((app_update::Channel::Experimental, _)) => home.join(FOLDER_EXPERIMENTAL),
        _ => home.join(FOLDER),
    })
}

/// The first time Experimental runs it gets a copy of his work and settings from Stable.
fn begin_with_what_stable_has(folder: &Path) -> std::io::Result<()> {
    let stable = folder.with_file_name(FOLDER);
    if folder.exists() || !stable.is_dir() {
        return Ok(());
    }
    // Whole or not at all, else it would go on with half of it for ever.
    let half = folder.with_extension("new");
    copy_all(&stable, &half)?;
    let_go_of_file(&half);
    std::fs::rename(half, folder)
}

/// Files that can be made again, or are in use, stay behind.
const STAY: [&str; 9] = [
    AI_FOLDER,
    "light_copies",
    SCENES_FOLDER,
    "autosave",
    "log.txt",
    "log.before.txt",
    "app.lock",
    "come_forward",
    "starting",
];

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (path, new) = (entry.path(), to.join(entry.file_name()));
        if STAY.iter().any(|s| entry.file_name() == *s) || new.is_file() {
            continue;
        }
        if path.is_dir() { copy_all(&path, &new)? } else { std::fs::copy(&path, &new).map(drop)? }
    }
    Ok(())
}
