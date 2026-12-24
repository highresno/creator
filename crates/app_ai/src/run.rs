//! The commands of the app, as he runs them from the search. Those that would only wait for his hand are not for an AI:
//! `commands.tsv` says which, why, and what to use instead.

use crate::Refusal;
use crate::change::When;
use crate::refs::{Names, written};
use crate::requests::place_of;
use app_commands::keys::Panel;
use app_commands::{App, Refused, Registry};
use app_project::Thing;
use app_time::Frame;
use serde::Deserialize;
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;

const LIST: &str = include_str!("commands.tsv");

#[derive(Deserialize)]
struct Args {
    command: String,
    /// What is picked before it runs. None = what was picked last.
    on: Option<Vec<String>>,
    /// The value it is about.
    value: Option<String>,
    keys: Option<Vec<OfKeys>>,
    at: Option<When>,
    number: Option<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfKeys {
    value: String,
    /// None = all of them.
    at: Option<Vec<When>>,
}

/// Why the AI may not run it. `None` = it may.
pub fn why_not_for_an_ai(id: &str) -> Option<&'static str> {
    let rows = LIST.lines().map(|l| l.splitn(3, '\t').collect::<Vec<_>>());
    let is_it = |name: &str| name.strip_suffix('*').map_or(name == id, |start| id.starts_with(start));
    let row = rows.into_iter().find(|r| r.first().is_some_and(|name| is_it(name)));
    match row.as_deref() {
        Some([_, "yes", ..]) => None,
        Some([_, _, why]) => Some(why),
        _ => Some("it is not known whether an AI can use it"),
    }
}

pub fn run(app: &mut App, commands: &Registry, args: &Json) -> Result<Json, Refusal> {
    let asked = Args::deserialize(args).map_err(|why| why.to_string())?;
    let id = asked.command.as_str();
    if commands.get(id).is_none() {
        return Err(format!("there is no command {id}. Look for commands with find"));
    }
    if let Some(why) = why_not_for_an_ai(id) {
        return Err(format!("{id} is not for you: {why}"));
    }
    take_up(app, &asked)?;
    app.typed_number = asked.number;
    let (before, revision) = (app.session.clone(), app.store.revision());
    let done = commands.run(id, app);
    app.typed_number = None;
    let (asked_window, asked_files) = (std::mem::take(&mut app.requests), std::mem::take(&mut app.file_requests));
    let changed = app.store.revision() != revision;
    let waits = app.session.hangs || app.session.nodes.placing.is_some();
    (app.session.hangs, app.session.nodes.placing) = (false, None);
    done.map_err(|why| match why {
        Refused::Unknown => format!("there is no command {id}"),
        Refused::Grey(reason) => format!("it can not run now: {}", app_labels::text(&format!("reason.{}", reason.0))),
        Refused::Failed(why) => why.to_string(),
    })?;
    if !changed && waits {
        return Err("it waits for the pointer, so nothing was done. Use change instead".to_owned());
    }
    if !changed && app.session == before && !(asked_window.is_empty() && asked_files.is_empty()) {
        return Err("it only opens something on his screen, so nothing was done. Use change instead".to_owned());
    }
    Ok(json!({ "changed_the_project": changed, "now": place_of(app) }))
}

/// Picks what the command is to work on, as he would have done with the pointer.
fn take_up(app: &mut App, asked: &Args) -> Result<(), Refusal> {
    let (names, project) = (Names::default(), app.store.project().clone());
    if let Some(on) = &asked.on {
        let things = on.iter().map(|t| names.thing(&project, t)).collect::<Result<Vec<_>, _>>()?;
        pick(app, &things)?;
    }
    if let Some(at) = &asked.at {
        let frame = at.frame(app.comp().map(|c| c.fps))?;
        app.go_to(frame);
    }
    if let Some(all) = &asked.keys {
        let mut picked = BTreeSet::new();
        for of in all {
            let at = names.address(&project, &of.value)?;
            let frames = of.at.as_ref().map(|all| {
                all.iter().map(|w| w.frame(project.fps_of(at.owner))).collect::<Result<BTreeSet<Frame>, _>>()
            });
            let frames = frames.transpose()?;
            let keys = project.prop(&at).map_or(&[][..], |p| &p.keys);
            let these = keys.iter().filter(|k| frames.as_ref().is_none_or(|f| f.contains(&k.frame)));
            picked.extend(these.map(|k| k.id));
        }
        app.session.keys = picked;
    }
    app.session.pointed.value = None;
    if let Some(value) = &asked.value {
        app.session.pointed.value = Some(names.address(&project, value)?);
    }
    Ok(())
}

fn pick(app: &mut App, things: &[Thing]) -> Result<(), Refusal> {
    let project = app.store.project().clone();
    let holder = |t: &Thing| if let Thing::Item(id) = t { project.holder(*id) } else { None };
    // Going into the comp first: that puts away what was picked.
    let home = things.iter().find_map(|t| match t {
        Thing::Comp(id) => Some(*id),
        Thing::Media(_) => None,
        other => project.comp_of(*other).map(|c| c.id),
    });
    if let Some(comp) = home {
        app.open_comp(comp);
    }
    let layers = things.iter().filter_map(|t| match (t, holder(t)) {
        (Thing::Layer(id), _) => Some(*id),
        (_, Some(Thing::Layer(id))) => Some(id),
        _ => None,
    });
    app.pick(layers.collect::<BTreeSet<_>>());
    let is_in_media = |t: &Thing| matches!(t, Thing::Media(_) | Thing::Comp(_));
    let mut panel = None;
    if !things.is_empty() && things.iter().all(is_in_media) {
        app.session.media.pick(things.iter().copied());
        panel = Some(Panel::Media);
    }
    for thing in things {
        match thing {
            Thing::Item(id) => {
                app.session.parts.insert(*id);
                if let Some(Thing::Graph(graph)) = holder(thing) {
                    panel = Some(open_graph(app, graph));
                }
            }
            Thing::Graph(graph) => panel = Some(open_graph(app, *graph)),
            Thing::Marker(id) => drop(app.session.timeline.markers.insert(*id)),
            Thing::Track(id) => drop(app.session.timeline.tracks.insert(*id)),
            Thing::Group(id) => app.session.timeline.group = Some(*id),
            Thing::Comp(_) | Thing::Layer(_) | Thing::Media(_) => {}
            Thing::Mask(_) | Thing::Bin(_) | Thing::SmartBin(_) => {
                return Err(format!("{} can not be picked. Use change for it", written(*thing)));
            }
        }
    }
    app.session.pointed.name = things.first().copied();
    app.enter_panel(panel);
    Ok(())
}

fn open_graph(app: &mut App, graph: app_project::GraphId) -> Panel {
    let makes_files = app.store.project().graph(graph).is_some_and(|g| g.makes_files);
    let panel = if makes_files { Panel::Render } else { Panel::Nodes };
    app.enter_panel(Some(panel));
    let view = &mut *app.session.nodes;
    view.path.clear();
    view.last = Some(graph);
    view.pinned = (!makes_files).then_some(graph);
    panel
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new command must say whether an AI can use it: else it would be left out, or look as if it had worked.
    #[test]
    fn every_command_says_if_an_ai_can_use_it() {
        let commands = Registry::default();
        let ids: Vec<&str> = commands.iter().map(|c| c.id.as_str()).collect();
        let unknown = why_not_for_an_ai("no such command");
        let missing: Vec<_> = ids.iter().filter(|id| why_not_for_an_ai(id) == unknown).collect();
        assert!(missing.is_empty(), "add a row to crates/app_ai/src/commands.tsv for {missing:?}");
        for row in LIST.lines() {
            let name = row.split('\t').next().unwrap();
            let is_there = name.strip_suffix('*').map_or(ids.contains(&name), |s| ids.iter().any(|i| i.starts_with(s)));
            assert!(is_there, "{name} in commands.tsv is no command");
            let says = row.split('\t').count();
            assert!(row.contains("\tyes") && says == 2 || row.contains("\tno\t") && says == 3, "{row}");
        }
    }
}
