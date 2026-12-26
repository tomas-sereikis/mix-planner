//! Drives the whole window with tracks of the user's own library, without a screen and without a sound.
//! It has a `main` of its own, for macOS wants the text system made on the main thread. Every scenario runs in a process
//! of its own, several at once. `cargo test --test window -- zoom` runs one of them.
mod demo;
mod desk;
mod editing;
mod files;
mod folders;
mod listing;
mod playing;

use std::process::{Command, Stdio};
use std::sync::Mutex;

type Scenario = (&'static str, fn());
const ALL: &[&[Scenario]] = &[editing::ALL, listing::ALL, files::ALL, folders::ALL, playing::ALL];
const AT_ONCE: usize = 5;

fn main() {
    let wanted = std::env::args().skip(1).find(|a| !a.starts_with('-'));
    let all: Vec<Scenario> = ALL.iter().flat_map(|s| s.iter().copied()).collect();
    if wanted.as_deref() == Some("demo") {
        return demo::film();
    }
    if let Some(one) = &wanted {
        let (_, run) = all.iter().find(|(name, _)| name == one).unwrap_or_else(|| panic!("no scenario “{one}”"));
        return run();
    }
    let music = std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join("Music/MusicLibrary");
    if !music.exists() {
        return println!("skipped: there is no music library here");
    }
    let (next, failed) = (Mutex::new(all.into_iter()), Mutex::new(Vec::new()));
    let me = std::env::current_exe().unwrap();
    std::thread::scope(|s| {
        for _ in 0..AT_ONCE {
            s.spawn(|| loop {
                let Some((name, _)) = next.lock().unwrap().next() else { return };
                let began = std::time::Instant::now();
                let out = Command::new(&me).arg(name).stdin(Stdio::null()).output().unwrap();
                let took = began.elapsed().as_secs_f64();
                println!("{} {name} ({took:.1} s) {}", if out.status.success() { "ok    " } else { "FAILED" }, String::from_utf8_lossy(&out.stdout).trim());
                if !out.status.success() {
                    println!("{}", String::from_utf8_lossy(&out.stderr));
                    failed.lock().unwrap().push(name);
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{failed:?}");
}
