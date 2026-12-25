//! What is done to files, comps and bins in the Media panel.

use crate::drop_media::kind_of;
use crate::keys::Panel;
use crate::media::MediaView;
use crate::needs::when;
use crate::{
    ActsOn, App, Command, FileRequest, FilesFor, MediaPlace, Need, Notice, Reason, ViewRequest, add_media_layer,
    media_length,
};
use app_project::{BinId, EditError, Filing, LayerId, LayerKind, MediaId, MediaKind, Name, Project, Rule, Thing};
use app_time::{Fps, Frame};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub fn commands() -> Vec<Command> {
    let new = |id, need, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, Need::Check(need), ActsOn::NotLayers, run)
    };
    let mut out = vec![
        view("media.bins", |_| Ok(()), |v| v.bins = !v.bins),
        view("media.details", |_| Ok(()), |v| v.details = !v.details),
        view("media.sides", some_side, MediaView::turn_sides),
        view("media.grid", |a| when(a.session.media.view.list, "already_shown"), |v| v.list = false),
        view("media.list", |a| when(!a.session.media.view.list, "already_shown"), |v| v.list = true),
        new("media.new_bin", |_| Ok(()), |app| app.new_bin(app.bin_for_new())),
        new(
            "media.rename",
            |a| target(a).map(|_| ()),
            |app| {
                let things = target(app).unwrap_or_default();
                app.requests.extend(last_picked(app, &things).map(ViewRequest::Rename));
                Ok(())
            },
        ),
        new("media.delete", can_delete, |app| {
            let things = target(app).unwrap_or_default();
            app.remove_media(&things)
        }),
        new(
            "media.delete_bin",
            |a| when(!a.picked_bins().is_empty(), "no_bin_selected"),
            |app| app.remove_media(&app.picked_bins()),
        ),
        new("media.save_smart_bin", can_save, |app| {
            let picked = app.searched_smart_bin().map(|s| s.id);
            app.save_search(picked.is_none())
        }),
        new("media.save_smart_bin_new", can_save, |app| app.save_search(true)),
        new(
            "media.new_comp",
            |a| when(!a.for_new_comp(&a.picked_media()).is_empty(), "no_media_selected"),
            |app| app.new_comp_of(&app.for_new_comp(&app.as_shown(app.picked_media()))),
        ),
        new(
            "media.make_sequence",
            |a| {
                some_media(a)?;
                when(!a.picked_sequences().is_empty(), "not_numbered")
            },
            |app| {
                app.look_into(FilesFor::Sequence, app.picked_sequences());
                Ok(())
            },
        ),
        new("media.select_all", can_pick_all, |app| {
            app.pick_all_media();
            Ok(())
        })
        .in_panel(Panel::Media),
        new("media.favorite", some_media, |app| {
            // Any one that is not one yet = make them all, so they always end up the same.
            let (things, project) = (app.picked_media(), app.store.project());
            let all = things.iter().all(|t| project.filing(*t).is_some_and(|f| f.favorite));
            app.file_media("media.favorite", &things, |f| f.favorite = !all)
        }),
        new("media.show_in_bin", some_media, |app| {
            let last = last_picked(app, &app.picked_media());
            last.into_iter().for_each(|t| app.show_in_bin(t));
            Ok(())
        }),
        new(
            "media.color_profile",
            |a| when(!a.picked_pictures().is_empty(), "no_media_selected"),
            |app| {
                app.requests.push(ViewRequest::PickColorProfile);
                Ok(())
            },
        ),
    ];
    for (id, request) in [
        ("media.relink", (|media| FileRequest::Choose(FilesFor::Change { media, same: true })) as fn(MediaId) -> _),
        ("media.replace", |media| FileRequest::Choose(FilesFor::Change { media, same: false })),
        ("media.show_in_folder", FileRequest::ShowInFolder),
    ] {
        out.push(Command::new(id, Need::Check(one_file), ActsOn::NotLayers, move |app| {
            app.file_requests.extend(app.picked_files().first().map(|m| request(*m)));
            Ok(())
        }));
    }
    out.push(new(
        "media.reload",
        |a| when(!a.picked_files().is_empty(), "no_media_selected"),
        |app| {
            app.file_requests.push(FileRequest::Reload);
            let names: Vec<_> =
                app.picked_files().iter().map(|m| app_labels::thing(app.store.project(), Thing::Media(*m))).collect();
            app.notices.push(Notice::of_all("message.reloaded", "message.items_reloaded", &names));
            Ok(())
        },
    ));
    out.push(Command::new("layer.replace_source", Need::Check(can_replace), ActsOn::AllSelected, |app| {
        let (layers, thing) = (with_source(app), app.picked_media());
        app.replace_source(&layers, &thing)
    }));
    out
}

fn view(id: &'static str, need: fn(&App) -> Result<(), Reason>, change: fn(&mut MediaView)) -> Command {
    Command::new(id, Need::Check(need), ActsOn::NotLayers, move |app| {
        change(&mut app.session.media.view);
        Ok(())
    })
    .in_panel(Panel::Media)
}

/// Can only fail when nothing was there to bring back, and then N opens both.
fn some_side(_: &App) -> Result<(), Reason> {
    Ok(())
}

fn some_media(app: &App) -> Result<(), Reason> {
    when(!app.picked_media().is_empty(), "no_media_selected")
}

fn can_pick_all(app: &App) -> Result<(), Reason> {
    let (shown, project) = (app.shown_media(), app.store.project());
    // One that a search hides counts: it is let go of. One that is gone does not.
    let mut picked = app.session.media.picked.clone();
    picked.retain(|t| project.filing(*t).is_some());
    when(!shown.is_empty(), "no_media_here")?;
    // With a bin picked last, X is about that one until the media are picked again.
    when(shown != picked || app.session.media.bins_last, "already_selected")
}

fn one_file(app: &App) -> Result<(), Reason> {
    some_media(app)?;
    when(app.picked_files().len() == 1 && app.picked_media().len() == 1, "only_for_one_file")
}

/// What X, Delete and F2 are about: the bins or the media, whichever he picked last.
fn target(app: &App) -> Result<Vec<Thing>, Reason> {
    let things = if app.session.media.bins_last { app.picked_bins() } else { app.picked_media() };
    if things.is_empty() { Err(Reason("nothing_selected")) } else { Ok(things) }
}

/// Of these, the one he clicked last.
fn last_picked(app: &App, things: &[Thing]) -> Option<Thing> {
    app.session.media.anchor.filter(|a| things.contains(a)).or(things.first().copied())
}

fn can_delete(app: &App) -> Result<(), Reason> {
    app.can_remove(&target(app)?)
}

fn can_save(app: &App) -> Result<(), Reason> {
    when(app.is_search_new() && !app.session.media.rule.is_empty(), "nothing_to_save")?;
    when(app.places_as_filters().is_some(), "places_do_not_fit")
}

/// What the picked layers would show instead: the one file or comp that is picked.
fn source(app: &App) -> Option<LayerKind> {
    let [thing] = app.picked_media().try_into().ok()?;
    kind_of(app.store.project(), thing)
}

/// The targets that show a file or a comp.
fn with_source(app: &App) -> Vec<LayerId> {
    let project = app.store.project();
    app.targets().into_iter().filter(|l| project.layer(*l).is_some_and(|l| l.kind.shows().is_some())).collect()
}

fn can_replace(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    let (layers, project) = (with_source(app), app.store.project());
    when(!layers.is_empty(), "not_for_this_layer")?;
    let kind = source(app).ok_or(Reason("pick_one_media"))?;
    when(!app.for_new_comp(&app.picked_media()).is_empty(), "file_missing")?;
    if let (LayerKind::Comp { comp }, Some(open)) = (&kind, app.session.comp) {
        when(!project.holds_comp(*comp, open), "comp_in_itself")?;
    }
    when(layers.iter().any(|l| project.layer(*l).is_some_and(|l| l.kind != kind)), "already_there")
}

impl App {
    /// Those of these that can become a comp: files that are there, and comps.
    pub fn for_new_comp(&self, things: &[Thing]) -> Vec<Thing> {
        let project = self.store.project();
        let is_there = |t: &Thing| match t {
            Thing::Media(id) => project.media_item(*id).is_some_and(|m| !self.files.is_missing(Path::new(&m.path))),
            Thing::Comp(id) => project.comp(*id).is_some(),
            _ => false,
        };
        things.iter().copied().filter(is_there).collect()
    }

    /// The picked files, without the comps.
    pub fn picked_files(&self) -> Vec<MediaId> {
        let file = |t| match t {
            Thing::Media(id) => Some(id),
            _ => None,
        };
        self.picked_media().into_iter().filter_map(file).collect()
    }

    /// The films that the picked pictures make by their numbers.
    fn picked_sequences(&self) -> Vec<PathBuf> {
        let project = self.store.project();
        let picked = self.picked_files().into_iter().filter_map(|id| project.media_item(id));
        let pictures = picked.filter(|m| m.facts.kind == MediaKind::Image).map(|m| Path::new(&m.path));
        app_media::sequences_in(pictures)
    }

    /// Those that have pictures, and so a colour profile.
    pub fn picked_pictures(&self) -> Vec<MediaId> {
        let project = self.store.project();
        let has_picture = |id: &MediaId| project.media_item(*id).is_some_and(|m| m.facts.kind != MediaKind::Audio);
        self.picked_files().into_iter().filter(has_picture).collect()
    }

    pub fn new_bin(&mut self, parent: Option<BinId>) -> Result<(), EditError> {
        let bin = self.store.edit("media.new_bin", self.place(), |e| Ok(e.add_bin(parent)))?;
        let media = &mut self.session.media;
        media.open_bins.extend(parent);
        media.view.bins = true;
        self.requests.push(ViewRequest::Rename(Thing::Bin(bin)));
        Ok(())
    }

    /// The layers that show them go too, so none of them may be on a locked track.
    pub fn can_remove(&self, things: &[Thing]) -> Result<(), Reason> {
        let project = self.store.project();
        let is_locked = |l: &LayerId| {
            let comp = project.comp_of(Thing::Layer(*l));
            comp.is_some_and(|c| c.layer(*l).is_some_and(|l| c.is_locked(l)))
        };
        when(!project.layers_showing(things).iter().any(is_locked), "locked")
    }

    /// Takes files, comps and bins out of the project. What lies in a bin is never deleted with it.
    pub fn remove_media(&mut self, things: &[Thing]) -> Result<(), EditError> {
        let project = self.store.project();
        let (layers, parts) = (project.layers_showing(things).len(), project.parts_using(things));
        let names: Vec<_> = things.iter().map(|t| app_labels::thing(self.store.project(), *t)).collect();
        let done = Notice::of_all("message.deleted", "message.items_deleted", &names);
        let frame = self.session.frame;
        self.store.edit("media.delete", self.place(), |e| e.remove_with_layers(things, frame))?;
        self.notices.extend(Notice::of_so_many("message.layer_went_too", "message.layers_went_too", layers));
        self.notices.extend(Notice::of_so_many("message.part_is_empty", "message.parts_are_empty", parts));
        self.notices.push(done.with_undo("edit.undo"));
        if self.comp().is_none() {
            let other = self.store.project().comps().next().map(|c| c.id);
            match other {
                Some(other) => self.open_comp(other),
                None => self.session.comp = None,
            }
        }
        self.look_after_search();
        Ok(())
    }

    /// The same change of bin, label or favourite for all of them.
    pub fn file_media(
        &mut self,
        step: &'static str,
        things: &[Thing],
        change: impl Fn(&mut Filing),
    ) -> Result<(), EditError> {
        self.store.edit(step, self.place(), |e| {
            things.iter().try_for_each(|t| {
                change(e.filing(*t)?);
                Ok(())
            })
        })
    }

    pub fn label_media(&mut self, label: Option<&str>) -> Result<(), EditError> {
        self.file_media("step.label_media", &self.picked_media(), |f| f.label = label.map(Arc::from))
    }

    /// Files and comps into a bin, or bins into another one. `None` = out of all of them.
    pub fn move_to_bin(&mut self, things: &[Thing], bin: Option<BinId>) -> Result<(), EditError> {
        self.session.media.open_bins.extend(bin);
        self.store.edit("step.move_to_bin", self.place(), |e| {
            things.iter().try_for_each(|thing| match thing {
                Thing::Bin(id) => e.move_bin(*id, bin),
                _ => {
                    e.filing(*thing)?.bin = bin;
                    Ok(())
                }
            })
        })
    }

    /// The profile the picked pictures are read with. `None` = what the file says.
    pub fn pick_color_profile(&mut self, profile: Option<&str>) -> Result<(), EditError> {
        let files = self.picked_pictures();
        self.store.edit("step.color_profile", self.place(), |e| {
            files.iter().try_for_each(|id| {
                e.color(*id)?.picked = profile.map(Arc::from);
                Ok(())
            })
        })
    }

    pub fn soften_highlights(&mut self, soft: bool) -> Result<(), EditError> {
        let files = self.picked_pictures();
        self.store.edit("step.soft_highlights", self.place(), |e| {
            files.iter().try_for_each(|id| {
                e.color(*id)?.soft_highlights = soft;
                Ok(())
            })
        })
    }

    /// Reads the picked files again from the disk.
    pub fn reload_media(&mut self) {
        let project = self.store.project();
        let files = self.picked_files().into_iter().filter_map(|id| project.media_item(id));
        let files: Vec<_> = files.map(|item| (item.id, PathBuf::from(&item.path))).collect();
        for (id, path) in files {
            self.files.forget(&path);
            self.look_into(FilesFor::Again(id), vec![path]);
        }
    }

    /// Saves what stands in the search field, with the place he looks in: exactly what is on screen.
    fn save_search(&mut self, as_new: bool) -> Result<(), EditError> {
        let mut filters = self.places_as_filters().unwrap_or_default();
        let field = &self.session.media.rule;
        filters.extend(field.filters.iter().cloned());
        let rule = Rule { words: field.words.trim().to_owned(), filters };
        let picked = self.searched_smart_bin().map(|s| s.id).filter(|_| !as_new);
        let step = if as_new { "media.save_smart_bin_new" } else { "media.save_smart_bin" };
        let id = self.store.edit(step, self.place(), |e| match picked {
            Some(id) => {
                e.smart_bin(id)?.rule = rule;
                Ok(id)
            }
            None => Ok(e.add_smart_bin(rule)),
        })?;
        // Saving is not picking: X is still about what it was about.
        let bins_last = self.session.media.bins_last;
        self.pick_place(MediaPlace::SmartBin(id), false);
        self.session.media.bins_last = bins_last;
        Ok(())
    }

    /// A comp that shows these, the first on top. It has the size and rate of the first with a picture and is as long
    /// as the longest.
    pub fn new_comp_of(&mut self, things: &[Thing]) -> Result<(), EditError> {
        let project = self.store.project();
        let shape = things.iter().find_map(|t| picture_of(project, *t));
        let (size, fps) = shape.unwrap_or(crate::add_cmds::USUAL);
        let length = things.iter().map(|t| media_length(project, *t, fps)).max().unwrap_or(Frame(1));
        let first = things.iter().find(|t| matches!(t, Thing::Media(_)));
        let name = Name::next("comp", project.comps().map(|c| &c.name));
        let called = first.map(|t| app_labels::thing(project, *t));
        let bin = first.and_then(|t| project.filing(*t)).and_then(|f| f.bin);
        let comp = self.store.edit("media.new_comp", self.place(), |e| {
            let comp = e.add_comp(name, size, fps, length);
            if let Some(file) = &called {
                e.rename(Thing::Comp(comp), file.rsplit_once('.').map_or(file, |(stem, _)| stem))?;
            }
            *e.filing(Thing::Comp(comp))? = Filing { bin, added: crate::files::now(), ..Filing::default() };
            let mut track = e.project().comp(comp).and_then(|c| c.tracks.first()).map(|t| t.id);
            for (i, thing) in things.iter().rev().enumerate() {
                if i > 0 {
                    track = Some(e.add_track(comp, None)?);
                }
                let track = track.ok_or(EditError::Missing("the track"))?;
                add_media_layer(e, comp, track, Frame(0), *thing)?;
            }
            Ok(comp)
        })?;
        self.open_comp(comp);
        Ok(())
    }
}

fn picture_of(project: &Project, thing: Thing) -> Option<([u32; 2], Fps)> {
    match thing {
        Thing::Media(id) => {
            let facts = &project.media_item(id)?.facts;
            (facts.kind != MediaKind::Audio).then(|| (facts.size, facts.fps.unwrap_or(Fps::FPS_25)))
        }
        Thing::Comp(id) => project.comp(id).map(|c| (c.size, c.fps)),
        _ => None,
    }
}
