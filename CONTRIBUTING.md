# Contributing

Bug reports, ideas and code are welcome.

- **Something is wrong, or missing:** open an issue. For a bug, say what you did, what happened and what you expected, with your macOS version. Leave out music files and your collection.
- **Code:** for anything bigger than a small fix, open an issue first, so we agree on it before you spend an evening. Then send a pull request against `main`.

## Before a pull request

```sh
git config core.hooksPath .githooks   # once: the checks run before every commit
./check.sh                            # format, Clippy, file sizes and all tests
```

- Rust only, no `unsafe`, no file above 600 lines.
- Every frame counts: the window has to stay smooth and the sound must never break up.
- The app only reads music files and the collections of DJ software.
- Tests make no sound. The window tests need music in `~/Music/MusicLibrary` and are skipped without it; most of them look for tracks of the author, so say in the pull request if you could not run them.

Good places to start: another DJ program next to `src/music/traktor.rs`, another format in `src/export.rs`.

## License of what you send

The project is under the [MIT license with the Commons Clause](LICENSE): free to use, change and share, not to sell. By sending a contribution you say that it is yours to give, and you allow Tomas Sereikis to use it, change it and publish it under this license or any other, also in a paid version. You keep your copyright.
