//! Does "similar sound" mean anything? Checks it on the real library (read-only).
//! cargo run --release --example similar -- /tmp/sounds.json
use mix_planner::music::{audio, beatgrid, library, sound, traktor};
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Places of the same recording and of another version, share of the artist and its chance, share of the folder and its chance
type Result = (Option<usize>, Option<usize>, Option<(f64, f64)>, f64, f64);

/// The first folder inside the library
fn style(t: &library::Track) -> &str {
    t.file.split("/MusicLibrary/").nth(1).and_then(|rest| rest.split('/').next()).unwrap_or_default()
}

fn main() {
    let cache = std::env::args().nth(1).expect("where to keep what was measured");
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let all = library::read(&home.join("Music/MusicLibrary"), &traktor::find(&home).map(|c| traktor::read(&c).unwrap()).unwrap_or_default()).unwrap();
    let known: HashMap<String, sound::Sound> = std::fs::read(&cache).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| {
        let began = std::time::Instant::now();
        let pool = rayon::ThreadPoolBuilder::new().num_threads(8).build().unwrap();
        let m: HashMap<_, _> = pool.install(|| {
            all.par_iter()
                .filter_map(|t| {
                    let x = audio::decode(Path::new(&t.file)).ok()?.mono(beatgrid::SR);
                    let g = beatgrid::analyse(&x, t.bpm?, t.grid, beatgrid::trusted(&t.file));
                    Some((t.file.clone(), sound::listen(&x, g.bpm, g.start)?))
                })
                .collect()
        });
        println!("measured {} in {:.0} s", m.len(), began.elapsed().as_secs_f32());
        std::fs::write(&cache, serde_json::to_vec(&m).unwrap()).unwrap();
        m
    });
    let tracks: Vec<_> = all.iter().filter_map(|t| Some((t, known.get(&t.file)?))).collect();
    let usual = sound::usual_distances(&tracks.iter().map(|t| t.1).collect::<Vec<_>>());
    println!("{} tracks, usual distances {usual:.3?}", tracks.len());
    let core = |s: &str| s.split(['(', '[']).next().unwrap().to_lowercase().split(" - ").last().unwrap().trim().to_string();
    let artist = |s: &str| s.split([',', '&']).next().unwrap().trim().to_lowercase();
    let near = |a: &sound::Sound, b: &sound::Sound, w: [f32; 4]| -> f32 { a.distances(b).iter().zip(usual).zip(w).map(|((d, u), w)| d / u * w).sum() };
    for (name, w) in [("all", [1.0; 4]), ("kick", [1., 0., 0., 0.]), ("bass", [0., 1., 0., 0.]), ("groove", [0., 0., 1., 0.]), ("colour", [0., 0., 0., 1.])] {
        let r: Vec<_> = tracks
            .par_iter()
            .map(|(t, s)| {
                let mut o: Vec<_> = tracks.iter().filter(|o| o.0.file != t.file).map(|o| (near(s, o.1, w), o.0)).collect();
                o.sort_by(|a, b| a.0.total_cmp(&b.0));
                let rank = |f: &dyn Fn(&library::Track) -> bool| o.iter().position(|x| f(x.1));
                let same = rank(&|x| x.title.to_lowercase() == t.title.to_lowercase() && artist(&x.artist) == artist(&t.artist) && (x.len - t.len).abs() < 1.0);
                let version = rank(&|x| core(&x.title) == core(&t.title) && artist(&x.artist) == artist(&t.artist) && (x.len - t.len).abs() > 5.0);
                let top = |f: &dyn Fn(&library::Track) -> bool, n: usize| o[..n].iter().filter(|x| f(x.1)).count() as f64 / n as f64;
                let a = artist(&t.artist);
                let has = !a.is_empty() && o.iter().filter(|x| artist(&x.1.artist) == a).count() >= 5;
                let chance = o.iter().filter(|x| artist(&x.1.artist) == a).count() as f64 / o.len() as f64;
                (
                    same,
                    version,
                    has.then(|| (top(&|x| artist(&x.artist) == a, 10), chance)),
                    top(&|x| style(x) == style(t), 10),
                    o.iter().filter(|x| style(x.1) == style(t)).count() as f64 / o.len() as f64,
                )
            })
            .collect();
        let ranks = |f: &dyn Fn(&Result) -> Option<usize>| {
            let mut v: Vec<_> = r.iter().filter_map(f).collect();
            v.sort_unstable();
            format!(
                "{} pairs: first {}, in 10 {}, median place {}",
                v.len(),
                v.iter().filter(|x| **x == 0).count(),
                v.iter().filter(|x| **x < 10).count(),
                v.get(v.len() / 2).map_or(0, |x| x + 1)
            )
        };
        let ar: Vec<_> = r.iter().filter_map(|x| x.2).collect();
        let avg = |v: Vec<f64>| 100.0 * v.iter().sum::<f64>() / v.len() as f64;
        println!(
            "{name:7} same recording {} | other version {}\n        same artist in the nearest 10: {:.1}% (chance {:.1}%), same folder {:.0}% (chance {:.0}%)",
            ranks(&|x| x.0),
            ranks(&|x| x.1),
            avg(ar.iter().map(|x| x.0).collect()),
            avg(ar.iter().map(|x| x.1).collect()),
            avg(r.iter().map(|x| x.3).collect()),
            avg(r.iter().map(|x| x.4).collect())
        );
    }
    let same_key = |w: [f32; 4]| -> f64 {
        let of: Vec<_> = tracks.iter().filter(|t| !t.0.key.is_empty()).collect();
        of.par_iter()
            .map(|(t, s)| {
                let mut o: Vec<_> = of.iter().filter(|o| o.0.file != t.file).map(|o| (near(s, o.1, w), &o.0.key)).collect();
                o.sort_by(|a, b| a.0.total_cmp(&b.0));
                let share = |n: usize| o[..n].iter().filter(|x| *x.1 == t.key).count() as f64 / n as f64;
                share(20) / share(o.len()).max(1e-3)
            })
            .sum::<f64>()
            / of.len() as f64
    };
    println!("same key in the nearest 20, times chance: {:.2}, by kick alone {:.2}", same_key([1.0; 4]), same_key([1., 0., 0., 0.]));
    for name in ["Space 92 Remix", "Rave Angel", "Obey The Code"] {
        let Some((t, s)) = tracks.iter().find(|t| t.0.title.contains(name)) else { continue };
        let mut o: Vec<_> = tracks.iter().filter(|o| o.0.file != t.file).map(|o| (near(s, o.1, [1.0; 4]) / 4.0, o.0)).collect();
        o.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("like {} - {}:", t.artist, t.title);
        o[..8].iter().for_each(|(d, x)| println!("   {d:.2} {} - {} [{}] {:.0}", x.artist, x.title, style(x), x.bpm.unwrap()));
    }
}
