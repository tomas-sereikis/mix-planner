# Mix Planner

[![Version](https://img.shields.io/github/v/release/tomas-sereikis/mix-planner?label=version&color=5b94ff)](https://github.com/tomas-sereikis/mix-planner/releases) [![Check](https://github.com/tomas-sereikis/mix-planner/actions/workflows/check.yml/badge.svg)](https://github.com/tomas-sereikis/mix-planner/actions/workflows/check.yml)

**Put a DJ mix together in minutes, and hear it before you play it.**

A free macOS app. Drop in your music folder, get offered what fits next, lay the tracks on a timeline already on the beat, press play.

![A mix put together: three tracks dragged onto the timeline, a transition made longer, its bass and volumes moved, then played](site/demo.gif)

**[Download for macOS](https://github.com/tomas-sereikis/mix-planner/releases/latest/download/Mix-Planner.zip)** · [Website](https://tomas-sereikis.github.io/mix-planner/) · [Guide](docs/guide.md)

## Why

Finding out whether two tracks work together should not need the decks, a free evening and a full recording. Mix Planner is for the part before the set: try an order, hear every transition, change it, hear it again. Everything in it is made for speed, from the search to the sound that starts the moment you press play.

It is free, works without an account, and never changes your music files or Traktor's collection.

## Install

1. [Download the app](https://github.com/tomas-sereikis/mix-planner/releases/latest/download/Mix-Planner.zip), open the zip and move **Mix Planner** to Applications.
2. Open it. Apple has checked it, so macOS only asks whether you want to open an app from the internet.

Runs on macOS 12 and later, on Apple silicon and Intel.

## A mix in five steps

1. **Add your music.** Press `ADD` or drop a folder from Finder. BPM and key come from Traktor if you use it, from the tags Mixed In Key and similar tools write (Camelot, Open Key or musical names), or else from the sound itself.
2. **Pick what goes next.** The list already shows what fits the last track by key and tempo. `P` listens to a track, `S` finds what sounds like it.
3. **Drop it on the timeline.** `Enter` or drag. Beats and 32-beat phrases line up by themselves.
4. **Shape the transition.** Drag the track to overlap more or less, the white line to swap the bass, the dots for volume and EQ.
5. **Listen.** `Space`, or `PREVIEW` for the transition alone. Edit while it plays.

## Take it to the decks

`EXPORT` (`⌘E`) writes the whole mix as an MP3 into a folder you choose, and playlists for DJ software if you want them. Tick `Auto` and the files stay up to date by themselves:

| For | File | What is in it |
| --- | --- | --- |
| listening, sending, uploading | `.mp3` | the mix as it sounds, 320 kbit/s |
| rekordbox | `.xml` | tracks, beat grids, and memory cues where each track goes in, swaps the bass and goes out |
| Serato | `.crate` | tracks |
| Traktor and nearly everything else | `.m3u8` | tracks |

How to import each is in the [guide](docs/guide.md#export).

## Keys

| Key | | Key | |
| --- | --- | --- | --- |
| `Space` | play, stop | `↑` `↓` | step through the tracks |
| `Enter` | add the track to the mix | `P` | listen to the track |
| `I` `O` | cut the start, the end at the playhead | `S` | what sounds alike |
| `L` `X` | drag over bars to loop them, to cut them out | `N` | maybe for this mix |
| `B` | set the beats by a kick | `⌘E` | export |
| `F` | follow the playhead | `⌫` | remove the loop |
| `+` `-` | zoom | `←` `→` | the key beside |
| `⌘F` | search | `M` | exact or matching keys |
| `⌘Z` `⌘⇧Z` | undo, redo | `⌘S` | save |

Everything else is in the [guide](docs/guide.md).

## Develop

Needs Rust alone. The window is drawn by [GPUI](https://gpui.rs), there is no web view.

```sh
git config core.hooksPath .githooks   # once: the checks run before every commit
cargo run                             # MIXPLANNER_DATA=/some/folder leaves your own mixes alone
./bundle.sh                           # target/release/Mix Planner.app
./check.sh                            # format, Clippy, file sizes and all tests
```

`cargo test --test window` drives the whole window with a made-up music library, without a screen or a sound; `-- zoom` runs one scenario. Its pictures are in `target/pictures`. `demo/film.sh` makes the film above, with music made up by `demo/music.py`.

A new version: *Actions → Release → Run workflow* on GitHub, and choose which part of the number goes up. It runs the checks, builds the app for both kinds of Mac and puts it on the [releases page](https://github.com/tomas-sereikis/mix-planner/releases). `./release.sh patch` does the same from a Mac that has the signing keys, and installs it there. `./store.sh` sends the same version to the App Store, whose texts and pictures are made in `store/` and by `demo/store.sh`. Notes in `docs/releases/v1.0.0.md` are used if they are there, else the list of changes.

| Where                   | What                                                                                      |
| ----------------------- | ----------------------------------------------------------------------------------------- |
| `src/model/`            | the mix itself: positions, snapping to the 32s, EQ, search, file formats                  |
| `src/planner/`          | the open mix, the list and everything that can be done to them; saving and undo           |
| `src/timeline/`         | the timeline: painting, what is under the pointer, dragging                               |
| `src/list/`             | the filters, the folder tree and the track list                                                        |
| `src/export.rs`         | playlists for rekordbox, Serato and others                                                |
| `src/mp3.rs`            | the mix as an MP3, made with LAME (LGPL)                                                   |
| `src/bar.rs`            | the bar at the top                                                                        |
| `src/screen.rs`         | the window: puts the parts together, keys                                                 |
| `src/ui/`               | buttons, menus, text fields, colours                                                      |
| `src/play/`             | everything that is heard: loading, key lock, EQ, mixing, limiter, sound card              |
| `src/music/`            | the files, Traktor's collection, tempo, key, 32-beat phrases, what sounds alike         |
| `src/backend/`          | settings, the library, and what is worked out once and kept                                |

`cargo run --release --example downbeat` measures the analysis against Traktor's own grids, `keylock` the key lock, `check_unknown` the tempo and key found from the sound alone. No source file may pass 600 lines.

Mixes are in `~/Library/Application Support/com.tomassereikis.mixplanner`. Music folders, their tags, the choice of Traktor and of the export folder are in `settings.json` there.

## Contribute

Bug reports, ideas and pull requests are welcome: see [CONTRIBUTING](CONTRIBUTING.md).

## License

Free to use, also for paid gigs, and to change and share. Not to sell: [MIT with the Commons Clause](LICENSE).

Built on [GPUI](https://gpui.rs), [Symphonia](https://github.com/pdeljanov/Symphonia) and [Signalsmith Stretch](https://signalsmith-audio.co.uk/code/stretch/). Traktor, rekordbox, Serato and Mixed In Key are trademarks of their owners, who have nothing to do with this app.
