# 25. Exports are workflows of nodes, kept as groups and used again

Accepted, 2026-12-26. Magnus asked for "the ultimate export nodes", decided the points marked (M) on cards, and pressed Bygg
on the summary. The rest is ours.

## One chain

- Comps or Media, then nodes that change the picture (Crop frame, Resize, effects), Encode, Name, and Output folder, one after the
  other as effects are (M). Output folder is the end (M). Name can stand anywhere after the source (M). A branch is another version.
- A wire has a kind (`Flow`): picture, file, and later sound and stills. An Encode turns what comes in into a file. A new kind of
  file is a new Encode choice, not a new Name or Output folder: these only know that something is a file (M).
- **A source has lines, one comp or file each (M). One film = one Output folder and one line, `FilmId`.** Everything on the way is asked
  about one film at a time: `Flat::of_film`. A file is made as a comp that only exists while the film is made.
- Setups from before are changed when the project is opened (format 3): each old Output becomes Encode, Name and Output folder.

## Names and folders

- A name is a numbered list of rules, and so are subfolders, each rule a folder of its own (M). A new Name begins with the original name,
  or with the one before it, so a second Name adds to the first.
- The main folder is chosen in the app's own window (M). Exposed on a group it is a value as any other, with the default of whoever
  made the group (M). None chosen = the folder of the export window.
- A version counts up until the name is free on the disk and among the films that wait.

## Crop

- One frame for all, in shares of the room there is, and one of its own for each line that he has moved in the viewer (M). It is kept on the
  line of the source (`<line>.framed`, `<line>.frame_at`), so a branch with another shape follows the same place. On whole pixels.
- Not in the viewer for a file in a Media node: the viewer shows comps. There the frame is that of the node.

## The library

- A group that makes files can be kept in the library like any other. It holds no source, so it knows nothing of the project it came from.
- He chooses for each use: linked, locked in the project, or his own (M). `Graph::asset` says which asset, linked or not, and which version.
  It says nothing about graphs, so other kinds of assets can have one.
- A newer version in the library is marked and only taken in when he asks: "Merke, og jeg oppdaterer" (M). The project keeps its copy,
  so a project never needs the library to look as it did.

## Making films

- H.264, HEVC and AV1 are made by the graphics card (NVENC), with a quality, or a bitrate he sets (M). No x264: GPL. Without such a card
  they fail with words that say so. ProRes is made by the processor as before.
- Every film is played through before it gets its name, and each picture is compared with what was sent, as 12 x 8 parts of brightness and
  colour. A film that is not whole is an error, not a file.
- Films that wait are kept on the disk, each with the project as it was, and go on when the app opens again. One that was begun twice
  without an end is left out and he is told: it may be what closed the app.
