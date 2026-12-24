//! Clips on the same track never lie over each other. He can not make that with the pointer, so an AI can not either.

use super::Done;
use crate::refs::written;
use app_project::{LayerId, Project, Thing};
use std::collections::BTreeSet;

pub fn overlaps(project: &Project) -> BTreeSet<[LayerId; 2]> {
    let mut found = BTreeSet::new();
    for comp in project.comps() {
        for track in &comp.tracks {
            let mut clips: Vec<_> = comp.layers().filter(|l| l.track == track.id).collect();
            clips.sort_by_key(|l| (l.span.start, l.id));
            for (i, clip) in clips.iter().enumerate() {
                let over = clips.iter().skip(i + 1).take_while(|l| l.span.start < clip.span.end);
                found.extend(over.map(|l| [clip.id.min(l.id), clip.id.max(l.id)]));
            }
        }
    }
    found
}

pub fn none_new(project: &Project, before: &BTreeSet<[LayerId; 2]>) -> Done {
    match overlaps(project).difference(before).next() {
        Some([a, b]) => {
            let [a, b] = [a, b].map(|l| written(Thing::Layer(*l)));
            Err(format!("{a} and {b} would lie over each other on the same track. Put one of them on another track"))
        }
        None => Ok(()),
    }
}
