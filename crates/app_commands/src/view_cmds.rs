//! What is asked of the window: search, where the panels look, and what is drawn over the picture.

use crate::keys::Panel;
use crate::needs::{Reason, when};
use crate::{ActsOn, App, Command, Need, Operation, Side, ViewRequest, ViewSettings, Zoom};
use app_project::{ColorView, EditError};

pub fn commands() -> Vec<Command> {
    let mut all = vec![
        ask("app.search", Need::Always, ViewRequest::OpenSearch),
        ask("view.frame_comp", Need::Comp, ViewRequest::Zoom(Zoom::Comp)).in_panel(Panel::Viewer),
        ask("view.frame_all", Need::Comp, ViewRequest::Zoom(Zoom::All)).in_panel(Panel::Viewer),
        ask("view.frame_selected", Need::Comp, ViewRequest::Zoom(Zoom::Picked)).in_panel(Panel::Viewer),
        ask("view.actual_pixels", Need::Comp, ViewRequest::Zoom(Zoom::Percent(100.0))).in_panel(Panel::Viewer),
        ask("properties.frame_selected", Need::Layers, ViewRequest::FrameSelected(Panel::Properties))
            .in_panel(Panel::Properties),
        ask("properties.frame_all", Need::Layers, ViewRequest::FrameAll(Panel::Properties)).in_panel(Panel::Properties),
        ask("properties.toggle_list", Need::Check(one_shown), ViewRequest::ToggleList(Panel::Properties))
            .in_panel(Panel::Properties),
        ask("key.menu", Need::Targets, ViewRequest::OpenKeyMenu),
        ask("view.transform", Need::Comp, ViewRequest::PickColorView).in_panel(Panel::Viewer),
        Command { needs: Need::Check(flat_view), ..turn("view.rulers", |view| &mut view.rulers) },
        Command { needs: Need::Check(flat_view), ..turn("view.pixel_grid", |view| &mut view.pixel_grid) },
        Command { needs: Need::Comp, ..turn("view.dots", |view| &mut view.dots) },
        Command { needs: Need::Comp, ..turn("view.clean", |view| &mut view.clean) },
        Command::new("tool.menu", Need::Check(has_tools), ActsOn::NotLayers, |app| {
            let panel = app.panel.unwrap_or(Panel::Viewer);
            app.requests.push(ViewRequest::OpenTools(panel));
            Ok(())
        }),
    ];
    all.extend([
        ask("view.free_3d", Need::Check(can_look_freely), ViewRequest::TurnFreeView),
        Command {
            needs: Need::Check(from_outside),
            ..turn("view.camera_picture", |view| &mut view.camera_picture.is_on)
        },
        ask("view.camera", Need::Check(can_look_through_camera), ViewRequest::LookThroughCamera),
        ask("view.front", Need::Check(can_look_freely), ViewRequest::LookFrom(Side::Front)),
        ask("view.right", Need::Check(can_look_freely), ViewRequest::LookFrom(Side::Right)),
        ask("view.top", Need::Check(can_look_freely), ViewRequest::LookFrom(Side::Top)),
        ask("view.opposite", Need::Check(can_look_freely), ViewRequest::LookFrom(Side::Opposite)),
        ask("view.camera_here", Need::Check(can_go_here), ViewRequest::CameraHere),
    ]);
    let steps = [("800", 800.0), ("400", 400.0), ("200", 200.0), ("50", 50.0), ("25", 25.0), ("12", 12.5)];
    let zoom = |(name, percent)| {
        ask(format!("view.zoom_{name}"), Need::Comp, ViewRequest::Zoom(Zoom::Percent(percent))).in_panel(Panel::Viewer)
    };
    all.extend(steps.map(zoom));
    let use_agx = |app: &mut App| app.set_color_view(ColorView::Agx);
    all.push(Command::new(USE_AGX, Need::Check(can_use_agx), ActsOn::WholeComp, use_agx));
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

/// The comp is seen as Blender shows its scenes, which is not how the app shows light by itself.
pub(crate) const USE_AGX: &str = "comp.use_agx";

fn can_use_agx(app: &App) -> Result<(), Reason> {
    let comp = app.comp().ok_or(Reason("no_comp"))?;
    when(comp.color_view != ColorView::Agx, "already_there")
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

fn one_shown(app: &App) -> Result<(), Reason> {
    Need::Layers.check(app)?;
    when(!app.selected().is_empty(), "no_layer_selected")
}

fn has_space(app: &App) -> Result<(), Reason> {
    Need::Layers.check(app)?;
    when(app.has_space(), "nothing_in_space")
}

/// The clean view is always the picture of the comp, so nothing would be seen of it.
fn can_look_freely(app: &App) -> Result<(), Reason> {
    has_space(app)?;
    when(!app.session.view.clean, "in_clean_view")
}

fn can_look_through_camera(app: &App) -> Result<(), Reason> {
    can_look_freely(app)?;
    when(app.free_view().is_some(), "already_there")
}

fn from_outside(app: &App) -> Result<(), Reason> {
    has_space(app)?;
    when(app.free_view().is_some(), "not_in_free_view")
}

fn can_go_here(app: &App) -> Result<(), Reason> {
    from_outside(app)?;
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
