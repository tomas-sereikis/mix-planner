//! Compares the tempo and key found from the sound alone with Traktor's on the real library (read-only).
//! cargo run --release --example check_unknown -- [every nth track] [file for the notes heard, to learn key::SCALES from]
use mix_planner::music::{audio, beatgrid, key, library, traktor, unknown::Found};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

fn main() {
    let nth: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(4);
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let all = library::read(&home.join("Music/MusicLibrary"), &traktor::find(&home).map(|c| traktor::read(&c).unwrap()).unwrap_or_default()).unwrap();
    let pool: Vec<_> = all.iter().filter(|t| t.bpm.is_some() && t.grid.is_some() && !t.key.is_empty()).collect();
    let began = std::time::Instant::now();
    let r: Vec<_> = pool
        .into_par_iter()
        .step_by(nth)
        .filter_map(|t| {
            let x = audio::decode(Path::new(&t.file)).ok()?.mono(beatgrid::SR);
            Some((t, Found::listen(&x), key::pitches(&x)))
        })
        .collect();
    let off = |r: &(&library::Track, Found, _)| (r.1.bpm.unwrap_or(0.0) - r.0.bpm.unwrap()).abs();
    println!(
        "{} tracks in {:.0} s: tempo right {}, exactly {}, key as in Traktor {}",
        r.len(),
        began.elapsed().as_secs_f32(),
        r.iter().filter(|r| off(r) < 1.0).count(),
        r.iter().filter(|r| off(r) < 0.03).count(),
        r.iter().filter(|r| r.0.key == r.1.key).count()
    );
    for r in r.iter().filter(|r| off(r) >= 0.03) {
        println!("  {:.3}, Traktor {:.3}: {}", r.1.bpm.unwrap_or(0.0), r.0.bpm.unwrap(), r.0.file.rsplit('/').next().unwrap());
    }
    if let Some(file) = std::env::args().nth(2) {
        let notes: Vec<_> = r.iter().map(|r| serde_json::json!({"key": r.0.key, "notes": r.2.map(|p| p.to_vec())})).collect();
        std::fs::write(file, serde_json::to_vec(&notes).unwrap()).unwrap();
    }
}
