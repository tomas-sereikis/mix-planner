//! What a track sounds like where it is loudest: its kick, bass line, hi-hats and colour, as numbers that can be compared.
//! Everything is counted in beats, so tracks of different tempo compare fairly.
use super::beatgrid::{band, percentile, rms, SR};
use serde::{Deserialize, Serialize};

const HOP: usize = 64;
/// Bars compared at most, and at least when hardly any is loud
const MOST: usize = 64;
const LEAST: usize = 8;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Sound {
    /// The lows over a beat, then the strength of each semitone the kick rings at
    pub kick: Vec<f32>,
    /// The bass over a bar in sixteenths
    pub bass: Vec<f32>,
    /// Attacks of the highs over a bar in sixteenths
    pub groove: Vec<f32>,
    /// Loudness from the lows to the highs
    pub color: Vec<f32>,
}

impl Sound {
    pub fn parts(&self) -> [&[f32]; 4] {
        [&self.kick, &self.bass, &self.groove, &self.color]
    }
    /// How far two are apart in kick, bass, groove and colour
    pub fn distances(&self, other: &Self) -> [f32; 4] {
        let (a, b) = (self.parts(), other.parts());
        std::array::from_fn(|i| a[i].iter().zip(b[i]).map(|(x, y)| (x - y).powi(2)).sum::<f32>().sqrt())
    }
}

/// `start`: second of a downbeat. None when there is not enough music to tell
pub fn listen(x: &[f32], bpm: f64, start: f64) -> Option<Sound> {
    let beat = 60.0 / bpm;
    let bar = 4.0 * beat;
    let frames = |second: f64| (second * SR as f64 / HOP as f64).max(0.0) as usize;
    let low = rms(&band(x, 35.0, 150.0), HOP);
    let mean = |e: &[f32], from: f64, to: f64| {
        let part = &e[frames(from).min(e.len())..frames(to).min(e.len())];
        part.iter().sum::<f32>() / part.len().max(1) as f32
    };
    // The bars with the most bass are the drops, where the track is itself
    let count = ((x.len() as f64 / SR as f64 - start) / bar) as usize;
    let mut bars: Vec<(f32, f64)> = (0..count).map(|k| start + k as f64 * bar).map(|s| (mean(&low, s, s + bar), s)).collect();
    if bars.len() < LEAST {
        return None;
    }
    bars.sort_by(|a, b| b.0.total_cmp(&a.0));
    let loud = bars[bars.len() / 10].0 * 0.75;
    let keep = bars.iter().filter(|b| b.0 >= loud).count().clamp(LEAST, MOST);
    let bars: Vec<f64> = bars[..keep].iter().map(|b| b.1).collect();
    // An envelope over `length`, in `n` steps, averaged over the chosen bars
    let folded = |e: &[f32], n: usize, length: f64| -> Vec<f32> {
        let mut out = vec![0.0; n];
        for &s in &bars {
            for r in 0..(bar / length).round() as usize {
                let from = s + r as f64 * length;
                for (i, v) in out.iter_mut().enumerate() {
                    *v += mean(e, from + i as f64 * length / n as f64, from + (i + 1) as f64 * length / n as f64);
                }
            }
        }
        out
    };
    let mut kick = share(folded(&low, 16, beat));
    kick.extend(share(ring(x, &bars, beat)));
    let bass = share(folded(&rms(&band(x, 60.0, 300.0), HOP), 16, bar));
    let highs = rms(&band(x, 5000.0, 9500.0), HOP);
    let attacks: Vec<f32> = highs.iter().enumerate().map(|(i, v)| (v - highs[i.saturating_sub(3)]).max(0.0)).collect();
    let groove = share(folded(&attacks, 16, bar));
    const EDGES: [f64; 10] = [35.0, 70.0, 140.0, 280.0, 560.0, 1120.0, 2240.0, 3800.0, 6000.0, 9500.0];
    let color: Vec<f32> = EDGES
        .windows(2)
        .map(|w| {
            let e = rms(&band(x, w[0], w[1]), HOP);
            20.0 * (bars.iter().map(|&s| mean(&e, s, s + bar)).sum::<f32>() / bars.len() as f32 + 1e-6).log10()
        })
        .collect();
    let level = color.iter().sum::<f32>() / color.len() as f32;
    Some(Sound { kick, bass, groove, color: color.iter().map(|v| (v - level) / 10.0).collect() })
}

/// Strength of every semitone from 36 to 110 Hz just after the beats, when the click of the kick is over
fn ring(x: &[f32], bars: &[f64], beat: f64) -> Vec<f32> {
    let n = (0.16 * SR as f64) as usize;
    (0..20)
        .map(|i| {
            let w = std::f64::consts::TAU * 36.7 * 2f64.powf(f64::from(i) / 12.0) / SR as f64;
            let mut power = 0.0;
            for s in bars.iter().flat_map(|b| (0..4).map(move |k| b + f64::from(k) * beat + 0.03)) {
                let from = (s * SR as f64).max(0.0) as usize;
                let Some(part) = x.get(from..from + n) else { continue };
                let (mut re, mut im) = (0.0, 0.0);
                for (j, v) in part.iter().enumerate().step_by(8) {
                    let hann = 0.5 - 0.5 * (std::f64::consts::TAU * j as f64 / n as f64).cos();
                    let (sin, cos) = (w * j as f64).sin_cos();
                    re += f64::from(*v) * hann * cos;
                    im += f64::from(*v) * hann * sin;
                }
                power += re.hypot(im);
            }
            power as f32
        })
        .collect()
}
/// As shares of the whole
fn share(mut v: Vec<f32>) -> Vec<f32> {
    let sum = v.iter().sum::<f32>().max(1e-9);
    v.iter_mut().for_each(|x| *x /= sum);
    v
}

/// The usual distance in each part between tracks of a library: what makes the parts comparable
pub fn usual_distances(all: &[&Sound]) -> [f32; 4] {
    let step = (all.len() / 60).max(1);
    let some: Vec<_> = all.iter().step_by(step).collect();
    let mut d: [Vec<f32>; 4] = Default::default();
    for (i, a) in some.iter().enumerate() {
        for b in &some[..i] {
            for (list, v) in d.iter_mut().zip(a.distances(b)) {
                list.push(v);
            }
        }
    }
    d.map(|list| percentile(&list, 50.0).max(1e-6))
}
