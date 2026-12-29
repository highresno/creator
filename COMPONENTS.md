# The shared building blocks

Look here before you build. A new shared part gets a row in the same commit.

| For | Use | Where |
| --- | --- | --- |
| What a value is now, on screen or in the engine | `App::eval`, `Eval::value` | `crates/app_project/src/eval.rs` |
| Which values have a row now, in every panel | `Project::rows` | `crates/app_project/src/project.rs` |
| Changing a value, in any panel | `Address` + `Edit::change_value` on every `App::same_value` | `crates/app_project/src/edit/values.rs` |
| Where a layer is, for drawing, handles and hits | `Eval::layer_matrix` | `crates/app_project/src/eval.rs` |
| Where the source of a clip begins and ends, and how far its ends may go | `Project::source_span`, `Project::longest` | `crates/app_project/src/project.rs` |
| Which moment of a clip is shown | `Layer::source_time` | `crates/app_project/src/layer.rs` |
| How a value goes from one key to the next, read and changed | `Prop::ease`, `Prop::set_ease`, `Ease` | `crates/app_project/src/ease.rs` |
| What easing works on now, for all picked keys, and changing it | `App::eased`, `App::give_ease` | `crates/app_commands/src/eases.rs` |
| The easings he keeps | `EaseShelf` in `App::shelf` | `crates/app_commands/src/ease_shelf.rs` |
| The shape of an easing as a small curve | `easing::small` | `crates/app_panels/src/easing/small.rs` |
| Adding, sorting, removing effects, shapes, nodes | `Edit::add_item`, `Edit::items`, `Edit::remove` | `crates/app_project/src/edit/parts.rs` |
| Another size for a comp: the middle stays | `Edit::resize_comp` | `crates/app_project/src/edit/resize.rs` |
| Another frame rate for a comp: the seconds stay | `Edit::retime_comp`, `Project::with_rate` | `crates/app_project/src/edit/retime.rs` |
| Copying layers with all that belongs to them | `Edit::copy_layers` | `crates/app_project/src/edit/copies.rs` |
| What goes in and out of a node, and what a wire may go between | `Project::wiring` | `crates/app_project/src/graph/ports.rs` |
| A graph as it is on one layer, groups and repeats and all | `Flat` | `crates/app_project/src/graph/flat.rs` |
| The numbers in a graph | `Numbers` | `crates/app_project/src/graph/numbers.rs` |
| What Math, Compare, Random and the others give | `graph::math` and the rest | `crates/app_project/src/graph/logic.rs` |
| Copying one effect, shape or node | `Edit::copy_item` | same |
| Pointing at a mask, layer, graph or file from a value | `Value::Ref`, `ParamSpec::picker` | `crates/app_project/src/value.rs` |
| Following every pointer in the project | `Refs` | `crates/app_project/src/refs.rs` |
| Matrices and corners | `Mat3` | `crates/app_geom/src/lib.rs` |
| Rounding what he drags to one figure after the point | `tenths` | same |
| How far a point is from a line, for hitting wires, handles and strokes | `from_line` | same |
| What text, shapes and paint hand over to be drawn | `Drawn` | `crates/app_geom/src/draw.rs` |
| Many values of one thing at a moment | `Eval::values` | `crates/app_project/src/eval.rs` |
| What a vector layer or a mask looks like, its box, what is under the pointer | `vector_picture` | `crates/app_path/src/picture.rs` |
| Finding and changing points and handles, in shapes and masks | `point_at`, `insert`, `bend` ... | `crates/app_path/src/points.rs` |
| Adding or taking away points of an animated shape | `change_points` | `crates/app_path/src/change.rs` |
| Adding, cutting, growing and stroking areas | `combine`, `grow`, `stroke_area` | `crates/app_path/src/area.rs` |
| Putting pieces that lie over each other together as one outline, so its edge is clean | `one_area` | `crates/app_geom/src/area.rs` |
| Brush strokes in a painting or in a mask, ready to draw | `painted` | `crates/app_paint/src/picture.rs` |
| Which drawing shows, and where a stroke lands | `drawing_at`, `paint` | `crates/app_paint/src/drawings.rs` |
| Which fonts there are, and their styles and axes | `Fonts` | `crates/app_text/src/fonts.rs` |
| What a text layer looks like, with its animators | `text_picture` | `crates/app_text/src/picture.rs` |
| Where every letter and line stands | `layout` | `crates/app_text/src/layout.rs` |
| The caret, clicks, words, Home and End in text | `caret`, `index_at`, `word_at` ... | `crates/app_text/src/caret.rs` |
| Typing, and a style on a part of a text | `replace`, `set_style` | `crates/app_text/src/edit.rs` |
| Adding and taking away what an animator changes | `add_change`, `remove_change` | `crates/app_text/src/change.rs` |
| Something that goes on for a while (drag, scrub, colour picker) | `Store::begin_drag`, `drag`, `end_drag`, `cancel_drag` | `crates/app_project/src/store.rs` |
| Drawing in the viewer: what a press, a drag and a click do with the tools | `App::tool_press`, `ToolDrag` | `crates/app_commands/src/drawing/mod.rs` |
| The shapes that are open in the viewer, of a layer or of a mask | `App::holder`, `App::tool_shapes` | `crates/app_commands/src/drawing/holder.rs` |
| Telling a mask from a painting: its effect, its value, all in a comp | `DrawnKind`, `add_drawn_on` | `crates/app_commands/src/drawing/kinds.rs` |
| New masks and paintings, sharing one, what it moves with, who uses it | `App::link_drawn`, `give_new_drawn`, `give_own_drawn`, `set_mask_parent`, `mask_users` | `crates/app_commands/src/mask_cmds.rs` |
| Picking effects, for their values or for their masks, and which of the two he works on | `App::pick_effects`, `pick_masks_of`, `is_at_mask` | `crates/app_commands/src/mask_cmds.rs` |
| Where something new that he draws lands | `App::draw_target`, `Drawing::put` | `crates/app_commands/src/drawing/make.rs` |
| Snapping while drawing | `App::snap_point` | `crates/app_commands/src/drawing/snap.rs` |
| What an effect counts from, and from there to the comp | `Eval::effect_area` | `crates/app_project/src/flare.rs` |
| The form of a vignette, and its light in a shader | `Vignette`, `vignette` | `crates/app_project/src/vignette.rs`, `crates/app_render/src/shaders/effect_parts.wgsl` |
| Lines, points and handles over the picture | `Overlay` | `crates/app_panels/src/viewer_tools/overlay.rs` |
| The picked layers an action works on | `App::targets`, `App::target_values` | `crates/app_commands/src/app.rs` |
| Greying something out | `Registry::why_not` | `crates/app_commands/src/registry.rs` |
| Numbered names | `Name::next` | `crates/app_project/src/name.rs` |
| Text on screen | `app_labels::text`, `app_labels::name` | `crates/app_labels/src/lib.rs` |
| A sentence with one thing put into it | `app_labels::filled` | `crates/app_labels/src/lib.rs` |
| The name of a copy: the lowest free number behind his own | `Name::of_copy` | `crates/app_project/src/name.rs` |
| Typed time, timecode, and seconds as `1:15` | `parse_time`, `format_timecode`, `format_clock` | `crates/app_time/src/timecode.rs` |
| Time in another frame rate | `Fps::convert` | `crates/app_time/src/lib.rs` |
| Is it muted, by itself or by its track | `Comp::is_muted` | `crates/app_project/src/project.rs` |
| Can a layer be heard at all | `Project::has_sound` | `crates/app_project/src/project.rs` |
| Which frame of the inner comp a comp layer shows | `Comp::frame_inside`, `Span::holds` | `crates/app_project/src/project.rs` |
| The sound of a comp, for playing and for files | `Mixer::mix` | `crates/app_audio/src/mixer.rs` |
| Which samples belong to a frame, and back | `Rate::first_sample`, `Rate::frame_at` | `crates/app_audio/src/rate.rs` |
| Sound in another rate or speed | `Resampler` | `crates/app_audio/src/resample.rs` |
| Playing, and which frame to show meanwhile | `Player` | `crates/app_audio/src/player.rs` |
| Waveforms | `desk.waves` makes them, `waveform::{bars, whole}` draw them | `waveform.rs` |
| What a file is, before it goes into the project | `look_into` | `crates/app_media/src/details.rs` |
| Exactly the right frame of a film | `PictureReader` | `crates/app_media/src/reader.rs` |
| Sound of a file, from any sample | `SoundReader` | `crates/app_media/src/sound.rs` |
| YUV to RGB and back, smaller pictures | `to_rgba`, `RgbaImage::smaller` | `crates/app_media/src/convert.rs` |
| Writing a film | `FilmWriter` | `crates/app_media/src/writer.rs` |
| A picture of any file at any frame, for many at once | `MediaPool` | `crates/app_media/src/pool.rs` |
| All the app has of files on disk: pictures, light copies, missing files, new files | `App::files` (`Files`) | `crates/app_media/src/files.rs` |
| A small picture of a file for a list, with its colour profile | `Files::small` | `crates/app_media/src/small.rs` |
| A value of the letters he has marked in a text, or of the whole layer | `App::value_now`, `App::set_value`; the marked ones: `Session::letters` | `crates/app_commands/src/letters.rs` |
| Colour profiles and their curves | `app_color::profiles`, `to_linear` | `crates/app_color/src/lib.rs` |
| Which profile a file is read with | `MediaItem::color` | `crates/app_project/src/project.rs` |
| Files into the project, another file in the place of one | `Edit::add_files`, `Edit::change_file` | `crates/app_project/src/edit/library.rs` |
| Bins, and what lies in them | `Edit::add_bin`, `Edit::filing`, `Project::is_in_bin` | same |
| Something he should know that he did not ask for | `App::notices` | `crates/app_commands/src/app.rs` |
| Light copies of heavy films | `LightCopies` | `crates/app_media/src/copies.rs` |
| A comp becomes a film | `Export` | `crates/app_export/src/job.rs` |
| The sound of files, for several clips at once | `FileSounds` | `crates/app_audio/src/files.rs` |
| Running the code on a value | `Scripts`, given to `Eval` | `crates/app_expr/src/engine.rs` |
| Writing, turning off, removing an expression, or making keyframes of it | `set`, `turn`, `remove`, `to_keys` | `crates/app_expr/src/changes.rs` |
| Code as he sees it and as it is saved, and the code for a value he points at | `shown`, `written`, `address` | `crates/app_expr/src/written.rs` |
| The numbers in code, and the code with another one | `numbers`, `with_number` | `crates/app_expr/src/numbers.rs` |
| The code for a value that follows another one | `following` | `crates/app_expr/src/written.rs` |
| What is wrong with an expression, in words | `fault_text` | `crates/app_expr/src/written.rs` |
| The name of anything in the project, as it is shown | `app_labels::thing` | `crates/app_labels/src/lib.rs` |
| The picture of a comp at a moment | `Renderer`, for the window `Engine` | `crates/app_render/src/engine.rs` |
| Outlines, letters and brush strokes on a picture | `Marks`, then `Passes::lay_marks` | `crates/app_render/src/marks/list.rs` |
| A decoded picture of a file as light on the card | `Films::picture` | `crates/app_render/src/films/mod.rs` |
| A comp as the numbers of a film | `Renderer::deliver` | `crates/app_render/src/deliver.rs` |
| The small picture of a layer | `thumb` in the panels, `Desk::thumbs`, made by `Renderer::small` | `crates/app_panels/src/thumb.rs` |
| What a mask covers | `Stage::mask` | `crates/app_render/src/masks.rs` |
| What a Paint effect lays over its layer | `Stage::painting` | `crates/app_render/src/paintings.rs` |
| What a layer shows before its effects | `Stage::content`, a new kind of layer is an arm there | `crates/app_render/src/content.rs` |
| Fonts, files and expressions for the engine | `Sources` | `crates/app_render/src/sources.rs` |
| Drawing on the graphics card | `Passes::draw`, one `.wgsl` file each | `crates/app_render/src/passes.rs` |
| Never drawing the same twice: a texture's number says all that it was made from | `Texture::record`, `Passes::made` | `crates/app_render/src/recorded.rs`, `crates/app_render/src/make.rs` |
| Whether one layer is among those an action works on | `App::is_target` | `crates/app_commands/src/app.rs` |
| Saving and opening without stopping the window | `Moving` | `crates/video_app/src/moving.rs` |
| A new effect | One entry in `EFFECTS` (`crates/app_project/src/schema/effects.rs`), one row in `DRAWERS`, one function and one `.wgsl` | `crates/app_render/src/effects/mod.rs` |
| Reading an effect's values, giving its picture more room, what lies outside the edge | `Effect::number`, `pair`, `grown`, `framed`, `Outside` | `crates/app_render/src/effects/tools.rs` |
| Any gaussian blur, as part of something else | `Blur` | `crates/app_render/src/effects/gaussian_blur.rs` |
| Display values, noise and edges in a shader | `seen`, `lit`, `random3`, `read_edge` | `crates/app_render/src/shaders/effect_parts.wgsl` |
| A picture where it may be made smaller, without flicker | `read_all`, `spread` | `crates/app_render/src/shaders/common.wgsl` |
| Colour multiplied with alpha, as 3D programs write it | `app_media::straight` | `crates/app_media/src/still.rs` |
| The height of a curve and the colour of a ramp at a place | `CurveLine::at`, `Gradient::color_at` | `crates/app_project/src/content/tones.rs` |
| A colour as he picks it: its numbers, how it is written, light above white | `Picked`, `Written`, `hex` | `crates/app_color/src/picked.rs` |
| The colours he used last and those he keeps | `App::shelf` | `crates/app_commands/src/shelf.rs` |
| Reading a few pixels back from the card without waiting | `Reading` | `crates/app_render/src/glance.rs` |
| Points and stops that come, move and go | `Curves::with_point_at`, `Gradient::with_stop_at` and their neighbours | `crates/app_project/src/content/shaping.rs` |
| What a value was before he touched it | `Project::default_of`, `App::is_as_new` | `crates/app_project/src/project.rs` |
| Changing a value on all picked layers, its keys, its reset | `App::drag_value`, `set_value`, `toggle_key`, `reset_value` | `crates/app_commands/src/values.rs` |
| Picking layers with a click | `App::pick_one` | `crates/app_commands/src/app.rs` |
| What the pointer is on (a value, a name, a layer), for commands | `App::session.pointed`; panels say it while they draw | `crates/app_commands/src/app.rs` |
| A new name for anything, on all that are picked | `App::same_name`, `rename`, `reset_name` | `crates/app_commands/src/name_cmds.rs` |
| The way in to the comp he is in, going along it, into a comp layer | `App::route`, `App::go_along`, `App::enter` | `crates/app_commands/src/routes.rs` |
| Layers that become a comp of their own (pre-compose) | `Edit::nest_layers` | `crates/app_project/src/edit/nest.rs` |
| Sorting, copying and switching effects, shapes and animators | `App::sort_parts`, `switch_part` | `crates/app_commands/src/part_cmds.rs` |
| Everything that points at a thing | `Project::users_of` | `crates/app_project/src/edit/masks.rs` |
| The parent and the label colour of the picked layers | `App::possible_parents`, `set_parent`, `set_label` | `crates/app_commands/src/layer_cmds.rs` |
| Code on a value, from any field | `App::write_code`, `drag_code`, `turn_code` | `crates/app_commands/src/value_cmds.rs` |
| Where a layer is in the picture, and which one is under a point | `App::layer_corners`, `layer_outline`, `layer_box`, `layer_at` | `crates/app_commands/src/places.rs` |
| From a layer's own pixels to the picture he sees, through the camera or from outside | `App::seen_matrix`, `seen_from` | `crates/app_commands/src/free_view.rs` |
| Looking at space from outside, walking around in it, the lines of a camera | `App::look_freely`, `orbit`, `camera_lines` | same |
| Moving, scaling, turning all that is picked, flat or in space, or anything else with handles | `Held`, `Change`, `App::held_layers` | `crates/app_commands/src/holding.rs` |
| Places, turns and looks in space | `Space`, `Parts`, `View` | `crates/app_geom/src/space.rs` |
| Where a layer stands in space, the camera that films, what is in focus | `Eval::space`, `view`, `focus` | `crates/app_project/src/space.rs` |
| What lies in front, and where planes cut each other | `sorted` | `crates/app_render/src/sorting.rs` |
| The tools of the viewer and the one in use | `ViewTool`, `Session::view_tool` | `crates/app_commands/src/view_tools.rs` |
| What the viewer draws over the picture | `ViewSettings`, `Session::view` | `crates/app_commands/src/view.rs` |
| Which panel the pointer is in, for a command | `App::panel` | `crates/app_commands/src/app.rs` |
| Where the next brush stroke goes, or why it can not | `App::paint_target` | `crates/app_commands/src/drawing/brush.rs` |
| How the brush and the eraser are set | `App::brush`, `App::set_brush`, `BrushPart` | `crates/app_commands/src/brushes.rs` |
| What the handles, G, S and R are on: layers, picked shapes or picked points | `App::held`, `App::has_handles` | `crates/app_commands/src/drawing/held.rs` |
| Typing in a text in the picture: caret, marking, undo | `App::begin_typing`, `type_in`, `end_typing`, `Typed` | `crates/app_commands/src/typing.rs` |
| Which keys go to the text he types in | `keys::written_in_picture` | `crates/app_ui_kit/src/keys.rs` |
| A new text, in the middle, at a spot or in a box | `make_text`, `NewText` | `crates/app_commands/src/text_cmds.rs` |
| Something new that came to nothing leaves no undo step | `Store::can_forget`, `Store::forget_since` | `crates/app_project/src/store.rs` |
| Letting another program on this computer call the app | `Door`, `send`, `receive` | `crates/app_line/src/lib.rs` |
| Starting a program without a window on Windows | `without_a_window` | `crates/app_line/src/quiet.rs` |
| Joining many steps into one, for one request | `Store::work_for` | `crates/app_project/src/store.rs` |
| Running commands without moving what he has picked and looks at | `App::with_hands` | `crates/app_commands/src/hands.rs` |
| What an AI can do. A new kind of change is one more there; a new command says in `commands.tsv` if an AI can use it | `Helper`, `change` | `crates/app_ai/src/change/mod.rs` |
| Telling him what he did where it may not be seen, with a button that takes it back | `Notice::done`, `Notice::with_undo` | `crates/app_commands/src/app.rs` |
| Saying why something can not be done | `Desk::refuse` | `crates/app_ui_kit/src/desk.rs` |
| Finding by what he types, in every search field | `app_labels::find::score` | `crates/app_labels/src/find.rs` |
| What stays in a list he searches, the best first | `app_labels::find::fitting`, one name: `fits` | same |
| Moving, copying and pasting clips where there is room | `App::move_clips`, `App::copy_clips`, `room::fits` | `crates/app_commands/src/room.rs` |
| The empty space before a clip: finding, marking and closing it, and what is in the way | `App::gap_at`, `pick_gap`, `stops_closing` | `crates/app_commands/src/gaps.rs` |
| Trim, ripple, roll, slip and slide: what becomes of every clip, before it is done | `cuts::plan`, `cuts::traces`, `cuts::at_source_end` | `crates/app_commands/src/cuts.rs` |
| Where files and comps would land, and putting them there | `App::media_landings`, `media_on_top`, `land_media` | `crates/app_commands/src/drop_media.rs` |
| Which rows of values are open under a layer | `App::rows_of`, `App::open_value` | `crates/app_commands/src/value_rows.rs` |
| Does this row stay in a list he searches | `app_labels::find::fits` | same |
| Films, images and Blender scenes as one kind of media, for the viewer and the export | `WithScenes` around `Files` | `crates/app_scenes/src/pictures.rs` |
| Something slow for each frame of a film, kept on the disk: a name made of all that went into it, and a limit | `KeyMaker`, `FrameStore`, `Shelf` | `crates/app_frames/src/lib.rs` |
| Fetching a file and checking what came | `app_update::fetch_file`, `sha256` | `crates/app_update/src/fetch.rs` |
| What the roto brush has found in a film, how far it is, trying again | `CutoutLink`, in the app `App::cutouts` | `crates/app_cutout/src/link.rs` |
| Taking the noise out of a frame of a film, with the frames around it | `Stage::denoise`, for a frame alone `Renderer::clean_frame` | `crates/app_render/src/denoise/mod.rs` |
| The frames of a film as the camera wrote them, before they are light, and those around one | `Films::numbers`, `Frames::around` | `crates/app_render/src/films/numbers.rs` |
| Films that are cleaned before they are played, on the disk | `CleanLink`, and `WithClean` around the other files | `crates/app_denoise/src/link.rs` |
| Which frames of a film a layer shows | `Project::film_use` | `crates/app_project/src/film_use.rs` |
| The original of a film for the viewer, when he stands still | `MediaPictures::original`, `Purpose::Look` | `crates/app_media/src/pool.rs` |
| How large a copy of a film is that is only played | `copy_size` | `crates/app_media/src/copies.rs` |
| Effects that only work on films, and those that always come first | `schema::ON_FILMS`, `schema::FIRST` | `crates/app_project/src/schema/effects.rs` |
| Whether an effect is a Roto brush to him, and its name and sign | `Project::cutout_of`, `Project::shown_as` | `crates/app_project/src/mask.rs` |
| Its marks, what a run from the playhead would reach, locking it | `App::cutout_marks`, `cutout_reach`, `switch_cutout_lock` | `crates/app_commands/src/drawing/cutout_runs.rs` |
| Its padlock, on every row of the effect | `cutouts::padlock` | `crates/app_panels/src/cutouts.rs` |
| The row in the timeline of anything worked out over time from marks (a roto, a track): marks, Render backward and forward, how far it is. A new kind is an arm in `run_rows` for its `Thing` | `run_rows::{run_of, commands_of}`, `App::{run_marks, run_parts, run_reach, why_no_run}` | `crates/app_commands/src/run_rows.rs`; drawn in `crates/app_panels/src/timeline/run_rows.rs` |
| Painting in one frame only | `paint_once` | `crates/app_paint/src/drawings.rs` |
| How far it is, in words | `cutouts::words` | `crates/app_panels/src/cutouts.rs` |
| Which frames of which scenes a comp needs, and which are not made yet | `runs`, `SceneLink::not_made` | `crates/app_scenes/src/runs.rs` |
| The camera and the empties of a scene as layers | `Tracks::add_layers` | `crates/app_scenes/src/layers.rs` |
| Blender scenes in the app: import, other cameras and passes, the list for a comp, camera and empties as layers | `App::scenes`, `App::scene_list` | `crates/app_commands/src/scenes.rs` |
| The rows of what must be made of the scenes in a comp | `scenes::rows` | `crates/app_panels/src/scenes.rs` |
| Everything else about Blender: what is in a file, cameras and empties, finished pictures | `SceneLink` | `crates/app_scenes/src/link.rs` |
| A file name from what he typed, one that is free in a folder, the next version of it, and names in the order he reads them | `as_file_name`, `file_name`, `free`, `version`, `as_read` | `crates/app_browse/src/names.rs` |
| What is in a folder, and which drives there are, read on threads of their own | `Reader`, `Drives` | `crates/app_browse/src/folder.rs`, `drives.rs` |
| New folder, new name, move and the bin, one after the other on a thread, never over another file | `Worker` with a `Job` | `crates/app_browse/src/work.rs` |
| Is a path in a folder, and where is a file after something was moved | `below`, `same`, `moved` | `crates/app_browse/src/places.rs` |
| Which file is a film, a picture or a sound, from its name | `kind_of_ending` | `crates/app_media/src/endings.rs` |
| The window for choosing files and places: where he is, what is picked, what he does there | `App::browse`, `Browse`, `ChooseFor` | `crates/app_commands/src/browse/` |
| Writing a file whole or not at all | `write_whole` | `crates/app_format/src/file.rs` |
| The folder of the app and of the add-on for the 3D program | `data_home` | `crates/app_format/src/home.rs` |
| A moment in one frame rate as frames of another | `Fps::convert` for whole frames, `Fps::carry` with the fraction | `crates/app_time/src/lib.rs` |
| How bright a colour is | `brightness` | `crates/app_color/src/lib.rs` |
| Between light and what the screen shows, and brightness, in a shader | `to_display`, `to_light`, `open_display`, `open_light`, `light_of` | `crates/app_render/src/shaders/light.wgsl` |
| A command that only changes what is seen, with no undo step | `Command::looks` | `crates/app_commands/src/command.rs` |
| A frame rate in words | `media::rate` | `crates/app_labels/src/media.rs` |
| How a film's colours are coded | `Matrix::weights`, `Coding::range` | `crates/app_media/src/picture.rs` |

## On screen (`crates/app_ui_kit/src/`)

A panel is given a `Desk` (`desk.rs`): the project, the commands, and `check` for a change that can be refused.

| For | Use | Where |
| --- | --- | --- |
| Colours, sizes, corners, fonts | `tokens::*`, `Type` | `tokens.rs` |
| Icons (Hugeicons, by name or by command) | `icon`, `icon_in`, `of_command`, `of_layer`, `of_part` | `icons.rs` |
| Text, hairlines, frames, the checker, slanting lines, a key diamond | `text`, `text_in`, `bottom_line`, `frame`, `checker`, `hatch` (nothing is there), `diamond` | `paint.rs` |
| A dashed line, where something will land, and the frame around a panel that shows only some layers | `paint::dashes`, `paint::ghost`, `paint::solo_frame` | `paint.rs` |
| Buttons, on/off switches, dropdowns, tooltips | `Button`, `command_button`, `switch`, `dropdown`, `tip_of_command` | `buttons.rs` |
| A panel: its frame, head and body, dividers | `panel`, `inside`, `divider` | `panel.rs` |
| How wide something is while he drags the divider beside it, with Esc to take it back. The same for how high | `pulled`, `pulled_down` | `panel.rs` |
| A row with a value, in any panel | `rows::block`, `rows::name_of` | `rows.rs` |
| Only some of the values of a thing | `rows::some` | `rows.rs` |
| The field of a value, chosen from its `ParamSpec`. Gives where what he sees of it begins, for what stands beside it | `fields::control` | `fields.rs` |
| The stopwatch of a value: on the row in the timeline, and as the field of a value with nothing else to see (an outline) | `fields::stopwatch` | `fields/stopwatch.rs` |
| The link button between two numbers. A pair in the schema gets it with `ParamSpec::grows_by` (a size) or `moves_by` (a place) and a switch made with `ParamSpec::link` | comes with `fields::control`; elsewhere: `fields::link_between` in `Columns::pair` | `fields/number.rs` |
| A number that is not a value in the project (size of a comp, start and end) | `NumberBox` | `number_box.rs` |
| The same for a time or in a row that is quiet until he points at it | `NumberBox` with `read` and `ink` | `number_box.rs` |
| Picking a colour, anywhere; its answer comes back frame by frame | `picker::open`, `picker::answer` | `picker.rs` |
| A colour to look at or choose | `swatch` | `swatch.rs` |
| Taking a colour from a picture in a panel | `picker::sample` | `picker/loupe.rs` |
| The round glass over a picture with the colour under it, for another tool | `picker::glass_over`, `picker::place_on` | `picker/loupe.rs` |
| A setting that is a number and no value in the project, anywhere: dragged, typed, back to the usual | `number_box::setting` | `number_box.rs` |
| A part of what a layer shows, sharp, on any frame | `Thumbs::close` | `thumbs.rs` |
| The camera track of a film: its points as they are seen, how sure it is, what is done with the picked ones | `App::{room_dots, survey_state, survey_frames, pick_room_points}` | `crates/app_commands/src/surveys/` |
| Where a place of a film lies when the bend of its lens is taken out, and back | `app_survey::{straightened, bent}` | `crates/app_survey/src/seen.rs` |
| The track he works on or what he draws on follows, and the place he holds seen from close by | `App::{trace_at_hand, trace_view, close_look, held_still}` | `crates/app_commands/src/traces/` |
| The comp seen askew while a surface in it is held still | `Stage::holding` | `crates/app_panels/src/viewer/stage.rs` |
| A number or a colour to set in a menu | `menu_rows::number`, `menu_rows::color`, `menu_rows::color_change` | `menu_rows.rs` |
| A key as it stands on the keyboard, in a tooltip or a search | `paint::key_badge` | `paint.rs` |
| A long name on several lines | `paint::lines_of` | `paint.rs` |
| The sign of an effect, a shape or a mask | `icons::of_item` | `icons.rs` |
| The value he changes by hand in the viewer is lit wherever it is shown | `App::is_changed_by_hand` | `crates/app_commands/src/values.rs` |
| A line around a shape, also around one that is as thin as a needle | `paint::around` | `paint.rs` |
| A square to take hold of over a picture: a point of a shape, a corner of a track | `paint::knot` | `paint.rs` |
| A shape whose colour goes over from corner to corner | `paint::shaded` | `paint.rs` |
| Words on a small plate over a picture | `paint::tag` | `paint.rs` |
| Every place the pointer was since the last picture, with the pressure | `pointer::trail` | `pointer.rs` |
| A click or a key so quick that it is over within one picture | `QuickPress`, on by itself through `install` | `quick_press.rs` |
| The colour picker for a colour in the project, from any place; for the colour a layer is made of | `fields::pick`, `fields::pick_ink` with `App::inks` | `fields/color.rs` |
| What a mask covers as a small picture, and the place for it beside an effect | `fields::mask_picture`, `fields::mask_slot`; made by `Renderer::small`, kept in `Desk::thumbs` | `fields/mask_slot.rs` |
| Curves and gradients, whole or as a small picture in a low row (`Field::small`) | come with `fields::control`; how high: `fields::tall` | `fields/curves.rs`, `fields/ramp.rs`, `fields/unfolded.rs` |
| Taking hold of a point, a stop or a handle | `grip` | `grip.rs` |
| A tint on a round wheel, whole or as a small picture in a low row (`Control::Wheel`) | comes with `fields::control` | `fields/wheel.rs` |
| Sections of the values of an effect: `ParamSpec::in_section` and a line in `schema::grade::SECTIONS` | come with `rows::block` | `rows.rs`, `lines.rs` |
| A histogram to pull at, pages of colours, and tools that take a colour out of what goes into an effect | `Desk::grading`, `use_tool` in the viewer; what is wanted from the engine: `Grading::asked` | `grade.rs`, `grade/` |
| Several values changed as one step, on all that are picked | `App::set_numbers`, `App::drag_numbers`, `App::reset_section` | `crates/app_commands/src/sections.rs` |
| A list where the picture shows what the pointer is on, and nothing is kept before he clicks | `try_out` | `fields/choice.rs` |
| The font of a text, its style and what else it can do | come with `fields::control`; the style row: `fields::font_style` | `fields/font.rs` |
| A list of layers, masks, files or comps to point at | comes with `fields::control`; what is in it: `App::may_point_at` | `fields/thing.rs` |
| The code editor of a value, and its line under a row | `fields::code::open`, `line` | `fields/code.rs` |
| The `=` of a value with code, and the line pulled from its row | `fields::code::small_sign`, `whip_from_row` | same |
| The menu of a value | comes with `fields::control` | `fields/value_menu.rs` |
| How a number is shown, typed and dragged | `shown`, `typed`, `dragged`, `rounded` | `numbers.rs` |
| A field he writes in | `text_input::over`, `text_input::bare` | `text_input.rs` |
| The frame, head, sign and tabs of an area | `panel::area`, `panel::sign`, `panel::tab_row` | `panel.rs` |
| Icons under each other at the side of a panel, each a page of it | `panel::icon_tabs` with their commands | `panel.rs` |
| Fields and marks that show where something carried will land | `landing::field`, `landing::target`, `landing::carried` | `landing.rs` |
| The frame of the app's own window: moving it, its three buttons, its edges | `window_frame::{bar, buttons, edges}` | `window_frame.rs` |
| A window over the panels that he can move: settings, export | `Dialog`; opened by a request: `Opened` | `dialog.rs` |
| Two or three words of which one always holds, filled: the modes at the top | `buttons::chosen_tab` | `buttons.rs` |
| Pages and views to choose between | `buttons::nav_row` | `buttons.rs` |
| What he has chosen in the settings | `App::preferences` | `crates/app_commands/src/preferences.rs` |
| A question he must answer before something would be lost: a line and its answers | `closing::question` | `crates/app_panels/src/closing.rs` |
| The one way to another project, with the question whether to save this one | `Window::leave_for` | `crates/video_app/src/going.rs` |
| A row that is not a value of the project | `rows::plain` | `rows.rs` |
| A button with words | `buttons::word_button` | `buttons.rs` |
| A button with an icon and a word, in a bar | `Button::words`, `Button::wide`, with `command_button` | `buttons.rs` |
| How far something has come | `paint::progress` | `paint.rs` |
| A round button in the corner of the top bar, with a dot for something new | `buttons::round` | `buttons.rs` |
| Dims all behind a window that must be answered first | `dialog::veil` | `dialog.rs` |
| The keys of the window for files, and the letters he types there | `keys::in_files` | `keys/in_files.rs` |
| What hangs under a button until he clicks elsewhere | `dialog::under` | `dialog.rs` |
| The next film, and how far the one being made is | `App::export` | `crates/app_commands/src/export.rs` |
| Menus: icons, colours, red rows, menus inside menus, the label colours | `menu::open`, `menu::show`, `Row`, `Menu::submenu`, `Menu::labels` | `menu.rs` |
| A list to choose from that he can search | `menu::searched` | `menu.rs` |
| Things to add: in submenus he can look through, and all of them found when he types | `menu::open_to_add` with `menu::searched` | `menu.rs` |
| Where a node or an effect belongs among what can be added, and in what order | `ItemSpec::category`, `schema::categories`, `schema::place_in_category` | `crates/app_project/src/schema/nodes.rs` |
| The same with what is chosen as chips over it, or with words in its field already | `Menu::chips`, `menu::open_window` | `menu.rs` |
| A name he can change by a double-click | `rename::name`, `rename::over`; from a command `rename::start` | `rename.rs` |
| A canvas that is moved and zoomed: the view, one layer for all that lies on it, and its dots (also behind the comp in the viewer) | `board` | `board.rs` |
| One value in a row by itself, as on a node | `rows::one`, `rows::height_of_one` | `rows.rs` |
| Names of inputs, outputs, lines and sections that he can change, and the line of a section | `lines::name`, `lines::section` | `lines.rs` |
| A word that is not the name of a thing in the project, changed where it stands | `rename::word`, `rename::word_if_asked` when a double-click does something else, `rename::start_word` | `rename.rs` |
| How many use something, in a round badge | `buttons::count`, `Row::users` in a menu | `buttons.rs` |
| A row in a menu that can be deleted there | `Row::cross`, `Pointed::Crossed` | `menu.rs` |
| A right button that does something else than open a menu | `pointer::pressed_right`, `keys::no_menu_now` | `pointer.rs` |
| Drag to sort: lists, rows sideways, grids | `reorder::run`, `reorder::grab` | `reorder.rs` |
| Pulling a line from one thing to another | `whip` | `whip.rs` |
| The round tool menu | `pie::open`, `pie::show` with the commands of the tools | `pie.rs` |
| The pointer: always the same arrow, a sign over handles | `cursors::scale`, `cursors::turn`; egui's own names become our drawings | `cursors.rs` |
| The box beside the pointer that shows the tool | `cursors::tool_box` | `cursors.rs` |
| Something that follows the hand from the press, and keeping clicks away from the rest meanwhile | `pointer::pressed`, `pointer::shield` | `pointer.rs` |
| Following the pointer without a button, with numbers typed on the way (G, S) | `modal::Modal` | `modal.rs` |
| A place typed in pixels or as `50%` | `numbers::typed_place` | `numbers.rs` |
| The button in the corner of a panel that ends a solo | `corner::show` | `crates/app_panels/src/corner.rs` |
| Search windows | `SearchBox` with a list of `Hit`. The commands: `search.rs` in app_panels, with `Habits` for recent and pinned | `search_box.rs` |
| A setting with steps | `slider::steps`; Backspace over it = normal. The greys of the window are functions (`tokens::surface()`), as he sets how light they are | `slider.rs`, `tokens/surfaces.rs` |
| Pulling without an end: the pointer comes in again at the other side of the window | `round::pulled` for how far, `round::place` for where | `round.rs` |
| Wheel, middle button and Alt / Ctrl with them | `pointer::moved` | `pointer.rs` |
| Something longer than its panel | `scroll::down` | `scroll.rs` |
| Small pictures of files, in any list | `small_pictures::draw` | `small_pictures.rs` |
| Dragging media, comps and bins from one panel to another | `carry::take`, `over`, `dropped_on` | `carry.rs` |
| The same with no button held, until he clicks | `carry::hang` | `carry.rs` |
| A search field with filters as chips, offers under it and buttons in it | `FilterField` | `filter_field.rs` |
| Text with what he searched for marked, and a path cut at its start | `paint::text_found`, `paint::end_of` | `paint.rs` |
| Wheel and middle button in a list of things | `pointer::listed` | `pointer.rs` |
| Every question about a key that is held or pressed | `keys::*` | `keys.rs` |
| What lies in Media, found and sorted | `App::media_entries`, `App::found_media` | `crates/app_commands/src/media/` |
| Choosing files or a place for one, everywhere | `App::file_requests`, answered in | `crates/video_app/src/choosing.rs` |
| How that window looks | `FilesWindow` | `crates/app_panels/src/files/` |
| Writing to his own project file, and whether someone else changed it | `ToFile`, `belongs_to` | `crates/video_app/src/his_file.rs` |
| The work he has open, saved and put away | `WorkFile` | `crates/video_app/src/work_file.rs` |
| The small picture of a layer | `thumb` | `crates/app_panels/src/thumb.rs` |
| EVERY node, in every panel: its rows, sockets and size, then how it is drawn | `nodes::shape`, `nodes::board`, then `Scene` | `crates/app_commands/src/nodes/`, `crates/app_panels/src/nodes/draw.rs` |
| Choosing a graph, a new one, a copy, how many use it | `nodes::picker` | `crates/app_panels/src/nodes/picker.rs` |
| The label colours in a menu | `label_menu` | `crates/app_panels/src/label_menu.rs` |
| What a value gets through a wire now | `App::wired` | `crates/app_commands/src/nodes/` |
| The small picture and the drawing time of a node | `Desk::thumbs.node`, made by `Renderer::seen_nodes` | `crates/app_render/src/graph/watch.rs` |
| What he keeps for every project | `Library`, on disk `LibraryFiles` | `crates/video_app/src/library_files.rs` |
| The menu on a layer | `layer_menus::rows` | `crates/app_panels/src/layer_menus.rs` |
| The label colour a clip has by itself, from its picture or its kind | `own_color` in `timeline/clips.rs`, `tokens::label_of`, `main_color` | `crates/app_color/src/main_color.rs` |
| Label colours: a menu of their own, or among other rows | `label_menu::show`, `rows` with `follow` | `crates/app_panels/src/label_menu.rs` |
| Files and comps carried over the clips or the picture | `media_drop` | `crates/app_panels/src/media_drop.rs` |
| The button that shows the tool and opens the round menu | `viewer::tool_button` | `crates/app_panels/src/viewer.rs` |
| The menu of an effect or another part, in Properties and in the timeline | `parts::part_rows` | `crates/app_panels/src/properties/parts.rs` |
| Which clip is seen where when several lie over each other in one row | `covered::pieces`, `covered::runs` | `crates/app_panels/src/timeline/covered.rs` |
| What clips do to others where he puts them: cut them, lie over them or stand beside them | `Edit::lay` with `Lands`, `Edit::put_between` | `crates/app_project/src/edit/stack.rs` |
| Where clips and rows of the timeline are, for drawing and for the pointer | `Sight`, `rows::list` | `crates/app_panels/src/timeline/` |
| How high a row of values is, and the edge he drags to change it | `App::set_row_height`, `timeline/heights.rs` | `crates/app_commands/src/levels.rs`, `crates/app_panels/src/timeline/heights.rs` |
| The panel beside the clips and its pages; going to a layer or a place in the timeline with the same zoom | `Side`, `Ask`, `View::look_at` | `crates/app_panels/src/timeline/` |
| A value drawn as a line over time, with its keyframes as points: the volume | `App::{add_points, pull_line, move_points, reset_points}` do it, `timeline/volume.rs` draws and hits | `crates/app_commands/src/levels.rs`, `crates/app_panels/src/timeline/volume.rs` |
| The time of a clip: which moment of its film is seen when | `ClipTime` has the rules, `Edit::set_clip_time` gives a clip another one, `App::{set_speed, move_times, add_times, soften, type_places}` do it to all picked, `timeline/time_row.rs` draws and hits | `crates/app_project/src/clip_time.rs`, `crates/app_project/src/edit/speed.rs`, `crates/app_commands/src/speeds.rs`, `crates/app_panels/src/timeline/time_row.rs` |
| Where the comp is on the screen, and back | `Stage` | `crates/app_panels/src/viewer/stage.rs` |
| The film small in a corner of the 3D view | `Film`; its picture is a `Shot` with `is_beside`, which waits for the viewer's own | `crates/app_panels/src/viewer/film.rs`, `crates/app_render/src/engine.rs` |
| Lines over the picture, seen on anything | `Line`, `dashes` | `crates/app_panels/src/viewer/lines.rs` |
| The handles | `Gizmo`, `gizmo::under` | `crates/app_panels/src/viewer/gizmo.rs` |
| The arrows of something in space | `Arrows`; what they stand on: `View::near`, `Deep::run` | `crates/app_panels/src/viewer/arrows.rs` |
| Seeing and using the real window in a test | `Bench` | `crates/video_app/tests/window/bench.rs` |
| What the window remembers from last time: layouts, open tabs, settings, how a panel is set | `Kept`, one field each | `crates/app_panels/src/kept.rs` |
| Where the panels are, and moving them | `Docking` | `crates/app_panels/src/docking/` |
| The canvas of nodes, in Nodes and in Render | `Nodes`, one per panel. What each looks at: `NodeViews`; whose turn it is: `App::enter_panel`, `App::shown_in` | `crates/app_panels/src/nodes/`, `crates/app_commands/src/nodes/view.rs` |
| Half films left by a crash | `HalfFilms` | `crates/video_app/src/half_films.rs` |
| Films being made, waiting and done | `Films`, `App::start_films`, `App::stop_film` | `crates/app_commands/src/render/films.rs` |
| Every film there will be, where it goes and its next version | `App::planned`, `Planned` | `crates/app_commands/src/render/places.rs` |
| A name made of rules, for files and for folders | `Flat::name_after` | `crates/app_project/src/graph/names.rs` |
| Where a Crop node cuts, on the comp itself | `Flat::framing` works it out, `App::crop_seen` says which, `Cropping` draws and moves it | `crates/app_project/src/graph/framing.rs`, `crates/app_commands/src/render/framing.rs`, `crates/app_panels/src/viewer/cropping.rs` |
| Something from the library in a project: linked or his own, and is there a newer one | `AssetLink`, `Edit::{bring_asset, link_asset}`, `App::{is_locked_thing, has_newer, update_linked, make_own}` | `crates/app_project/src/edit/assets.rs`, `crates/app_commands/src/assets/` |
| Something with all it is made of, from one project into another | `Edit::bring` | `crates/app_project/src/edit/bring.rs` |
| The library: what is in it, keeping something, putting it in | `Library`, `Kept`, `App::{save_assets, insert_assets}` | `crates/app_commands/src/assets/` |
| The library on the disk | `LibraryFiles` | `crates/video_app/src/library_files.rs` |
| What an effect or a group looks like, on a picture that is always the same | `Kept::preview` | `crates/app_commands/src/assets/preview.rs` |
| "Linked", which version, and the button that takes a newer one in | `linked::show` | `crates/app_panels/src/linked.rs` |
| A panel with a column on both sides, and the rows in those: places to look in, what is known about something | `Flanked`, `beside::{place, keyed, line}` | `crates/app_panels/src/beside.rs` |
| Picking pictures with a box | `Boxed` | `crates/app_panels/src/picking_box.rs` |
| A small film with a line under it that can be played and pulled | `PlayThrough` | `crates/app_panels/src/play_through.rs` |
| Values and files of a comp that are set by who shows it | `CompInput`, `Edit::expose`, `Project::input_spec_of` | `crates/app_project/src/exposed.rs`, `crates/app_project/src/edit/exposed.rs` |
| Films that wait, kept for when the app opens again | `film_queue` | `crates/video_app/src/film_queue.rs` |
| Is a finished film what was sent to it, picture by picture | `Signature` | `crates/app_media/src/signature.rs` |
| Words on one line in a field, with undo as one step | `text_input::field` | `crates/app_ui_kit/src/text_input.rs` |
| What a film from an Output is: size, rate, range, format | `Project::film_facts` | `crates/app_project/src/graph/output.rs` |
| How far a film has come, in words and as a part | `export::state` | `crates/app_panels/src/export.rs` |
