//! What is asked of the window: search, and where the panels look.

use crate::keys::Panel;
use crate::{ActsOn, Command, Need, ViewRequest};

pub fn commands() -> Vec<Command> {
    vec![
        ask("app.search", Need::Always, ViewRequest::OpenSearch),
        ask("view.frame_all", Need::Comp, ViewRequest::FrameAll(Panel::Viewer)),
        ask("timeline.frame_all", Need::Comp, ViewRequest::FrameAll(Panel::Timeline)),
        ask("properties.toggle_list", Need::Always, ViewRequest::ToggleList(Panel::Properties)),
    ]
}

fn ask(id: &'static str, need: Need, request: ViewRequest) -> Command {
    Command::new(id, need, ActsOn::NotLayers, move |app| {
        app.requests.push(request);
        Ok(())
    })
}
