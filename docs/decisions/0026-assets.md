# 26. The library is a folder of assets he points at, and a project never needs it

Accepted, 2026-12-26. Magnus asked for an asset browser "as Blender's, but the best we can make", decided the points marked (M) on
cards, and pressed Bygg on the summary. The rest is ours.

## What an asset is

- A comp, Effect Nodes, a group, or an export workflow, each as a small project of its own with all it is made of (`Kept`). So it is read,
  checked and brought up to date like any project, and a new kind of thing needs no new kind of file.
- **Its files are not copied. It says where they are (M).** Fonts are known by name. What is moved in the app's own window is followed.
- Picked layers become a comp in the library; the project stays as it is. What follows something that does not come along moves as it did.

## Linked or his own

- A switch in the panel says which, for everything he puts in from then on (M). Linked = locked, and only what is exposed can be set.
  An own copy knows where it came from, but saving it makes a new asset unless he presses Update.
- What is linked lies whole in the project. A library that is gone or changed never changes a project.
- A newer version is marked, and comes in when he says so, one or all, as one step (M). What he has set stays, except for values the new version
  no longer has.
- Edit asset opens the original as a comp or nodes in the project he is in. There is no other place to edit.

## Values of a comp set from outside

- `Comp::inputs` says which values are exposed. The value stays where it is in the comp and is what everyone starts with; each layer that shows
  the comp has one of its own, with keyframes and all else a value has. No layer inside knows about it.
- A file can be exposed too. Another one fills the same place, whole, in the middle.

## On the disk

- One folder that he picks (M), "Create Assets" in Documents until then. In it one folder for each asset, with `asset.json` (what he has said
  about it) and one file for each version. Folders in the panel are only in `library.json`: moving an asset between them moves no files.
- Older versions stay, for a list of versions later. What he deletes goes in `Deleted` there.
- When the library moves, all is copied before anything is taken away.
