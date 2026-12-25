//! An AI never lays clips over each other on a track: on a closed one he would not see that something is hidden. Those that
//! he has laid so may stay, and be cut.

use super::Done;
use crate::refs::written;
use app_project::{LayerId, Project, Thing};
use std::collections::BTreeSet;

fn overlaps(project: &Project) -> BTreeSet<[LayerId; 2]> {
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

pub fn none_new(project: &Project, before: &Project) -> Done {
    let known = overlaps(before);
    // What was cut off a clip lies over what the whole one lay over.
    let whole = |id: LayerId| {
        let half = project.layer(id).filter(|_| before.layer(id).is_none())?;
        let on = before.comp_of(Thing::Track(half.track))?;
        let is_whole = |l: &&std::sync::Arc<app_project::Layer>| {
            l.track == half.track
                && l.kind == half.kind
                && l.span.start <= half.span.start
                && half.span.end <= l.span.end
        };
        Some(on.layers().filter(is_whole).map(|l| l.id).collect::<Vec<_>>())
    };
    let of = |id: LayerId| whole(id).unwrap_or_else(|| vec![id]);
    let is_known = |[a, b]: &[LayerId; 2]| {
        let (a, b) = (of(*a), of(*b));
        a.iter().any(|a| b.iter().any(|b| known.contains(&[*a.min(b), *a.max(b)])))
    };
    match overlaps(project).iter().find(|pair| !is_known(pair)) {
        Some([a, b]) => {
            let [a, b] = [a, b].map(|l| written(Thing::Layer(*l)));
            Err(format!("{a} and {b} would lie over each other on the same track. Put one of them on another track"))
        }
        None => Ok(()),
    }
}
