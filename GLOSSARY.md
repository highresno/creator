# What the words mean

Code name first. The display names are in `crates/app_labels/src/labels.txt`; rename there and only there.

| Code name | What it is | Where |
| --- | --- | --- |
| `project` | Everything that is saved | `crates/app_project/src/project.rs` |
| `comp` | A picture with a size, a rate and layers in time | same |
| `track` | A row in the timeline. Higher = in front | same |
| `thing` | Anything with an id that can be pointed at | `crates/app_project/src/thing.rs` |
| `layer` | One thing on a track: solid, image, video, comp ... | `crates/app_project/src/layer.rs` |
| `span` | When a layer is there. `end` is the first frame without it | same |
| `marker` | A mark in time on a comp or a layer, in frames of the comp. `length` 0 = a point | `crates/app_project/src/marker.rs` |
| `group` (layers) | A saved choice of layers in a comp. Nothing moves because of it | same |
| `item` | A part in a list on a layer, mask or graph: an effect, a shape, an animator, a node | `crates/app_project/src/item.rs` |
| `family` | Which list: effects, shapes, animators, nodes | same |
| `holder` | The layer, mask or graph a part is on | same |
| `outline` | A shape: made from numbers or from points | `crates/app_project/src/schema/shapes.rs` |
| `matte` | Another layer's alpha or brightness as a part of a mask | same |
| `cutout` | A person or a thing found in a film from what he painted on it, as a part of a mask. He reads "Roto brush" | same |
| `hint` | One stroke of that brush: in or out, on one frame of the film | `crates/app_project/src/content/hints.rs` |
| `run` (of hints) | A stretch of the film that was worked out again from one frame, forward or back | same |
| `mark` (of a cutout) | A frame where he has painted on it, or where a run began | `crates/app_commands/src/drawing/cutout_runs.rs` |
| `fixes` | What he has put right by hand in a cutout, as a part of the mask. He reads "Fixes" | `crates/app_project/src/schema/shapes.rs` |
| `denoise` | The effect that takes the noise out of a film | `crates/app_render/src/denoise/mod.rs` |
| `clean copy` | A film with its noise taken out already, on the disk, to be played. A `light copy` is only smaller | `crates/app_denoise/src/link.rs` |
| `matte maker` | Finds edges with a model for Clean Matte before anybody looks at them | `crates/app_cutout/src/matte/maker.rs` |
| `lens_straighten` | The effect that takes the bend of a lens out of a film, by what a tracked camera has said | `crates/app_render/src/effects/distort.rs` |
| `solve` | Working out from followed points how the camera moved. `pose` = where it was in a frame, `lay` = how the room lies in a comp | `crates/app_solve/src/lib.rs` |
| `clean_matte` | The effect that cleans what cut a layer out, whatever it was: a mask, a roto, a key. Also takes the black away from what is filmed on black ("Unmult") | `crates/app_render/src/effects/clean_matte.rs` |
| `grade` | The effect for all light and colour of a picture, in sections | `crates/app_render/src/effects/grade/mod.rs`, `crates/app_project/src/schema/grade.rs` |
| `section` | Values of an effect that fold and are switched off together: those of the effect itself, or those he makes in a graph | `ParamSpec::in_section`, `graph::Section` |
| `tapped` | An effect whose picture is also handed to the window, for a histogram and for picking colours | `crates/app_render/src/tapped.rs` |
| `lens_flare` | The effect that follows the light of a lamp through a real lens | `crates/app_render/src/flare/mod.rs`, `crates/app_project/src/flare.rs` |
| `reflection` | One of the shapes in a lens flare: light thrown back by two surfaces of glass. It is called by those two | `crates/app_lens/src/plan.rs` |
| `lamp` | Where the light of a flare comes from | same |
| `squeezed` | A lens with cylinders in front, which films a wider picture. He reads "Anamorphic" | `crates/app_lens/src/design.rs` |
| `cine_bars` | The effect that lays bars over and under the picture, or beside it. He reads "Cinebar" | `crates/app_project/src/bars.rs`, `crates/app_render/src/effects/framing.rs` |
| `free` (of bars) | What the bars leave of the frame | same |
| `midpoint` (of a vignette) | How far in its line lies. He drags the line | `crates/app_project/src/vignette.rs` |
| `framing` | What goes around the picture: these two effects, and what he can drag of them in the viewer | `crates/app_commands/src/drawing/framing.rs` |
| `numbers` (of a film) | What the camera wrote, before it is made into light | `crates/app_render/src/films/numbers.rs` |
| `ink` | What an outline is filled or stroked with: a colour or a gradient | `crates/app_geom/src/draw.rs` |
| `pen` | How a stroke goes: width, side, corners, ends, dashes | same |
| `contour` | One line of a path, open or closed | `crates/app_project/src/content.rs` |
| `growing` | The open line the pen adds points to | `crates/app_commands/src/drawing/pen.rs` |
| `side` | The curve from one point to the next | `crates/app_path/src/contour.rs` |
| `modifier` | Offset, trim or repeat on a shape | `crates/app_path/src/change.rs` |
| `ease` | The shape of the way from one keyframe to the next: a curve, a swing or a hold | `crates/app_project/src/ease.rs` |
| `swing` | A spring or a bounce: one movement for the whole way | same |
| way, stretch | What lies between two keyframes that follow each other | `crates/app_commands/src/eases.rs` |
| `drawing` | Brush strokes in the order they were made; a keyframe holds a whole one | `crates/app_project/src/content/drawing.rs` |
| `dab` | One round touch of the brush | `crates/app_paint/src/walk.rs` |
| `animator` | Moves the letters of a text layer | `crates/app_project/src/schema/text.rs` |
| `axis` | Something a font can change by a number: weight, width | `crates/app_project/src/content/font.rs` |
| `face`, `setting` | One style of a font from one file; where its axes stand | `crates/app_text/src/face.rs` |
| `letter` | What is seen as one character: with its accents, or several joined | `crates/app_text/src/layout.rs` |
| `run` | Letters after each other with the same style | `crates/app_project/src/content.rs` |
| `unit` | What an animator moves as one piece: letter, word, line, all | `crates/app_text/src/units.rs` |
| `change` | One thing an animator does: position, opacity, an axis | `crates/app_text/src/change.rs` |
| `typing`, `caret`, `marked` | He writes in a text in the picture; where he is, and the letters he has chosen | `crates/app_commands/src/typing.rs` |
| `drawing`, `brush_stroke` | What is painted, and one movement of the brush | `crates/app_project/src/content/drawing.rs` |
| `shown`, `rows` | When a value has a row, and the rows a thing has now | `crates/app_project/src/schema/shown.rs` |
| `mask` | A shape in the comp that others point at. Shared | `crates/app_project/src/mask.rs` |
| `painting` | A mask that is laid on in its colours by a Paint effect (`paints` is on). He reads "Drawing" | same |
| `graph` | Nodes. Shared by the whole project | same |
| `media_item` | A file in the project | same |
| `bin`, `smart_bin` | A folder in the Media panel; a saved search there | `crates/app_project/src/library.rs` |
| `filing` | How a file or comp lies in the Media panel: bin, label, favourite, when it came | same |
| `rule`, `filter` | What stands in the search field of Media: words, and exact filters | same |
| `profile` | How the numbers in a file stand for colours | `crates/app_color/src/lib.rs` |
| `light copy` | A smaller film the viewer plays instead of a heavy one | `crates/app_media/src/copies.rs` |
| `prop` | A value with its keys, drivers and expression | `crates/app_project/src/animation.rs` |
| `key` | A value at one frame (never "keyboard key" in the project crates) | same |
| `driver` | Makes a value copy another one | same |
| `node` | A part of a graph. Every effect is one too, under the same code name | `crates/app_project/src/schema/nodes.rs` |
| `socket` | Where a wire begins or ends: a node and a code name | `crates/app_project/src/graph/mod.rs` |
| `flow` | What goes through a wire: a picture, a number, a colour, a switch ... | same |
| `carried` | A number or a colour on its way through wires. White is 1, black is 0 | `crates/app_project/src/graph/carry.rs` |
| `port` | A socket as it is shown: name and flow | `crates/app_project/src/graph/ports.rs` |
| `spot` | A node in the graph of one layer, through the groups it is in | `crates/app_project/src/graph/flat.rs` |
| `section` | A heading in the inputs of a graph that opens and closes, with a switch if he wants | `crates/app_project/src/graph/mod.rs` |
| `line` | One of the inputs, outputs or sections of a graph, or an entry of a menu or a repeat | `crates/app_commands/src/nodes/lists.rs` |
| `source` (of films) | A node whose lines are comps or files: each line is a film of its own | `crates/app_project/src/graph/sources.rs` |
| `rule` | A line of a Name node or an Output folder: a part of a name, or something done to it | `crates/app_project/src/graph/names.rs` |
| `lead` | The comp or file a film is made of. It gives the length, the rate and the sound | `crates/app_project/src/graph/output.rs` |
| `asset` | Something he keeps for all his projects: a comp, Effect Nodes, a group or an export workflow | `crates/app_commands/src/assets/library.rs` |
| `exposed` | A value inside a comp or a graph that is set by who uses it | `crates/app_project/src/exposed.rs` |
| `linked` | A comp or a graph as the library has it: it can not be changed in the project | `crates/app_project/src/edit/assets.rs` |
| `plug` | A socket with a place on a node | `crates/app_commands/src/nodes/shape.rs` |
| `watched` | A node whose picture or time is asked for beside the picture of the comp | `crates/app_render/src/graph/watch.rs` |
| `mate` | The other end of a repeat | `crates/app_project/src/graph/mod.rs` |
| `address` | Where a value is: owner and code name | `crates/app_project/src/thing.rs` |
| `eval` | Works out what values are at a `moment` | `crates/app_project/src/eval.rs` |
| `spec` | The description of a value or effect: default, range, unit | `crates/app_project/src/schema/mod.rs` |
| `store` | Holds the project and its one history | `crates/app_project/src/store.rs` |
| `step` | One thing undo takes back | same |
| `session` | What is open and picked. Never saved, never undone | `crates/app_commands/src/app.rs` |
| `targets` | The picked layers an action works on | same |
| `place` | Of a layer: its place among the others on its track, 0 = by time. Decides who is in front | `crates/app_project/src/layer.rs` |
| `stack` | All layers of a track, the one at the back first | same |
| `open` | Of a track: it shows a row for each layer | `crates/app_commands/src/timeline.rs` |
| `mode` | Edit or Composite: how he works, not a kind of comp | `crates/app_commands/src/mode.rs` |
| `aim` | Which track and time the pointer is over: what cuts without a picked clip and markers go by | `crates/app_commands/src/timeline.rs` |
| `solo` | Some layers alone in the timeline, and in the viewer too unless he says otherwise | same |
| `group` | A saved choice of layers to see alone. Nothing moves because of it | `crates/app_commands/src/group_cmds.rs` |
| `cut`, `becomes` | A trim with one of the tools, and what it makes of a clip | `crates/app_commands/src/cuts.rs` |
| `clip time` | Which moment of the film is seen when in a clip. Points with a straight line between two: `at` = when in the clip, `film` = the moment of the film, both in seconds, `soft` = for how long the speed goes over | `crates/app_project/src/clip_time.rs` |
| `stretch`, `jump` | The time from one point to the next, with one speed; two points at the same time, so the film skips there | same |
| `landing` | Where a file or comp he holds would be | `crates/app_commands/src/drop_media.rs` |
| `range` | What is played of a comp. Its end is the first frame that is not there; what he sees as End is the one before | `crates/app_commands/src/time_cmds.rs` |
| `command` | Anything the app can do | `crates/app_commands/src/command.rs` |
| `need`, `reason` | When a command can run, and why it is grey | `crates/app_commands/src/needs.rs` |
| `ledger` | What the prototype can do and how far each thing is here | `docs/ledger.md` |
| `sample moment` | One left and one right number of sound; positions in sound count them from frame 0 | `crates/app_audio/src/rate.rs` |
| `source` (sound) | Gives the sound of files to who asks | `crates/app_audio/src/source.rs` |
| `mixer` | A project and a piece of time in, sound out | `crates/app_audio/src/mixer.rs` |
| `volume` | How loud a layer is, in dB. 0 = as the file | `crates/app_project/src/schema/transform.rs` |
| `muted`, `sound_off` | Out of the result altogether; only the sound is off | `crates/app_project/src/layer.rs` |
| `player` | Plays a comp and says which frame is heard | `crates/app_audio/src/player.rs` |
| `output` | What the sound comes out of: a sound card, or nothing but time | `crates/app_audio/src/output.rs` |
| `turn` | One start of playing. A jump is a new one | `crates/app_audio/src/feed.rs` |
| `wave`, `peak` | Sound as a picture; how far it goes up and down in a piece of time | `crates/app_audio/src/wave.rs` |
| `faults` | Files that could not be heard, and why | `crates/app_audio/src/mixer.rs` |
| `picture` | One decoded picture, in the decoder's own packing (never "frame": that is a time) | `crates/app_media/src/picture.rs` |
| `details`, `facts` | What a file is. The `facts` are the part that is saved in the project | `crates/app_media/src/details.rs` |
| `intra` | Every picture in a film stands on its own (ProRes, XAVC-I) | same |
| `Moment` | A time in a film since its first picture | `crates/app_media/src/source.rs` |
| `film` | A video file we write; its `kind` is which ProRes | `crates/app_media/src/writer.rs` |
| `copy` | A light copy of a heavy film, only for the viewer | `crates/app_media/src/copies.rs` |
| `purpose` | What a picture is for: `Watch` may use a light copy, `Export` never | `crates/app_media/src/pool.rs` |
| `plan` | What to make a film of, where, and which kind | `crates/app_export/src/plan.rs` |
| `expression` | Code on a value. Its result is shown in the place of the value | `crates/app_project/src/animation.rs` |
| `refs`, `@0` | What the names in the code stand for. `@0` is the first of them | same |
| `fault` | Why the code on a value gives nothing: `circle`, `too_much` or something in the code | `crates/app_project/src/eval.rs` |
| `work` | How much a value has cost to work out, in steps, never in seconds | same |
| `scripts`, `engine` | Runs expressions; one JavaScript engine with the After Effects words in it | `crates/app_expr/src/engine.rs` |
| `space`, `is_in_space` | Where layers with a depth stand: x right, y down, z away. A layer that is not there is `flat` | `crates/app_project/src/space.rs` |
| `view` (space) | From where, and how, space is seen: by a camera or by him | `crates/app_geom/src/space.rs` |
| `free view` | Space seen from outside. A way of looking, never saved | `crates/app_commands/src/free_view.rs` |
| `depth` | How far away something is from who looks. 1 = seen in its own size | `crates/app_geom/src/lib.rs` |
| `held`, `deep` | What the handles are around, and how it stands in space | `crates/app_commands/src/holding.rs` |
| `way` | One of the three axes: right, down, away | `crates/app_commands/src/view.rs` |
| `piece`, `cut` (space) | A part of a layer that nothing goes through, and the line where it ends | `crates/app_render/src/sorting.rs` |
| `line`, `door` | How another program on this computer talks to the app, and where it calls in | `crates/app_line/src/door.rs` |
| `bridge` | The small program an AI starts to reach the app | `crates/app_bridge/src/lib.rs` |
| `request` | One thing he has asked an AI for. All that is done for it is one undo step | `crates/app_project/src/store.rs` |
| `hands` | What an AI has picked and where its playhead is, so that his own stay put | `crates/app_commands/src/hands.rs` |
| `scene` | A Blender scene as media: its file, scene, camera and pass | `crates/app_project/src/library.rs` |
| `pass` | One of the pictures a scene gives at once: colour, depth, normals ... | same |
| `maker` | The Blender without a window that the app starts to make pictures | `crates/app_scenes/src/maker.rs` |
| `state` (scenes) | One version of a scene file, saved or not. All pictures belong to one | `crates/app_scenes/src/store.rs` |
| `shot` | One frame of a scene in one state and quality | `crates/app_scenes/src/state.rs` |
| `quality`, `finals` | `Preview` is quick, `Final` is as the scene says. The export takes only finals | `crates/app_scenes/src/store.rs` |
| `run` | The frames of one scene that a comp needs | `crates/app_scenes/src/runs.rs` |
| `sign` | A small file that tells the add-on where a running app is | `crates/app_scenes/src/hub.rs` |
| quick build | A program one thread puts on his PC minutes after a change, beside the app and with a copy of his work | `docs/decisions/0019-quick-builds.md` |
| built on his PC | Experimental's update button builds the newest change there, from the project beside the program | `docs/decisions/0021-built-on-his-pc.md` |
| `browse` | The window where he chooses files and places, and what he does on the disk there | `crates/app_commands/src/browse/` |
| `pin` (folder) | A folder he keeps at the side of that window: one of the project, or one of Create | same |
| `look` | What to read of a disk: which folder, what he searches for, in which order | `crates/app_browse/src/folder.rs` |
| `job`, `trouble` | One thing to do with files on the disk; why it could not be done | `crates/app_browse/src/work.rs`, `trouble.rs` |
| `trace` | What is followed through a film, on screen `Track`: a layer that hangs on the film. `track` is a row of the timeline | `crates/app_project/src/content/trace.rs` |
| `anchor` (trace) | A frame where he has said himself where it lies. The same as a repair | same |
| `spot` | One place of his own on a trace, on screen `Point` | `crates/app_project/src/schema/trace.rs` |
| `survey` | How the camera of a film moved, on screen `Camera Track`: a layer that hangs on the film. Its **room** is what it found: the way of the camera (`stands`) and the places (`points`) | `crates/app_project/src/content/survey.rs` |
| `mark` (survey) | A point of his own in a camera track, by the frames where he has said where it is | same |
| `lay` | How a room lies in the comp: the turn, the size and the place | same |
| `tied_at` | The frame of the film in which a layer or a mask was tied to a trace | `crates/app_project/src/layer.rs` |
