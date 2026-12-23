use app_project::{Address, Comp, CompId, Layer, LayerId, Owner, Place, Store};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

/// What is open and picked. Not part of the project: never saved with it and never an undo step.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Session {
    pub comp: Option<CompId>,
    pub frame: Frame,
    /// Picked layers. May hold layers that are gone (after undo); ask [`App::selected`].
    pub picked: BTreeSet<LayerId>,
    /// The one Properties shows, always one of the picked.
    pub active: Option<LayerId>,
    pub auto_key: bool,
    pub playing: bool,
}

/// Something only the window can do. The command asks; the panel does it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewRequest {
    FrameSelection,
    FrameAll,
    OpenSearch,
}

/// The project and what is picked in it. No window, no graphics card: every action can be tested with this alone.
#[derive(Debug, Default)]
pub struct App {
    pub store: Store,
    pub session: Session,
    pub requests: Vec<ViewRequest>,
}

impl App {
    pub fn comp(&self) -> Option<&Arc<Comp>> {
        self.store.project().comp(self.session.comp?)
    }

    /// The picked layers that are there, from the bottom up.
    pub fn selected(&self) -> Vec<&Arc<Layer>> {
        let Some(comp) = self.comp() else { return Vec::new() };
        comp.draw_order().into_iter().filter(|l| self.session.picked.contains(&l.id)).collect()
    }

    /// What an action works on: every picked layer that is not on a locked track. The ONE place this rule is.
    pub fn targets(&self) -> Vec<LayerId> {
        let Some(comp) = self.comp() else { return Vec::new() };
        self.selected().iter().filter(|l| !comp.is_locked(l)).map(|l| l.id).collect()
    }

    /// The addresses of one value on every target that has it.
    pub fn target_values(&self, param: &str) -> Vec<Address> {
        let Some(comp) = self.session.comp else { return Vec::new() };
        let all = self.targets().into_iter().map(|layer| Address::new(Owner::Layer { comp, layer }, param));
        all.filter(|a| self.store.project().prop(a).is_some()).collect()
    }

    pub fn place(&self) -> Place {
        Place { comp: self.session.comp }
    }

    pub fn pick(&mut self, layers: impl IntoIterator<Item = LayerId>) {
        self.session.picked = layers.into_iter().collect();
        self.session.active = self.session.picked.last().copied();
    }

    /// The time the picture is worked out for never goes before 0.
    pub fn go_to(&mut self, frame: Frame) {
        self.session.frame = frame.max(Frame(0));
    }
}
