//! Prints the analysis of one library track: cargo run --example one -- "part of the file name"
use mix_planner::music::{audio, beatgrid, library, traktor};
use std::path::{Path, PathBuf};
fn main() {
    let name = std::env::args().nth(1).expect("part of a file name").to_lowercase();
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let all = library::read(&home.join("Music/MusicLibrary"), &traktor::find(&home).map(|c| traktor::read(&c).unwrap()).unwrap_or_default()).unwrap();
    for t in all.iter().filter(|t| t.file.to_lowercase().contains(&name)) {
        let x = audio::decode(Path::new(&t.file)).unwrap().mono(beatgrid::SR);
        println!("{} bpm {:?} Traktor grid {:?}", t.file, t.bpm, t.grid);
        for g in [None, t.grid] {
            let r = beatgrid::analyse(&x, t.bpm.unwrap_or(128.0), g, true);
            let d: Vec<_> = beatgrid::drops(&x, r.bpm, r.start).iter().map(|d| (d.0 / 4, d.0 % 4)).collect();
            println!("  bpm {} start {:.3} first 32 {:.3} confidence {:.2} drops (bar, beat) {d:?}", r.bpm, r.start, r.phrases[0], r.confidence);
        }
    }
}
