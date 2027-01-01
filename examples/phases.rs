//! Compares where the beat is found from the sound alone with Traktor's grids on the real library (read-only).
//! cargo run --release --example phases -- [every nth track] [words of one file]
use mix_planner::music::{audio, beatgrid, library, traktor};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
fn main() {
    let nth: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(8);
    let words = std::env::args().nth(2);
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let known = traktor::read(&traktor::find(&home).unwrap()).unwrap();
    let all = library::read(&home.join("Music/MusicLibrary"), &known).unwrap();
    let pool: Vec<_> =
        all.iter().filter(|t| t.bpm.is_some_and(|b| b > 118.0) && t.grid.is_some() && words.as_ref().is_none_or(|w| t.file.contains(w))).collect();
    let mut r: Vec<_> = pool
        .into_par_iter()
        .step_by(if words.is_some() { 1 } else { nth })
        .filter_map(|t| {
            let x = audio::decode(Path::new(&t.file)).ok()?.mono(beatgrid::SR);
            let g = beatgrid::analyse(&x, t.bpm?, None, true);
            let beat = 60.0 / g.bpm;
            let off = ((g.start - t.grid? + beat / 2.0).rem_euclid(beat) - beat / 2.0) / beat;
            Some((off, g.bpm, t.bpm?, t.file.rsplit('/').next()?.to_string()))
        })
        .collect();
    r.sort_by(|a, b| a.0.total_cmp(&b.0));
    let same = |r: &&(f64, f64, f64, String)| (r.1 - r.2).abs() < 0.03;
    println!("{} tracks, tempo the same {}", r.len(), r.iter().filter(same).count());
    for (name, lo, hi) in [("on the beat", 0.0, 0.12), ("between", 0.12, 0.38), ("half a beat off", 0.38, 0.51)] {
        println!("{name}: {}", r.iter().filter(same).filter(|r| (lo..hi).contains(&r.0.abs())).count());
    }
    for r in r.iter().filter(same).filter(|r| r.0.abs() >= 0.12 || words.is_some()) {
        println!("{:+.3} {:.2} {}", r.0, r.1, r.3.chars().take(70).collect::<String>());
    }
}
