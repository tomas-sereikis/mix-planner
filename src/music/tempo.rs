//! The tempo of a whole track, told from when its sounds begin.
use super::beatgrid::{argmax, band, percentile, rms, SR};
use std::f64::consts::TAU;

/// One octave of tempos: half and double of a tempo cannot be told apart by ear either
const TEMPOS: std::ops::Range<f64> = 88.0..176.0;
/// Productions are nearly always on a whole BPM: it is taken when it fits at least this share as well as the best one
const WHOLE: f64 = 0.5;

/// Attacks in the lows, mids and highs, each band made to count as much as another
pub(super) struct Attacks(Vec<Vec<f64>>);

impl Attacks {
    pub(super) const HOP: usize = 128;

    pub(super) fn new(x: &[f32]) -> Self {
        let bands = [(35.0, 150.0), (150.0, 1500.0), (1500.0, 9000.0)].iter().filter_map(|&(lo, hi)| {
            let e = rms(&band(x, lo, hi), Self::HOP);
            let rises: Vec<f32> = (0..e.len()).map(|i| if i < 2 { 0.0 } else { (e[i] - e[i - 2]).max(0.0) }).collect();
            let top = percentile(&rises, 99.0);
            let mean = rises.iter().map(|v| f64::from((v / top).min(1.0))).sum::<f64>() / rises.len() as f64;
            // Only what stands out of the average counts
            (top > 1e-6).then(|| rises.iter().map(|v| f64::from((v / top).min(1.0)) / mean - 1.0).collect())
        });
        Self(bands.collect())
    }
    /// Of all bands together
    pub(super) fn sum(&self) -> Vec<f32> {
        let count = self.0.first().map_or(0, Vec::len);
        (0..count).map(|i| self.0.iter().map(|band| band[i]).sum::<f64>() as f32).collect()
    }
    /// How well the attacks fall on the beats, eighths and sixteenths of a tempo
    fn fit(&self, bpm: f64) -> f64 {
        let cycles = bpm / 60.0 * Self::HOP as f64 / f64::from(SR);
        self.0.iter().map(|a| [1.0, 2.0, 4.0].iter().map(|times| strength(a, times * cycles)).sum::<f64>()).sum()
    }
}

/// How strongly something repeats `cycles` times a step
pub(super) fn strength(v: &[f64], cycles: f64) -> f64 {
    let (turn_s, turn_c) = (TAU * cycles).sin_cos();
    let (mut s, mut c, mut re, mut im) = (0.0, 1.0, 0.0, 0.0);
    for v in v {
        re += v * c;
        im += v * s;
        (s, c) = (s * turn_c + c * turn_s, c * turn_c - s * turn_s);
    }
    re.hypot(im)
}

/// The tempo of a track nothing is known about; None: it has no beat
pub fn find(x: &[f32]) -> Option<f64> {
    const STEP: f64 = 0.1;
    let attacks = Attacks::new(x);
    let count = ((TEMPOS.end - TEMPOS.start) / STEP) as usize;
    let fits = (0..count).map(|i| TEMPOS.start + i as f64 * STEP).map(|bpm| (attacks.fit(bpm), bpm));
    let (fit, bpm) = fits.max_by(|a, b| a.0.total_cmp(&b.0))?;
    (fit > 0.0).then(|| near(x, &attacks, bpm))
}

/// The exact tempo of a track whose tempo is about `bpm`
pub fn exact(x: &[f32], bpm: f64) -> f64 {
    near(x, &Attacks::new(x), bpm)
}

fn near(x: &[f32], attacks: &Attacks, bpm: f64) -> f64 {
    const HOP: usize = 64;
    let e = rms(&band(x, 35.0, 150.0), HOP);
    let mut on: Vec<f32> = (0..e.len()).map(|i| if i < 4 { 0.0 } else { (e[i] - e[i - 4]).max(0.0) }).collect();
    let cap = percentile(&on, 99.5);
    on.iter_mut().for_each(|v| *v = v.min(cap));
    let hits: Vec<(f64, f64)> = on.iter().enumerate().filter(|(_, &v)| v > cap * 0.02).map(|(i, &v)| ((i * HOP) as f64 / SR as f64, v as f64)).collect();
    let power = |b: f64| -> f64 {
        (1..=3)
            .map(|h| {
                let w = std::f64::consts::TAU * h as f64 * b / 60.0;
                let (s, c) = hits.iter().fold((0.0, 0.0), |(s, c), &(t, v)| {
                    let (a, b) = (w * t).sin_cos();
                    (s + a * v, c + b * v)
                });
                s.hypot(c)
            })
            .sum()
    };
    let mut best = bpm;
    for (span, step) in [(bpm * 0.008, 0.04), (0.05, 0.005), (0.006, 0.0005)] {
        let n = (2.0 * span / step) as usize + 1;
        let c: Vec<f64> = (0..n).map(|i| best - span + i as f64 * step).collect();
        best = c[argmax(&c.iter().map(|&b| power(b)).collect::<Vec<_>>())];
    }
    let (fit, whole) = [best.floor(), best.ceil()].map(|b| (attacks.fit(b), b)).into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    if fit > 0.0 && fit >= WHOLE * attacks.fit(best) {
        return whole;
    }
    let half = (best * 2.0).round() / 2.0;
    if (best - half).abs() < 0.02 {
        half
    } else {
        best
    }
}
