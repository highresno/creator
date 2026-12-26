#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use video_app::{
    OneWindow, Window, begin_with_a_copy, bring_quick_work, graphics_setup, name_of_this_build, own_build, quick_build,
    write_log_in,
};

/// The app's own folder. A code name, so that a new name for the app never loses his work.
const FOLDER: &str = "video_app";
/// Experimental has its own, so that it can never harm what Stable has. So has every quick build, for the same reason.
const FOLDER_EXPERIMENTAL: &str = "video_app_experimental";
const FOLDER_QUICK: &str = "video_app_quick_";

fn main() -> eframe::Result {
    // The helper for cutouts is this program too, started by the app itself.
    if app_cutout::help() || app_update::finish() {
        return Ok(());
    }
    let folder = own_folder();
    // A file he has double-clicked, or let go of on the sign of the app.
    let files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).filter(|f| f.is_file()).collect();
    let files: Vec<PathBuf> = files.into_iter().filter_map(|f| std::path::absolute(f).ok()).collect();
    let mut only = None;
    let mut quick_work_came = false;
    if let Some(folder) = &folder {
        let begun = begin_with_a_copy(folder, &folder.with_file_name(copied_from()));
        only = OneWindow::open(folder, &files);
        if only.is_none() {
            return Ok(());
        }
        write_log_in(folder);
        if let Err(why) = begun {
            log::error!("his work could not be copied: {why}");
        }
        let is_experimental = matches!(own_build(), Some((app_update::Channel::Experimental, _)));
        quick_work_came = is_experimental && quick_build().is_none() && bring_quick_work(folder, FOLDER_QUICK);
    }
    let title = name_of_this_build();
    let viewport = app_ui_kit::ViewportBuilder::default().with_title(title).with_maximized(true).with_app_id(FOLDER);
    let viewport = viewport.with_min_inner_size(app_ui_kit::tokens::WINDOW_LEAST);
    // The top bar has what the frame of Windows had: `app_ui_kit::window_frame`.
    let viewport = viewport.with_decorations(false);
    // None of its own: `Sign` gives the window the one of the mode, and this would come over it later.
    let viewport = viewport.with_icon(eframe::egui::IconData::default());
    let options = eframe::NativeOptions { viewport, wgpu_options: graphics_setup(), ..Default::default() };
    let result = eframe::run_native(
        FOLDER,
        options,
        Box::new(|cc| {
            let mut window = Window::new(cc, folder)?;
            window.leaving = only.map(|o| o.watch(&cc.egui_ctx)).unwrap_or_default();
            window.dropped(files);
            if quick_work_came {
                window.say("message.quick_work_came");
            }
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
    Some(match (quick_build(), own_build()) {
        (Some(name), _) => home.join(format!("{FOLDER_QUICK}{name}")),
        (None, Some((app_update::Channel::Experimental, _))) => home.join(FOLDER_EXPERIMENTAL),
        _ => home.join(FOLDER),
    })
}

/// Whose work this one begins with the first time it runs.
fn copied_from() -> &'static str {
    if quick_build().is_some() { FOLDER_EXPERIMENTAL } else { FOLDER }
}
