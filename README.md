# Mix Planner

A macOS app for putting a DJ mix together before the set: it reads the Traktor collection, offers what fits next by key and
tempo, and lays tracks on a timeline in sync, with the 32-beat phrases marked and the bass swapped where you want it.

It only reads the music and Traktor's collection; it never writes to them.

## Use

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

Needs Rust, Node 22+ and pnpm.

```sh
pnpm install
pnpm app          # run with live code
pnpm build        # src-tauri/target/release/bundle/macos/Mix Planner.app
pnpm check        # types, Biome, Clippy and all unit tests; also runs before every commit
pnpm e2e          # drives the real UI in WebKit against ~/Music/MusicLibrary
```

The UI is TypeScript, one class per file, built by Vite. Imports go by layer: `#domain/Mix`, `#ui/timeline/Timeline`.

| Where                       | What                                                                           |
| --------------------------- | ------------------------------------------------------------------------------ |
| `src/domain/`               | the mix itself: positions, snapping to the 32s, EQ, search; no screen or sound |
| `src/audio/`                | tells Rust what to play, and knows where it is                                 |
| `src/app/`                  | `App` owns every part and holds the commands; the open file, undo, keys        |
| `src/ui/`                   | what is on the screen: `timeline/`, `library/` and the top bar                 |
| `src/services/`             | requests to Rust, window preferences                                           |
| `src-tauri/src/play/`       | everything that is heard: loading, key lock, EQ, mixing, limiter, sound card   |
| `src-tauri/src/beatgrid.rs` | tempo, beat, downbeat and 32-beat phrases from the audio                       |
| `src-tauri/src/unknown.rs`  | tempo (`tempo.rs`) and key (`key.rs`) of tracks nobody analysed                |
| `src-tauri/src/library.rs`  | Traktor's collection and file tags                                             |
| `src-tauri/src/api.rs`      | every request the UI makes                                                     |
| `tests/unit`, `tests/e2e`   | Node's test runner; Playwright                                                 |

`cargo run --example downbeat` (in `src-tauri`) measures the analysis against Traktor's own grids. `cargo run --release --example keylock` measures the key lock, `check_unknown` the tempo and key found from the sound alone. No source file may pass 600 lines.

Mixes are in `~/Library/Application Support/com.tomassereikis.mixplanner`. Another music folder: `{"music": "/path"}` in `settings.json` there.
