use super::Edit;
use crate::{AnyId, CompId};
use crate::{EditError, GroupId, Home, LayerGroup, LayerId, Marker, MarkerId, Name, Thing};
use app_time::Frame;

impl Edit<'_> {
    /// A marker on a comp or a layer.
    pub fn add_marker(&mut self, owner: Thing, frame: Frame) -> Result<MarkerId, EditError> {
        let id = self.new_id();
        self.markers(owner)?.push(Marker { id, frame, length: Frame(0), name: None, color: None });
        self.file(id, if let Thing::Comp(comp) = owner { Home::Comp(comp) } else { Home::Holder(owner) });
        Ok(id)
    }

    pub fn marker(&mut self, id: MarkerId) -> Result<&mut Marker, EditError> {
        let markers = self.markers(self.marker_owner(id)?)?;
        markers.iter_mut().find(|m| m.id == id).ok_or(EditError::Missing("the marker"))
    }

    pub(super) fn marker_owner(&self, id: MarkerId) -> Result<Thing, EditError> {
        match self.project.homes.get(&id.number()) {
            Some(Home::Comp(comp)) => Ok(Thing::Comp(*comp)),
            Some(Home::Holder(holder)) => Ok(*holder),
            _ => Err(EditError::Missing("the marker")),
        }
    }

    pub(super) fn markers(&mut self, owner: Thing) -> Result<&mut Vec<Marker>, EditError> {
        match owner {
            Thing::Comp(id) => Ok(&mut self.comp(id)?.markers),
            Thing::Layer(id) => Ok(&mut self.layer(id)?.markers),
            _ => Err(EditError::Missing("something that can have markers")),
        }
    }

    pub fn add_group(&mut self, comp: CompId, layers: Vec<LayerId>) -> Result<GroupId, EditError> {
        let id = self.new_id();
        let groups = &mut self.comp(comp)?.groups;
        let name = Name::next("group", groups.iter().map(|g| &g.name));
        groups.push(LayerGroup { id, name, layers });
        self.file(id, Home::Comp(comp));
        Ok(id)
    }

    pub fn group(&mut self, id: GroupId) -> Result<&mut LayerGroup, EditError> {
        let comp = self.home_comp(Thing::Group(id))?;
        let groups = &mut self.comp(comp)?.groups;
        groups.iter_mut().find(|g| g.id == id).ok_or(EditError::Missing("the group"))
    }
}
