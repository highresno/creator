# 32. The camera of a film is worked out by us, with openMVG for the hard part

Accepted, 2026-12-26. Magnus wants tracking of the camera as a method of its own beside planar and point tracking, and said to build
the first version after the research. (M) = decided by him, the rest is ours.

## What it is for him

He tracks a film, and gets a camera layer that moves as the real one did, so that text and other layers stand still in the room.
The film is straightened with a lens effect, instead of bending what is put into it (M). Zooming while filming comes later (M).

## How

- `app_solve` holds all of it and knows nothing of projects or films: points per frame in, lens, camera per frame and places out.
- **Following:** `Follower` keeps some hundred corners spread over the picture. Each is followed forwards and back again, and dropped when
  it does not come home within 0.4 px. What he leaves out never gets a point.
- **Way:** openMVG (Rust, `openmvg-sfm`) finds the way through picked frames, then all of it is moved until it fits (`openmvg-ba`), with
  one lens for the whole film: focal length and two numbers for the bend. Then each frame of the film is placed among the points by
  itself, so a film of any length costs the same per frame.
- **Tripod:** a camera that only turned is worked out by our own code (`turning.rs`), and wins when it explains the film about as well. A
  camera that moves explains a tripod too, with distances it has made up.
- **Points by hand** are never thrown away, also when they fit badly.
- `Lay` puts the answer into a comp: the floor, the middle and the size are his to say. With nothing said, most points are about where a
  new layer lands.

## In the app

- `app_survey` reads the film, follows the points and asks the solver, on a thread of its own. The followed points lie on the disk
  beside the app (`camera_tracks`) and can be made again; the answer lies in the project, so a project opens with its camera.
- The track is a layer of its own, `survey`, that hangs on the film. A camera, or any layer in space, hangs on the track.
- What is put on a point keeps its place: a new answer is laid over the last one by the way of the camera, never by the floor again.
  When one of the two points of a length is gone, the size stays as it was.
- A point he deletes or sets counts from the next time he has it solved. He decides when, as each time takes a while (M).
- His own points are set with the tool for points of a track, where he is in the film, and are followed both ways from each.
- The film gets the effect Straighten Lens together with the camera, and it follows a new answer until he changes its values.
- How far each frame is off is drawn on the clip, not in a row: there is nothing in it to do.

## Measured

Three hand-held films of a room, 1280 x 720, 300 frames, where the real way of the camera is known: 1.0, 1.1 and 0.5 cm off over a way of
3 to 4 m, points 0.3 to 0.5 px off. As good as COLMAP on the same films. About 13 to 17 seconds to solve on four slow cores.

## Not chosen

- COLMAP: as good, but a large C++ library to build for Windows. The way back if openMVG should disappoint: only `moving.rs` changes.
- Models that say depth and camera at once: less exact, 1.6 to 4.1 cm on the same films, and as good only after the same work as here.

## What to know

- Setting the floor or a length moves the room. What he put in it before that does not come along.
- The focal length is found for a film that is not cropped: its middle is the middle of the lens.

- openMVG for Rust is young, from October 2026. Its version is held by `Cargo.lock`.
- Its Global way found nothing on these films, so the Incremental one is used.
- From a film nobody can know how large the room is. He says it with two points and a length.
- A camera that only slides, and never turns, says nothing about its focal length: any lens explains it, with a room that is deeper or
  flatter. What is put into the film still stands still.
- `Solved::angle` under 1 degree: distances are not to be trusted, and he must be told.
- Not tried: rolling shutter, zoom, 4K, his own films.
