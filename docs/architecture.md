# What goes where

A crate may only use crates in rows above its own. `cargo xtask rules` stops anything else.

| Row | Crates | Job |
| --- | --- | --- |
| 1 | `app_time`, `app_geom`, `app_color` | Exact time, matrices, colour spaces |
| 1 | `app_media_ffi` | The way to FFmpeg. The only crate with unsafe code, and only `app_media` uses it |
| 1 | `app_line` | How another program on this computer calls the app: Blender, and the bridge for an AI |
| 1 | `app_frames` | What was slow to work out for each frame of a film, kept on the disk |
| 1 | `app_lens` | What light does inside a camera lens: which reflections a lamp gives, and where they land |
| 1 | `app_solve` | Follows points through a film, and works out from them how the camera moved, its lens and where the points are in space |
| 1 | `app_browse` | Folders, drives and what he does with files on them. Knows nothing about this app, so that his others can use it |
| 2 | `app_bridge` | The small program an AI starts. MCP on one side, `app_line` on the other; it knows nothing about the tools |
| 2 | `app_project` | The project, what values exist, the one way to change it, undo |
| 3 | `app_format`, `app_labels` | Project files and autosave. Every word on screen |
| 4 | `app_media`, `app_text`, `app_path`, `app_paint`, `app_expr` | Decoding, text, shapes, strokes, expressions |
| 4 | `app_update` | Finds a new version of the app, fetches or builds it, and puts it in place |
| 5 | `app_render`, `app_audio` | A project and a frame in, a picture or sound out |
| 6 | `app_export` | Files out, through the same picture as the viewer |
| 6 | `app_scenes` | Scenes from Blender as media: has their pictures made, and says which frames a film needs |
| 6 | `app_cutout` | The roto brush: finds and follows what he painted on, in a helper of its own |
| 6 | `app_denoise` | Films with their noise taken out, made in the background and kept on the disk |
| 6 | `app_trace` | Follows something flat through a film, or single places on it |
| 7 | `app_survey` | The camera track of a film: follows the points, has the way of the camera worked out, and lays the room in the comp |
| 8 | `app_commands` | Everything the app can do, without a window |
| 9 | `app_ai` | What an AI can do in the app, without a window: reads, changes, runs commands, asks for pictures and films |
| 10 | `app_ui_kit` | Tokens and building blocks. The only place that touches egui's own controls |
| 11 | `app_panels` | Viewer, timeline, Properties, Nodes, Render, Media |
| 12 | `video_app` | The window, threads, files, start and crash recovery |

## How a change travels

A key, menu, button or field asks for a command or a drag. The `Store` makes a new project out of the old one and shares
all that did not change, checks that it hangs together, and remembers the old one as the undo step. The engine and the
autosave get an `Arc` of the project and work on it on their own threads. Nobody waits, and nobody sees a half-made
change. The viewer, the timeline and the export read the same project through `Eval`, so they can not disagree.
