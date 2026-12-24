# 15. Blender scenes are media, and a Blender without a window makes their pictures

Accepted, 2026-12-24 (decided by the thread that built it). The wish: cut Blender scenes together without rendering them
first, so he knows exactly which frames he must render.

## How

- A scene in the project is a media item with a `scene`: file, scene, camera, pass. Layers show it like a film, so trims,
  cuts, effects, comps in comps and export work with nothing added.
- The app starts a Blender of its own without a window (the maker) and asks it for one frame at a time. The maker writes
  a file with all passes, in light with 16-bit floats, and the app reads the pass it wants. The files are the cache too.
- The plan was shared memory. A file is slower to read (about 25 ms at 4K, two at a time) but needs no unsafe code, leaves
  nothing hanging when Blender crashes, and is still there tomorrow and without Blender.
- The Blender he works in never makes pictures. The add-on there writes a copy of the unsaved scene when he has been
  still for a moment, and the maker takes that. His file is never written.
- They talk over a line on this computer only. Who calls must know a word that is new each time the app starts.
- Preview: longest side 1280, at most 16 samples. Final: as the scene says. The viewer shows a final where there is one.
  The export takes only finals, and only of one version of the file, so no film mixes two.
- When the maker crashes it is started again. When the same picture crashes it twice, the scene gets a fault until he asks
  again. Without Blender, what is made already is shown, and everything else in the app works.
- `runs` goes through a comp and gives the frames that are seen of each scene. `not_made` leaves out those that are done.

## Limits

- Any change in a file makes all its pictures old. Nobody can know from outside which frames it touched.
- A linked file or a texture that changes outside Blender is not noticed until the scene is saved.
- Baked physics beside the file may not follow an unsaved copy.
- A scene or camera that gets another name in Blender is not found. The fault says so.
- `runs` does not list scenes that are only used as an input inside Nodes. The export makes them when it gets there.
- Files that nodes in the scene would write are not written, and the video editor in Blender is not used.
- `Tracks::add_layers` makes a camera and empties of those in the scene, as layers with a key on each frame. They are a copy:
  when the camera moves in Blender they must be made again. Tracking points must be made into empties first.
- 100 pixels are one unit in Blender. A camera without perspective is left out, and a shifted lens is not followed: ours
  has neither. Blur counts on units of a metre and a film 36 mm wide.
- The picture is not live while he turns the view in Blender. That needs a feed of his window, which is another thing.

## Tested

With Blender 5.3.1 as a library on Linux: right frame, camera, passes, crash, changed and lost file, unsaved changes, and
that the camera and the empties agree with the picture. `SCENE_LIBRARY=<python with bpy> cargo test -p app_scenes` runs it: `bpy` is on PyPI.
Without that, only what needs no Blender is tested.

Not verified: Windows, the speed on his graphics card, the add-on's timer in a real window, and `install_addon`.
