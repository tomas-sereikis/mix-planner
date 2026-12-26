//! Measures the key lock on real tracks: kick timing, attack sharpness, pitch and speed.
//! cargo run --release --example keylock -- [rate] [anything: made-up sounds only]
use mix_planner::music::{audio, library, traktor};
use rayon::prelude::*;
use signalsmith_stretch::Stretch;
use std::path::{Path, PathBuf};

type Kind = (&'static str, fn(u32) -> Stretch);
const HOP: f64 = 0.0015;
fn env(d: &[f32], sr: f64, hop: f64) -> Vec<f32> {
    let n = (d.len() as f64 / 2.0 / (hop * sr)) as usize;
    (0..n)
        .map(|i| {
            let (a, b) = ((i as f64 * hop * sr) as usize, ((i + 1) as f64 * hop * sr) as usize);
            let e: f32 = d[a * 2..b * 2].iter().map(|v| v * v).sum::<f32>() / (b - a) as f32 / 2.0;
            (e.sqrt() + 0.003).ln()
        })
        .collect()
}
fn rises(e: &[f32]) -> Vec<f32> {
    (0..e.len()).map(|i| if i < 3 { 0.0 } else { (e[i] - e[i - 3]).max(0.0) }).collect()
}
fn pct(v: &mut [f32], p: f64) -> f32 {
    v.sort_by(f32::total_cmp);
    v[((v.len() - 1) as f64 * p) as usize]
}
fn main() {
    let rate: f64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(1.03);
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let all = library::read(&home.join("Music/MusicLibrary"), &traktor::find(&home).map(|c| traktor::read(&c).unwrap()).unwrap_or_default()).unwrap();
    let some: Vec<_> = all.iter().filter(|t| t.bpm.is_some()).step_by(all.len() / 6).take(6).collect();
    let made: Vec<Kind> = vec![
        ("default", |r| Stretch::preset_default(2, r)),
        ("120/40", |r| Stretch::new(2, r as usize * 120 / 1000, r as usize * 40 / 1000)),
        ("160/40", |r| Stretch::new(2, r as usize * 160 / 1000, r as usize * 40 / 1000)),
        ("200/40", |r| Stretch::new(2, r as usize * 200 / 1000, r as usize * 40 / 1000)),
        ("250/40", |r| Stretch::new(2, r as usize * 250 / 1000, r as usize * 40 / 1000)),
        ("250/50", |r| Stretch::new(2, r as usize * 250 / 1000, r as usize * 50 / 1000)),
        ("300/50", |r| Stretch::new(2, r as usize * 300 / 1000, r as usize * 50 / 1000)),
    ];
    kicks(&made, rate);
    tones(&made, rate);
    if std::env::args().nth(2).is_some() {
        return;
    }
    let lines: Vec<String> = some
        .par_iter()
        .map(|t| {
            let p = audio::decode(Path::new(&t.file)).unwrap();
            let sr = p.rate as f64;
            // two minutes from the middle
            let a = (p.data.len() / 4) * 2;
            let x = &p.data[a..(a + 240 * p.rate as usize).min(p.data.len())];
            let mut s = format!("{}\n", t.file.rsplit('/').next().unwrap());
            let ro = rises(&env(x, sr, HOP * rate));
            for (name, make) in &made {
                let n = (x.len() as f64 / 2.0 / rate).round() as usize;
                let mut y = vec![0f32; n * 2];
                let began = std::time::Instant::now();
                let ok = make(p.rate).exact(x, &mut y);
                let took = began.elapsed().as_secs_f64();
                let ry = rises(&env(&y, sr, HOP));
                let w = 4000;
                let mut offs: Vec<f32> = (0..ry.len().min(ro.len()) / w)
                    .map(|k| {
                        let best = (-30i64..=30).max_by(|a, b| {
                            let c = |l: i64| (k * w + 40..(k + 1) * w - 40).map(|i| ro[i] * ry[(i as i64 + l) as usize]).sum::<f32>();
                            c(*a).total_cmp(&c(*b))
                        });
                        best.unwrap() as f32 * HOP as f32 * 1000.0
                    })
                    .collect();
                let (lo, mid, hi) = (pct(&mut offs, 0.0), pct(&mut offs, 0.5), pct(&mut offs, 1.0));
                let sharp = pct(&mut { ry }, 0.99) / pct(&mut ro.to_vec(), 0.99);
                s += &format!("  {name:8} ok {ok} {took:.2}s for {:.0}s  offset ms {lo:.1}/{mid:.1}/{hi:.1}  sharpness {sharp:.2}\n", n as f64 / sr);
            }
            s
        })
        .collect();
    println!("{}", lines.join(""));
}

/// Bass and a chord held for 12 s: whatever is left after fitting the same tones is what the stretching added
fn tones(made: &[Kind], rate: f64) {
    let sr = 44100.0;
    for set in
        [(1..12).map(|k| 43.65 * k as f64).collect::<Vec<_>>(), vec![41.2, 82.4], vec![220.0, 261.63, 329.63, 440.0, 880.0], vec![49.0, 220.0, 261.63, 329.63]]
    {
        let tone = |i: usize| set.iter().map(|f| (std::f64::consts::TAU * f * i as f64 / sr).sin()).sum::<f64>() / set.len() as f64;
        let x: Vec<f32> = (0..(12.0 * sr) as usize).flat_map(|i| [tone(i) as f32; 2]).collect();
        for (name, make) in made {
            let n = (x.len() as f64 / 2.0 / rate) as usize;
            let mut y = vec![0f32; n * 2];
            make(sr as u32).exact(&x, &mut y);
            let d: Vec<f64> = (0..(4.0 * sr) as usize).map(|i| y[(i + (4.0 * sr) as usize) * 2] as f64).collect();
            let power = |f: f64| {
                let (mut re, mut im) = (0.0, 0.0);
                for (i, v) in d.iter().enumerate().step_by(4) {
                    let hann = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / d.len() as f64).cos();
                    let (s, c) = (std::f64::consts::TAU * f * i as f64 / sr).sin_cos();
                    re += v * hann * c;
                    im += v * hann * s;
                }
                (re * re + im * im).sqrt() * 16.0 / d.len() as f64 * set.len() as f64
            };
            let peaks: Vec<String> = set
                .iter()
                .map(|f| {
                    let (c, a) = (-60..=60).map(|c| (c, power(f * 2f64.powf(c as f64 / 1200.0)))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                    format!("{f}: {c:+} cents, level {a:.2}")
                })
                .collect();
            println!("tones {name:8} {}", peaks.join(" | ").replace(" cents, level", ""));
        }
    }
}

/// A kick over a quiet pad: how loud it gets 5-25 ms before the kick, against the same place in the original, and where the kick lands
fn kicks(made: &[Kind], rate: f64) {
    let (sr, beat) = (44100.0, 60.0 / 140.0);
    let at = |t: f64| {
        let k = t % beat;
        (std::f64::consts::TAU * (50.0 * k + 12.0 * (1.0 - (-k * 40.0).exp()))).sin() * (-k * 14.0).exp() * 0.8 + 0.01 * (t * 1382.0).sin()
    };
    let x: Vec<f32> = (0..(20.0 * sr) as usize).flat_map(|i| [at(i as f64 / sr) as f32; 2]).collect();
    let level = |d: &[f32], a: f64, b: f64| {
        let s = &d[(a * sr) as usize * 2..(b * sr) as usize * 2];
        10.0 * (s.iter().map(|v| (v * v) as f64).sum::<f64>() / s.len() as f64).log10()
    };
    for (name, make) in made {
        let mut y = vec![0f32; (20.0 * sr / rate) as usize * 2];
        make(sr as u32).exact(&x, &mut y);
        let (mut pre, mut peak) = (0.0, 0.0);
        for b in 10..35 {
            let (o, n) = (b as f64 * beat, b as f64 * beat / rate);
            pre += (level(&y, n - 0.025, n - 0.005) - level(&x, o - 0.025, o - 0.005)) / 25.0;
            peak += (level(&y, n, n + 0.03) - level(&x, o, o + 0.03)) / 25.0;
        }
        println!("kicks {name:8} before {pre:+.1} dB (original {:.0} dB)  first 30 ms {peak:+.1} dB", level(&x, 10.0 * beat - 0.025, 10.0 * beat - 0.005));
    }
}
