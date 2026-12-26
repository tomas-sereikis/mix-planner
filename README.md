# Mix Planner

A macOS app for putting a DJ mix together before the set: it reads your music folders, offers what fits next by key and
tempo, and lays tracks on a timeline in sync, with the 32-beat phrases marked and the bass swapped where you want it.

It only reads the music and Traktor's collection; it never writes to them. Traktor is not needed: BPM and key come from the files' tags, or are worked out from the sound.

## Use

- **Folders:** `ADD`, or drop a folder from Finder: any number of them, shown as a tree with everything inside. Press one to see only its tracks, with `⌘` several; the first number is how many fit the filters now. New and deleted files show up by themselves. The samples and backups inside Ableton projects are left out. The tracks of a disk that is not connected stay in the list, dim. Right mouse button: show in Finder, locate a folder that was moved (mixes, ratings and tags follow), remove.
- **Tags:** right mouse button on a folder, `Tag…`: a tag such as Energy holds for every track inside, also for those that come later. `TAGS` among the filters shows the tracks of all folders with it.
- **Traktor:** beat grids, ratings and plays are taken from its newest collection; the line under the folders chooses another one or none.
- **Find:** the list shows what goes after the track at the playhead (or after the last one, `GOES AFTER`): by key, and around the master tempo of that place. `P` or a click on the cover listens to a track without adding it, a click on its waveform plays from there, the arrow keys flip through. A key you choose yourself, there or by pressing it in the list, stays until `GOES AFTER` is set back. `EXACT` shows only the chosen key, `MATCHING` also those that go with it; `SMOOTH`, `ENERGY ↑`, `ENERGY ↓` and `MOOD` one kind of change each.
- **Maybe:** `⚑` or `N` marks a track as a candidate for this mix; `⚑ MAYBE` shows only those. Each mix has its own.
- **Right mouse button** on a track: everything that can be done with it.
- **Sounds alike:** `S`, or `≈` on a track in the mix, lists the tracks nearest to it in kick, bass, groove and colour, in every key (the colour of the key still shows what fits; choosing a key narrows the list) and within the other filters. The first time the whole library is measured, a few minutes in the background.
- **Tracks Traktor has not analysed** get their BPM and key from this app, in the background when the library is read.
- **Rate and hide:** press the stars to rate; `×` at the end of a row never shows that track again (`HIDDEN` brings it back). Both are kept by this app, Traktor's collection is not changed.
- **Add:** drag a track onto the timeline, between any two others, or press `Enter`.
- **Arrange:** drag a track to change the overlap (far to the left it cuts the end of the one before), its edges to cut its start or end, the white line to move the bass swap, the dots to set how loud a track starts, how loud it is before the drop, and how loud the other goes on after it and ends. `VOLUME`, `LOW`, `MID` and `HIGH` at the top choose which of them the dots change. All of it snaps to 4 beats, with `Shift` to the 32s.
- **Cut:** `I` makes the track under the playhead start there, `O` makes it end there; the 32s of the transition stay together.
- **Tempo:** `TEMPO LINE` beside the master tempo shows the line of the master tempo: press it to add a point, drag the point, double click removes it. The master field then shows the tempo at the playhead. Both tracks stay on the beat while it changes.
- **Listen:** double click anywhere on the timeline, or `Space`. `FOLLOW` (`F`) runs the view along with the playhead, which stays in the middle; scrolling pauses it until you press it again or play from somewhere. Tracks play at the master tempo in their own key (key lock).
- **32 grid:** worked out from the whole track. `32?` in yellow means the analysis is unsure: `◀ ▶` moves it by a bar, with `Shift` by a beat, and the correction is kept.
- **Save:** `SAVE` or `⌘S` asks for a name; after that the mix saves itself. `MIXES` opens the others. `↶` `↷` (`⌘Z`, `⌘⇧Z`) undo and redo the last 200 steps, also after the app was closed: they are kept with the mix. A mix opens the way it was left: zoom, place, playhead and filters.

## Develop

Needs Rust alone. The window is drawn by [GPUI](https://gpui.rs), there is no web view.

```sh
git config core.hooksPath .githooks   # once: the checks run before every commit
cargo run                             # MIXPLANNER_DATA=/some/folder leaves your own mixes alone
./bundle.sh                           # target/release/Mix Planner.app
./check.sh                            # format, Clippy, file sizes and all tests
```

`cargo test --test window` drives the whole window with tracks of `~/Music/MusicLibrary`, without a screen or a sound; `-- zoom` runs one scenario. Its pictures are in `target/pictures`.

| Where                   | What                                                                                      |
| ----------------------- | ----------------------------------------------------------------------------------------- |
| `src/model/`            | the mix itself: positions, snapping to the 32s, EQ, search, file formats                  |
| `src/planner/`          | the open mix, the list and everything that can be done to them; saving and undo           |
| `src/timeline/`         | the timeline: painting, what is under the pointer, dragging                               |
| `src/list/`             | the filters, the folder tree and the track list                                                        |
| `src/bar.rs`            | the bar at the top                                                                        |
| `src/screen.rs`         | the window: puts the parts together, keys                                                 |
| `src/ui/`               | buttons, menus, text fields, colours                                                      |
| `src/play/`             | everything that is heard: loading, key lock, EQ, mixing, limiter, sound card              |
| `src/music/`            | the files, Traktor's collection, tempo, key, 32-beat phrases, what sounds alike         |
| `src/backend/`          | settings, the library, and what is worked out once and kept                                |

`cargo run --release --example downbeat` measures the analysis against Traktor's own grids, `keylock` the key lock, `check_unknown` the tempo and key found from the sound alone. No source file may pass 600 lines.

Mixes are in `~/Library/Application Support/com.tomassereikis.mixplanner`. Music folders, their tags and the choice of Traktor are in `settings.json` there.
