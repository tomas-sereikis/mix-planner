# Mix Planner

A macOS app for putting a DJ mix together before the set: it reads the Traktor collection, offers what fits next by key and
tempo, and lays tracks on a timeline in sync, with the 32-beat phrases marked and the bass swapped where you want it.

It only reads the music and Traktor's collection; it never writes to them.

## Use

- **Find:** the list shows what fits after the last track. `P` or a click on the cover listens to a track without adding it, the arrow keys flip through.
- **Add:** drag a track onto the timeline, between any two others, or press `Enter`.
- **Arrange:** drag a track to change the overlap, its edges to cut its start or end, the white line to move the bass swap. All of it snaps to 4 beats, with `Shift` to the 32s.
- **Cut:** `I` makes the track under the playhead start there, `O` makes it end there; the 32s of the transition stay together.
- **Listen:** double click anywhere on the timeline, or `Space`. `FOLLOW` (`F`) keeps the playhead in view. Tracks play at the master tempo in their own key (key lock).
- **32 grid:** worked out from the whole track. `32?` in yellow means the analysis is unsure: `◀ ▶` moves it by a bar, with `Shift` by a beat, and the correction is kept.
- Mixes save themselves. `⌘Z` undoes.

## Develop

Needs Rust, Node 22+ and pnpm.

```sh
pnpm install
pnpm app          # run with live code
pnpm build        # src-tauri/target/release/bundle/macos/Mix Planner.app
pnpm check        # linters and tests; also runs before every commit
pnpm qa           # drives the real UI in WebKit against ~/Music/MusicLibrary
```

| Where                             | What                                                        |
| --------------------------------- | ----------------------------------------------------------- |
| `src-tauri/src/beatgrid.rs`       | tempo, beat, downbeat and 32-beat phrases from the audio    |
| `src-tauri/src/library.rs`        | Traktor's collection and file tags                          |
| `src-tauri/src/api.rs`            | every request the UI makes                                  |
| `ui/model.js`                     | the mix itself: positions, snapping, EQ; no screen or sound |
| `ui/player.js`                    | playback                                                    |
| `ui/timeline.js`, `ui/browser.js` | the two halves of the window                                |

`cargo run --example downbeat` (in `src-tauri`) measures the analysis against Traktor's own grids. No source file may pass 600 lines. `cargo run --release --example keylock` measures the key lock.

Mixes are in `~/Library/Application Support/com.tomassereikis.mixplanner`. Another music folder: `{"music": "/path"}` in `settings.json` there.
