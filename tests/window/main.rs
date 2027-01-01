//! Drives the whole window with the author's own library, or else a made-up one, without a screen and without a sound.
//! It has a `main` of its own, for macOS wants the text system made on the main thread. Every scenario runs in a process
//! of its own, several at once. `cargo test --test window -- zoom` runs one of them.
mod changes;
mod demo;
mod desk;
mod editing;
mod files;
mod folders;
mod listing;
mod loops;
mod music;
mod playing;

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;

type Scenario = (&'static str, fn());
const ALL: &[&[Scenario]] = &[editing::ALL, changes::ALL, loops::ALL, listing::ALL, files::ALL, folders::ALL, playing::ALL];
/// Has the scenarios run with the made-up library also where the real one is
const MADE_UP: &str = "MIXPLANNER_MADE_UP";

fn main() {
    let wanted = std::env::args().skip(1).find(|a| !a.starts_with('-'));
    let mut all: Vec<Scenario> = ALL.iter().flat_map(|s| s.iter().copied()).collect();
    if wanted.as_deref() == Some("demo") {
        return demo::film();
    }
    if wanted.as_deref() == Some("store") {
        return demo::store();
    }
    let own = PathBuf::from(std::env::var_os("HOME").unwrap());
    let made_up = (std::env::var_os(MADE_UP).is_some() || !music::is_here(&own)).then(music::make);
    if let Some(one) = &wanted {
        all.retain(|(name, _)| name == one);
        assert!(!all.is_empty(), "no scenario “{one}”");
        if made_up.is_none() {
            return all[0].1();
        }
    }
    let home = made_up.as_ref().map_or(&own, |h| &h.0);
    println!("with the music in {}", home.display());
    let at_once = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 5));
    let (next, failed) = (Mutex::new(all.into_iter()), Mutex::new(Vec::new()));
    let me = std::env::current_exe().unwrap();
    std::thread::scope(|s| {
        for _ in 0..at_once {
            s.spawn(|| loop {
                let Some((name, _)) = next.lock().unwrap().next() else { return };
                let began = std::time::Instant::now();
                let out = Command::new(&me).arg(name).env("HOME", home).env_remove(MADE_UP).stdin(Stdio::null()).output().unwrap();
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
