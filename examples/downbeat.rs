//! How often the analysis alone finds Traktor's "one", and how often drops start on it (read-only).
use mix_planner::music::{audio, beatgrid, library, traktor};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
fn main() {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let all = library::read(&home.join("Music/MusicLibrary"), &traktor::find(&home).map(|c| traktor::read(&c).unwrap()).unwrap_or_default()).unwrap();
    let pool: Vec<_> = all.iter().filter(|t| !t.file.contains("/OldLibrary/") && !t.file.ends_with("mp3") && t.bpm.is_some_and(|b| b > 118.0)).collect();
    // (has grid, beat agrees, one agrees, drops on the one, drops elsewhere, drops on a 32 line)
    let r: Vec<_> = pool
        .par_iter()
        .filter_map(|t| {
            let x = audio::decode(Path::new(&t.file)).ok()?.mono(beatgrid::SR);
            let g = beatgrid::analyse(&x, t.bpm?, None, true);
            let beat = 60.0 / g.bpm;
            let grid = t.grid.filter(|g| *g > 0.02);
            let d = grid.map_or(0.0, |k| g.start - k);
            let off = (d + beat / 2.0).rem_euclid(beat) - beat / 2.0;
            let one = ((d - off) / beat).round() as i64 % 4 == 0;
            let ds = beatgrid::drops(&x, g.bpm, g.start);
            let on = ds.iter().filter(|v| v.0 % 4 == 0).count();
            let line = ds
                .iter()
                .filter(|v| {
                    let s = g.start + v.0 as f64 * beat;
                    g.phrases.iter().any(|p| (p - s).abs() < beat / 2.0)
                })
                .count();
            Some((grid.is_some(), off.abs() < 0.02, one, on, ds.len() - on, line))
        })
        .collect();
    let g: Vec<_> = r.iter().filter(|v| v.0).collect();
    println!(
        "Traktor grid: {} tracks, beat agrees {}, of those the one agrees {}",
        g.len(),
        g.iter().filter(|v| v.1).count(),
        g.iter().filter(|v| v.1 && v.2).count()
    );
    let on: usize = r.iter().map(|v| v.3).sum();
    println!(
        "{} tracks: drops on the one {on}, elsewhere {}, on a 32 line {}",
        r.len(),
        r.iter().map(|v| v.4).sum::<usize>(),
        r.iter().map(|v| v.5).sum::<usize>()
    );
    println!("tracks with most drops off the one: {}", r.iter().filter(|v| v.4 > v.3).count());
}
