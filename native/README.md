# Mix Planner GPUI: a trial

The timeline of Mix Planner drawn by [GPUI](https://gpui.rs), without a web view. The sound, the library and the analysis
are those of `src-tauri`; only what the TypeScript side does was written anew. There is no track list yet.

- `./bundle.sh` builds `target/release/Mix Planner GPUI.app`. The Metal compiler of Xcode is not needed.
- At its first start it copies the mixes into a folder of its own and works on the copies from then on.
- `cargo test` repeats random edits recorded from the TypeScript mix (`node native/tests/record.ts` records them anew) and
  drives the whole window without a screen; its pictures are in `target/pictures`.
