//! The tools of the viewer: what the pointer does there. The ONE list, for the pie menu, the button in the header, the
//! sign beside the pointer and the keys.

use crate::keys::Panel;
use crate::{ActsOn, Command, Need, TimelineTool};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum ViewTool {
    #[default]
    Select,
    /// Single points, handles and sides of shapes.
    Direct,
    Pen,
    Rectangle,
    Ellipse,
    Polygon,
    Star,
    Brush,
    Eraser,
    Text,
    /// Paints roughly on what is to be cut out of a film.
    Cutout,
    /// A place of his own on a track.
    Spot,
}

impl ViewTool {
    /// In the order of the pie menu. It never changes: the hand remembers it. One that came later is at the end.
    pub const ALL: [Self; 12] = [
        Self::Select,
        Self::Direct,
        Self::Pen,
        Self::Rectangle,
        Self::Ellipse,
        Self::Polygon,
        Self::Star,
        Self::Brush,
        Self::Eraser,
        Self::Text,
        Self::Cutout,
        Self::Spot,
    ];

    /// The command that picks it. Its icon and its name have the same code name.
    pub fn command(self) -> &'static str {
        match self {
            Self::Select => "tool.select",
            Self::Direct => "tool.direct",
            Self::Pen => "tool.pen",
            Self::Rectangle => "tool.rect",
            Self::Ellipse => "tool.ellipse",
            Self::Polygon => "tool.polygon",
            Self::Star => "tool.star",
            Self::Brush => "paint.brush",
            Self::Eraser => "paint.eraser",
            Self::Text => "text.tool",
            Self::Cutout => "tool.cutout",
            Self::Spot => "tool.spot",
        }
    }

    /// All but the ones that only work on a film have a place in the pie menu.
    pub fn is_in_pie(self) -> bool {
        !matches!(self, Self::Cutout | Self::Spot)
    }

    /// It takes hold of what is there.
    pub fn is_picking(self) -> bool {
        matches!(self, Self::Select | Self::Direct)
    }

    /// The four shapes made from numbers, which share a place in the pie.
    pub fn is_form(self) -> bool {
        matches!(self, Self::Rectangle | Self::Ellipse | Self::Polygon | Self::Star)
    }

    pub fn paints(self) -> bool {
        matches!(self, Self::Brush | Self::Eraser)
    }
}

pub fn commands() -> Vec<Command> {
    let command = |tool: ViewTool| {
        Command::new(tool.command(), Need::OtherTool(tool), ActsOn::NotLayers, move |app| {
            if tool == ViewTool::Select && app.panel == Some(Panel::Timeline) {
                app.session.timeline.tool = TimelineTool::Select;
            } else {
                app.session.view_tool = tool;
            }
            Ok(())
        })
    };
    ViewTool::ALL.map(command).into()
}
