//! When a command can run. Say what it really needs, not which panel it belongs to, and test the same thing the
//! command works on.

use crate::keys::Panel;
use crate::{App, TimelineTool, ViewTool};
use app_project::Address;

/// Why something is grey. The words are in `app_labels` under `reason.`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reason(pub &'static str);

/// What must be true. `Err` = the reason it can not run now.
#[derive(Clone, Copy)]
pub enum Need {
    /// For commands that always do something.
    Always,
    Comp,
    Layers,
    /// Picked layers, at least one not locked.
    Targets,
    Undo,
    Redo,
    /// Another tool in the viewer than this one.
    OtherTool(ViewTool),
    /// Anything else, for one command or a family. Give the function a name that says it.
    Check(fn(&App) -> Result<(), Reason>),
}

pub(crate) fn when(ok: bool, reason: &'static str) -> Result<(), Reason> {
    if ok { Ok(()) } else { Err(Reason(reason)) }
}

impl Need {
    pub fn check(self, app: &App) -> Result<(), Reason> {
        match self {
            Self::Always => Ok(()),
            Self::Comp => when(app.comp().is_some(), "no_comp"),
            Self::Layers => {
                Self::Comp.check(app)?;
                when(app.comp().is_some_and(|c| c.layers().next().is_some()), "no_layers")
            }
            Self::Targets => {
                Self::Layers.check(app)?;
                when(!app.selected().is_empty(), "no_layer_selected")?;
                when(!app.targets().is_empty(), "locked")
            }
            Self::Undo => when(app.store.next_undo().is_some(), "nothing_to_undo"),
            Self::Redo => when(app.store.next_redo().is_some(), "nothing_to_redo"),
            // Selection is in both panels, each with its own tool.
            Self::OtherTool(ViewTool::Select) if app.panel == Some(Panel::Timeline) => {
                when(app.session.timeline.tool != TimelineTool::Select, "already_there")
            }
            Self::OtherTool(tool) => {
                // Nothing can be drawn on space.
                when(tool == ViewTool::Select || app.free_view().is_none(), "in_free_view")?;
                // The others make a comp when there is none.
                when(!matches!(tool, ViewTool::Direct | ViewTool::Eraser) || app.comp().is_some(), "no_comp")?;
                if tool == ViewTool::Cutout {
                    app.can_cut_out()?;
                }
                if tool == ViewTool::Spot {
                    // A track and a camera track both have points of his own.
                    app.some_trace().map(drop).or_else(|why| when(!app.surveys_picked().is_empty(), why.0))?;
                }
                when(app.session.view_tool != tool, "already_there")
            }
            Self::Check(check) => check(app),
        }
    }
}

/// Some target must have the value or its depth, and `wanted` must be true for at least one of them.
pub fn some_value(
    app: &App,
    param: &str,
    wanted: impl Fn(&Address) -> bool,
    reason: &'static str,
) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    let values = app.whole_values(param);
    when(!values.is_empty(), "not_for_this_layer")?;
    when(values.iter().any(wanted), reason)
}
