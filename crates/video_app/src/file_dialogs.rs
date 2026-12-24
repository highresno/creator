//! The system's own windows for choosing files, and its file explorer. They run beside the app: it never stands still
//! while one is open.

use app_format::EXTENSION;
use app_project::ItemId;
use app_ui_kit::Context;
use rfd::{AsyncFileDialog, FileHandle};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::process::Command as Program;
use std::sync::mpsc::{Receiver, Sender, channel};

/// What a dialog was for, with what the app needs when he has chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog<For> {
    Files(For),
    OpenProject,
    SaveProjectAs,
    ExportPlace,
    /// Of this Output in Render.
    FilmPlace(ItemId),
    Font,
}

pub struct FileDialogs<For> {
    ctx: Context,
    sender: Sender<(Dialog<For>, Vec<PathBuf>)>,
    chosen: Receiver<(Dialog<For>, Vec<PathBuf>)>,
    /// One at a time.
    open: bool,
}

impl<For: Copy + Send + 'static> FileDialogs<For> {
    pub fn new(ctx: &Context) -> Self {
        let (sender, chosen) = channel();
        Self { ctx: ctx.clone(), sender, chosen, open: false }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// `several`: more than one file may be chosen. `folder` = where it opens. `frame` = the window it stands over.
    pub fn open(&mut self, what: Dialog<For>, several: bool, folder: Option<PathBuf>, frame: &eframe::Frame) {
        if self.open {
            return;
        }
        let mut dialog = AsyncFileDialog::new().set_parent(frame);
        if let Some(folder) = folder.filter(|f| f.is_dir()) {
            dialog = dialog.set_directory(folder);
        }
        match what {
            Dialog::Files(_) => {}
            Dialog::Font => dialog = dialog.add_filter(app_labels::text("file.font"), &["ttf", "otf", "ttc", "otc"]),
            _ => dialog = dialog.add_filter(app_labels::text("file.project"), &[EXTENSION]),
        }
        match what {
            Dialog::Files(_) if several => self.wait(what, dialog.pick_files(), |files| files),
            Dialog::Files(_) | Dialog::OpenProject | Dialog::Font => {
                self.wait(what, dialog.pick_file(), |file| vec![file])
            }
            Dialog::ExportPlace | Dialog::FilmPlace(_) => {}
            Dialog::SaveProjectAs => {
                let name = format!("{}.{EXTENSION}", app_labels::text("file.project_name"));
                self.wait(what, dialog.set_file_name(name).save_file(), |file| vec![file]);
            }
        }
    }

    /// Where a film goes. The system asks before he takes the place of another.
    pub fn save_film(&mut self, what: Dialog<For>, now: &Path, frame: &eframe::Frame) {
        if self.open {
            return;
        }
        let name = now.file_name().unwrap_or_default().to_string_lossy();
        let mut dialog = AsyncFileDialog::new().set_parent(frame).set_file_name(name);
        if let Some(folder) = now.parent().filter(|f| f.is_dir()) {
            dialog = dialog.set_directory(folder);
        }
        let dialog = dialog.add_filter(app_labels::text("file.film"), &["mov"]);
        self.wait(what, dialog.save_file(), |file| vec![file]);
    }

    /// What he chose, once. Closing the dialog gives no files.
    pub fn take(&mut self) -> Option<(Dialog<For>, Vec<PathBuf>)> {
        let chosen = self.chosen.try_recv().ok()?;
        self.open = false;
        Some(chosen)
    }

    fn wait<T: 'static>(
        &mut self,
        what: Dialog<For>,
        answer: impl Future<Output = Option<T>> + Send + 'static,
        files: fn(T) -> Vec<FileHandle>,
    ) {
        self.open = true;
        let (ctx, sender) = (self.ctx.clone(), self.sender.clone());
        std::thread::spawn(move || {
            let files = pollster::block_on(answer).map(files).unwrap_or_default();
            // Nobody listens any more: the app has closed.
            let _ = sender.send((what, files.iter().map(|f| f.path().to_path_buf()).collect()));
            ctx.request_repaint();
        });
    }
}

/// Opens the folder a file is in, with the file marked where the system can do that.
pub fn show_in_folder(file: &Path) {
    let run = if cfg!(windows) {
        // The comma belongs there, and the path comes after it by itself so that one with spaces works.
        Program::new("explorer").arg("/select,").arg(file).spawn()
    } else {
        Program::new("xdg-open").arg(file.parent().unwrap_or(file)).spawn()
    };
    if let Err(why) = run {
        log::error!("the folder of {} could not be shown: {why}", file.display());
    }
}
