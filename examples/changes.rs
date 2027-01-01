//! Lists the tracks of the real library that change their tempo (read-only).
//! cargo run --release --example changes -- [of so many parts] [this one] [words of a file]
use mix_planner::music::{audio, beatgrid, changes, library, traktor};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
fn main() {
    let arg = |n: usize| std::env::args().nth(n);
    let (of, this): (usize, usize) = (arg(1).and_then(|a| a.parse().ok()).unwrap_or(1), arg(2).and_then(|a| a.parse().ok()).unwrap_or(0));
    let words = arg(3);
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let known = traktor::find(&home).map(|c| traktor::read(&c).unwrap()).unwrap_or_default();
    let all = library::read(&home.join("Music/MusicLibrary"), &known).unwrap();
    let wanted: Vec<_> = all.iter().enumerate().filter(|(i, t)| words.as_ref().map_or(i % of == this, |w| t.file.contains(w))).collect();
    let began = std::time::Instant::now();
    let found: Vec<String> = wanted
        .par_iter()
        .filter_map(|(_, t)| {
            let x = audio::decode(Path::new(&t.file)).ok()?.mono(beatgrid::SR);
            let found = changes::find(&x, t.bpm.zip(t.grid));
            let told: Vec<String> = found.0.iter().map(|c| format!("{} → {} at {:.2}-{:.2} s, {} beats", c.before, c.after, c.from, c.to, c.beats)).collect();
            (!found.0.is_empty()).then(|| {
                format!(
                    "{:<62} Traktor {:.1}: {}",
                    t.file.rsplit('/').next().unwrap().chars().take(60).collect::<String>(),
                    t.bpm.unwrap_or(0.0),
                    told.join(", ")
                )
            })
        })
        .collect();
    println!("{} of {} change, {:.0} s\n{}", found.len(), wanted.len(), began.elapsed().as_secs_f64(), found.join("\n"));
}
