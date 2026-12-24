use crate::picture::EnginePicture;
use crate::work_file::WorkFile;
use app_expr::Scripts;
use app_panels::Shell;
use app_ui_kit::{Desk, Ui};
use std::path::PathBuf;
use std::sync::Arc;

/// Everything there is while the app runs.
pub struct Window {
    pub desk: Desk,
    shell: Shell,
    picture: Option<EnginePicture>,
    work: Option<WorkFile>,
}

impl Window {
    /// `folder` = where his work is kept. `None` keeps nothing, for tests.
    pub fn new(cc: &eframe::CreationContext<'_>, folder: Option<PathBuf>) -> std::io::Result<Self> {
        app_ui_kit::install(&cc.egui_ctx);
        let picture = cc.wgpu_render_state.clone().map(|s| EnginePicture::start(s, &cc.egui_ctx)).transpose()?;
        let mut desk = Desk::default();
        desk.app.expressions = Some(Arc::new(Scripts));
        let work = folder.map(|folder| {
            let (work, store) = WorkFile::open(&folder);
            desk.app.store = store;
            work
        });
        let first = desk.app.store.project().comps().next().map(|c| c.id);
        if let Some(comp) = first {
            desk.app.open_comp(comp);
        }
        Ok(Self { desk, shell: Shell::default(), picture, work })
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let divide = self.shell.picture_divide();
        let picture = self.picture.as_mut().and_then(|p| p.picture(&self.desk.app, divide));
        self.shell.show(ui, &mut self.desk, picture);
        // What he did in this frame is asked for at once, not in the next one.
        if let Some(picture) = &mut self.picture {
            picture.picture(&self.desk.app, self.shell.picture_divide());
        }
        if let Some(work) = &mut self.work {
            work.keep(&self.desk.app.store);
        }
    }

    fn on_exit(&mut self) {
        if let Some(work) = &mut self.work {
            work.close(&self.desk.app.store);
        }
    }
}
