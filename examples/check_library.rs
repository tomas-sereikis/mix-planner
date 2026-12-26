//! Measures the beatgrid analysis against Traktor's grids on the real library (read-only).
//! cargo run --release --example check_library -- [tracks]
use mix_planner::music::{audio, beatgrid, library, traktor};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(90);
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let t0 = std::time::Instant::now();
    let all = library::read(&home.join("Music/MusicLibrary"), &traktor::find(&home).map(|c| traktor::read(&c).unwrap()).unwrap_or_default()).unwrap();
    println!(
        "{} tracks in {:.1}s, no bpm {}, no key {}, no grid {}",
        all.len(),
        t0.elapsed().as_secs_f32(),
        all.iter().filter(|t| t.bpm.is_none()).count(),
        all.iter().filter(|t| t.key.is_empty()).count(),
        all.iter().filter(|t| t.grid.is_none()).count()
    );
    for ext in ["flac", "mp3", "wav"] {
        let pool: Vec<_> = all.iter().filter(|t| t.grid.is_some() && t.bpm.is_some_and(|b| b > 118.0) && t.file.ends_with(ext)).collect();
        let step = (pool.len() / (n / 3).max(1)).max(1);
        let r: Vec<_> = pool
            .into_par_iter()
            .step_by(step)
            .filter_map(|t| {
                let x = audio::decode(Path::new(&t.file)).map_err(|e| println!("  {e}")).ok()?.mono(beatgrid::SR);
                let (bpm, grid) = (t.bpm?, t.grid?);
                let own = beatgrid::analyse(&x, bpm.round(), None, true);
                let known = beatgrid::analyse(&x, bpm, Some(grid), ext != "mp3");
                let beat = 60.0 / bpm;
                let d = own.start - grid;
                let off = (d + beat / 2.0).rem_euclid(beat) - beat / 2.0;
                let down = ((d - off) / beat).round() as i64 % 4 == 0;
                Some((off * 1000.0, down, (own.bpm - bpm).abs() < 0.02, known.confidence))
            })
            .collect();
        let near = |v: &(f64, bool, bool, f64)| v.0.abs() < 15.0;
        let mut off: Vec<f64> = r.iter().filter(|v| v.0.abs() < 60.0).map(|v| v.0).collect();
        off.sort_by(f64::total_cmp);
        let mut conf: Vec<f64> = r.iter().map(|v| v.3).collect();
        conf.sort_by(f64::total_cmp);
        if r.is_empty() {
            continue;
        }
        println!(
            "{ext}: {} tracks, bpm ok {}, beat ok {}, bar ok {}, median offset {:.1} ms, median confidence {:.2}",
            r.len(),
            r.iter().filter(|v| v.2).count(),
            r.iter().filter(|v| near(v)).count(),
            r.iter().filter(|v| near(v) && v.1).count(),
            off.get(off.len() / 2).unwrap_or(&f64::NAN),
            conf[conf.len() / 2]
        );
    }
    println!("{:.0}s", t0.elapsed().as_secs_f32());
}
