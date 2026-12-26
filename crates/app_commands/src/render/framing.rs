//! The frame of the Crop node he has picked, on the comp in the viewer. There he moves it for that comp alone.

use crate::App;
use crate::keys::Panel;
use crate::needs::when;
use crate::{Need, Reason};
use app_project::graph::{FRAME_AT, FRAMED, Flat, Framing, Lead, Spot, kind, of_line};
use app_project::{Address, EditError, Thing, Value};
use app_time::Frame;

pub(super) const NEEDS_OWN_FRAME: Need = Need::Check(has_own_frame);

fn has_own_frame(app: &App) -> Result<(), Reason> {
    let seen = app.crop_seen().ok_or(Reason("no_crop_picked"))?;
    when(seen.is_own, "frame_is_shared")?;
    when(app.may_move_crop(&seen), "linked")
}

impl App {
    /// `None` = no Crop node is picked in Render that the comp in the viewer goes through.
    pub fn crop_seen(&self) -> Option<Framing> {
        let shown = self.shown_in(Panel::Render).filter(|_| !self.layout.is_away(Panel::Render))?;
        let (project, comp) = (self.store.project(), self.session.comp?);
        let nodes = project.graph(shown.graph)?.nodes();
        let picked = nodes.iter().filter(|n| n.kind.as_str() == kind::CROP && self.session.parts.contains(&n.id));
        let crops: Vec<Spot> = picked.map(|n| shown.spot(n.id)).collect();
        if crops.is_empty() {
            return None;
        }
        self.planned().iter().find_map(|planned| {
            let facts = planned.facts.as_ref().filter(|f| f.lead == Lead::Comp(comp))?;
            let crop = facts.way.iter().find(|s| crops.contains(s))?;
            let flat = Flat::of_film(project, &planned.film)?;
            (!flat.is_off(crop)).then(|| flat.framing(crop))?
        })
    }

    /// The source may lie in something that is linked.
    pub fn may_move_crop(&self, seen: &Framing) -> bool {
        let Some(Thing::Graph(home)) = self.store.project().holder(seen.source.node) else { return false };
        !self.is_locked_graph(home)
    }

    /// In a drag that has begun: the left and top corner of the frame, on the comp. `seen` = as it was when he took hold.
    pub fn move_crop(&mut self, seen: &Framing, corner: [f64; 2]) -> Result<(), EditError> {
        let Some(share) = seen.share_at(corner) else { return Ok(()) };
        let at = |of: &str| Address::new(Thing::Item(seen.source.node), &of_line(&seen.line, of));
        self.store.drag(|e| {
            e.change_value(&at(FRAMED), Frame(0), &Value::Bool(true), false)?;
            e.change_value(&at(FRAME_AT), Frame(0), &Value::Pair(share), false)
        })
    }

    pub(super) fn share_crop(&mut self) -> Result<(), EditError> {
        let Some(seen) = self.crop_seen() else { return Ok(()) };
        let at = Address::new(Thing::Item(seen.source.node), &of_line(&seen.line, FRAMED));
        self.store
            .edit("render.share_frame", self.place(), |e| e.change_value(&at, Frame(0), &Value::Bool(false), false))
    }
}
