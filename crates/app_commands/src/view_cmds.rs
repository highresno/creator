//! What is asked of the window: search, where the panels look, and what is drawn over the picture.

use crate::keys::Panel;
use crate::needs::{Reason, when};
use crate::{ActsOn, App, Command, Need, Operation, ViewRequest, ViewSettings, Zoom};
use app_project::{ColorView, EditError};

pub fn commands() -> Vec<Command> {
    let mut all = vec![
        ask("app.search", Need::Always, ViewRequest::OpenSearch),
        ask("view.frame_comp", Need::Comp, ViewRequest::Zoom(Zoom::Comp)),
        ask("view.frame_all", Need::Comp, ViewRequest::Zoom(Zoom::All)),
        ask("view.frame_selected", Need::Comp, ViewRequest::Zoom(Zoom::Picked)),
        ask("view.actual_pixels", Need::Comp, ViewRequest::Zoom(Zoom::Percent(100.0))),
        ask("properties.frame_selected", Need::Layers, ViewRequest::FrameSelected(Panel::Properties)),
        ask("properties.frame_all", Need::Layers, ViewRequest::FrameAll(Panel::Properties)),
        ask("properties.toggle_list", Need::Always, ViewRequest::ToggleList(Panel::Properties)),
        ask("key.menu", Need::Targets, ViewRequest::OpenKeyMenu),
        ask("view.transform", Need::Comp, ViewRequest::PickColorView),
        Command { needs: Need::Check(flat_view), ..turn("view.rulers", |view| &mut view.rulers) },
        Command { needs: Need::Check(flat_view), ..turn("view.pixel_grid", |view| &mut view.pixel_grid) },
        turn("view.dots", |view| &mut view.dots),
        turn("view.clean", |view| &mut view.clean),
        Command::new("tool.menu", Need::Check(has_tools), ActsOn::NotLayers, |app| {
            let panel = app.panel.unwrap_or(Panel::Viewer);
            app.requests.push(ViewRequest::OpenTools(panel));
            Ok(())
        }),
    ];
    all.extend([
        ask("view.free_3d", Need::Check(has_space), ViewRequest::TurnFreeView),
        ask("view.camera_here", Need::Check(can_go_here), ViewRequest::CameraHere),
    ]);
    let steps = [("800", 800.0), ("400", 400.0), ("200", 200.0), ("50", 50.0), ("25", 25.0), ("12", 12.5)];
    let zoom =
        |(name, percent)| ask(format!("view.zoom_{name}"), Need::Comp, ViewRequest::Zoom(Zoom::Percent(percent)));
    all.extend(steps.map(zoom));
    all.extend(Operation::ALL.map(|o| ask(o.command(), Need::Check(can_be_moved), ViewRequest::Transform(o))));
    all
}

pub(crate) fn ask(id: impl Into<String>, need: Need, request: ViewRequest) -> Command {
    Command::new(id, need, ActsOn::NotLayers, move |app| {
        app.requests.push(request);
        Ok(())
    })
}

fn turn(id: &'static str, which: fn(&mut ViewSettings) -> &mut bool) -> Command {
    Command::new(id, Need::Always, ActsOn::NotLayers, move |app| {
        let on = which(&mut app.session.view);
        *on = !*on;
        Ok(())
    })
}

impl App {
    /// For the comp he is in.
    pub fn set_color_view(&mut self, view: ColorView) -> Result<(), EditError> {
        let Some(comp) = self.session.comp else { return Ok(()) };
        self.store.edit("step.color_view", self.place(), |e| {
            e.comp(comp)?.color_view = view;
            Ok(())
        })
    }
}

fn has_space(app: &App) -> Result<(), Reason> {
    Need::Layers.check(app)?;
    when(app.has_space(), "nothing_in_space")
}

fn can_go_here(app: &App) -> Result<(), Reason> {
    has_space(app)?;
    when(app.free_view().is_some(), "not_in_free_view")?;
    let camera = app.comp().zip(app.now()).and_then(|(comp, now)| app.eval().camera(comp, now));
    when(camera.is_some(), "no_camera")?;
    when(app.camera_to_move().is_some(), "locked")
}

/// What lies on the flat picture is not there when space is looked at from outside.
pub(crate) fn flat_view(app: &App) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    when(app.free_view().is_none(), "in_free_view")
}

fn has_tools(app: &App) -> Result<(), Reason> {
    match app.panel {
        // Drawing where there is no comp makes one.
        None | Some(Panel::Viewer) => Ok(()),
        Some(Panel::Timeline) => Need::Comp.check(app),
        _ => when(false, "no_tools_here"),
    }
}

fn can_be_moved(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!app.target_values("position").is_empty(), "not_for_this_layer")
}
