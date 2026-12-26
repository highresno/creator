//! Files and folders of his that were moved on the disk: the project knows where they are now.

use super::{MediaItem, Project};
use crate::graph::GraphInput;
use crate::{ParamKey, Value, item, schema};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// What became of each media item: the old one, kept so that nothing else gets its address, and the new one. `None` = it
/// was not moved.
pub(crate) type MovedMedia = HashMap<*const MediaItem, Option<(Arc<MediaItem>, Arc<MediaItem>)>>;

impl Project {
    /// `find` gives the new path of a file that is not where it was. `false` = nothing was moved.
    pub fn move_files(&mut self, find: impl Fn(&str) -> Option<String>) -> bool {
        self.follow_files(&find, &mut MovedMedia::default())
    }

    /// The same for several projects that share most of their media: they still share them afterwards.
    pub(crate) fn follow_files(&mut self, find: &impl Fn(&str) -> Option<String>, known: &mut MovedMedia) -> bool {
        let mut moved = false;
        for item in self.media.values_mut() {
            let new = known.entry(Arc::as_ptr(item)).or_insert_with(|| {
                let path = find(&item.path)?;
                Some((Arc::clone(item), Arc::new(MediaItem { path, ..MediaItem::clone(item) })))
            });
            if let Some((_, new)) = new {
                *item = Arc::clone(new);
                moved = true;
            }
        }
        let is_folder = |i: &&GraphInput| i.range.unit == schema::Unit::Folder;
        let asked = self.graphs.values().flat_map(|g| &g.inputs).filter(is_folder).map(|i| i.key.clone());
        let keys: BTreeSet<ParamKey> = asked.chain([ParamKey::new(item::FILM_FOLDER)]).collect();
        for graph in self.graphs.values_mut() {
            let of_nodes = graph.items.all().flat_map(|(_, item)| {
                item.folders(&keys).filter_map(|(key, was)| Some((item.id, key.clone(), find(was)?)))
            });
            let of_nodes: Vec<_> = of_nodes.collect();
            let first = |i: &GraphInput| if let Value::Text(was) = &i.default { find(was) } else { None };
            let of_inputs = graph.inputs.iter().filter(is_folder).filter_map(|i| Some((i.key.clone(), first(i)?)));
            let of_inputs: HashMap<_, _> = of_inputs.collect();
            if of_nodes.is_empty() && of_inputs.is_empty() {
                continue;
            }
            let graph = Arc::make_mut(graph);
            for (node, key, folder) in of_nodes {
                if let Some(prop) = graph.items.get_mut(node).and_then(|i| i.params.get_mut(key.as_str())) {
                    prop.base = Value::Text(folder.into());
                }
            }
            for input in &mut graph.inputs {
                if let Some(folder) = of_inputs.get(&input.key) {
                    input.default = Value::Text(folder.as_str().into());
                }
            }
            moved = true;
        }
        for folder in &mut self.pinned_folders {
            if let Some(path) = find(folder) {
                *folder = path.into();
                moved = true;
            }
        }
        moved
    }
}
