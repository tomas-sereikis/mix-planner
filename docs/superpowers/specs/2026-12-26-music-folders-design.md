# Music folders

**Why.** The app is to be open source and has to suit any DJ. Today it reads one folder, `~/Music/MusicLibrary`, and shows only its first level, in a drop-down.

**Goals.** Any number of music folders, added in the app; browsing them as a tree; nothing to set up beyond choosing a folder.

**Not now.** What folder levels mean (STYLE / PERIOD filters), smart folders, rekordbox, Serato, Engine DJ. **Never:** changing the user's files or Traktor's collection.

## Approaches
1. **Folders first, DJ software adds to them** (chosen): everybody has files; grids, ratings and plays come from Traktor where it is found.
2. Folders only: simplest, loses what Traktor knows.
3. The DJ software's collection first: useless without one, and much work for each program.

Meanings for folder levels were drawn and dropped: more to set up than they give, as the tree already does it.

## The tree
- A column between the filters and the list; its width can be dragged, one button folds it. Both are remembered, and so are open branches and the chosen folder.
- `All tracks`, then each music folder with its subfolders to any depth.
- A click shows the folder with everything inside it; ⌘-click adds or removes one. It works together with key, BPM and the other filters.
- Two numbers: tracks that fit the filters now, and all. Folders where nothing fits are dim.
- The FOLDER drop-down and the FOLDER column go away. YEAR and ADDED stay.

## Adding and removing
- `+ Add folder…` opens the macOS chooser; a folder can also be dropped from Finder onto the tree.
- A folder inside one already added is not added again; adding the outer one takes in the inner one. No track is listed twice.
- Right click: Show in Finder; for an added folder also Locate… and Remove. Remove only takes it out of the app: files, ratings and mixes stay.
- With no folders the list says "Drop your music folder here" with a button, not "The library is empty".

## Changes on disk
- New, renamed and deleted files show up by themselves.
- A disk that is not connected: its folder and tracks stay, dim and not playable, from the last list read. They come back when it is connected.
- Locate… points to where a folder has moved; ratings, hidden tracks, grids, mixes and their undo steps follow.

## Traktor
Found by itself, as now. A line under the tree says whether it was found; pressing it chooses another `collection.nml` or turns it off. Each program is a module of its own behind one interface, so others can be added.

## Kept in
`settings.json`: `{ "folders": ["~/Music/MusicLibrary"], "traktor": "auto" }`, where `traktor` is `auto`, `off` or a path. An existing user's folder is carried over; no personal path stays in the code.

## Tests
Silent, on made-up folders: two sources, nested ones, a missing disk, Locate with a mix and its undo steps, files appearing and vanishing, carrying over the old setting, the tree's numbers and choices, the first run.
