//! The tools of the viewer: what the pointer does there. The ONE list, for the pie menu, the button in the header, the
//! sign beside the pointer and the keys.

use crate::{ActsOn, Command, Need};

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
}

impl ViewTool {
    /// In the order of the pie menu. It never changes: the hand remembers it.
    pub const ALL: [Self; 10] = [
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
        }
    }

    /// The four shapes made from numbers, which share a place in the pie.
    pub fn is_form(self) -> bool {
        matches!(self, Self::Rectangle | Self::Ellipse | Self::Polygon | Self::Star)
    }

    pub fn paints(self) -> bool {
        matches!(self, Self::Brush | Self::Eraser)
    }
}

/// `tool.select` is not here: the timeline has a tool with that name too.
pub fn commands() -> Vec<Command> {
    let tools = ViewTool::ALL.into_iter().filter(|t| *t != ViewTool::Select);
    let command = |tool: ViewTool| {
        Command::new(tool.command(), Need::Always, ActsOn::NotLayers, move |app| {
            app.session.view_tool = tool;
            Ok(())
        })
    };
    tools.map(command).collect()
}
