//! Beatgrid and 32-beat phrases of a constant-tempo track, worked out from the whole audio.
use crate::audio::Biquad;

pub const SR: u32 = 22050;
const HOP: usize = 64; // 2.9 ms
/// Weight of one bass drop against all other changes together when the "one" is chosen
const DROP: f64 = 0.35;

#[derive(Debug, Clone)]
pub struct Grid {
    pub bpm: f64,
    /// First downbeat, seconds
    pub start: f64,
    /// Start of every 32-beat phrase, seconds
    pub phrases: Vec<f64>,
    /// Share of the arrangement changes that fall on the phrase lines (chance is 0.125)
    pub confidence: f64,
}

pub fn band(x: &[f32], lo: f64, hi: f64) -> Vec<f32> {
    let mut y = x.to_vec();
    Biquad::high(lo, 0.707, SR as f64).run(&mut y);
    Biquad::low(hi, 0.707, SR as f64).run(&mut y);
    y
}

pub fn rms(x: &[f32], hop: usize) -> Vec<f32> {
    x.chunks_exact(hop).map(|c| (c.iter().map(|s| s * s).sum::<f32>() / hop as f32).sqrt()).collect()
}

pub fn percentile(x: &[f32], p: f64) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    let mut v = x.to_vec();
    let i = ((v.len() - 1) as f64 * p / 100.0) as usize;
    *v.select_nth_unstable_by(i, f32::total_cmp).1
}

fn argmax(v: &[f64]) -> usize {
    (0..v.len()).max_by(|&a, &b| v[a].total_cmp(&v[b]).then(b.cmp(&a))).unwrap_or(0)
}

fn tempo(x: &[f32], bpm: f64) -> f64 {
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
    // Productions are nearly always on a whole or half BPM
    let round = (best * 2.0).round() / 2.0;
    if (best - round).abs() < 0.02 {
        round
    } else {
        best
    }
}

/// Where in the beat the kick hits: onsets that happen in several bands at the same moment. A rolling bass fools the low band alone.
fn phase(x: &[f32], bpm: f64) -> f64 {
    const BINS: usize = 230;
    let beat = 60.0 / bpm;
    let mut p = vec![1.0f64; BINS];
    for (lo, hi) in [(120.0, 300.0), (300.0, 1000.0), (1000.0, 3000.0)] {
        let e = rms(&band(x, lo, hi), HOP);
        let floor = 0.03 * percentile(&e, 99.0) + 1e-9;
        let l: Vec<f64> = e.iter().map(|v| ((v + floor) as f64).ln()).collect();
        let mut q = vec![0.0f64; BINS];
        for i in 3..l.len() {
            let at = (i * HOP) as f64 / SR as f64 / beat;
            q[((at.fract() * BINS as f64) as usize).min(BINS - 1)] += (l[i] - l[i - 3]).max(0.0);
        }
        for (i, v) in p.iter_mut().enumerate() {
            *v *= (0..5).map(|k| q[(i + BINS + k - 2) % BINS]).sum::<f64>() / l.len() as f64 * 100.0;
        }
    }
    (argmax(&p) as f64 + 0.5) / BINS as f64 * beat - 0.002
}

/// How much the sound changes at each line `start + i * unit`: `w` units after it against `w` before. Peaks only, 0..1.
fn novelty(bands: &[Vec<f32>], secs: f64, start: f64, unit: f64, w: usize) -> Vec<f64> {
    let n = ((secs - start) / unit).max(0.0) as usize;
    let mut nov = vec![0.0f64; n];
    for e in bands {
        let mut c = vec![0.0f64; e.len() + 1];
        for (i, v) in e.iter().enumerate() {
            c[i + 1] = c[i] + *v as f64;
        }
        let ix = |i: usize| (((start + i as f64 * unit).max(0.0) * SR as f64 / HOP as f64) as usize).min(e.len());
        let floor = 0.03 * percentile(e, 99.0) as f64 + 1e-9;
        let l: Vec<f64> = (0..n).map(|i| ((c[ix(i + 1)] - c[ix(i)]) / (ix(i + 1) - ix(i)).max(1) as f64 + floor).ln()).collect();
        let mean = |a: usize, b: usize| l[a..b].iter().sum::<f64>() / (b - a) as f64;
        for (i, v) in nov.iter_mut().enumerate().skip(1) {
            *v += (mean(i, (i + w).min(n)) - mean(i.saturating_sub(w), i)).abs();
        }
    }
    let peaks: Vec<f64> = (0..n).map(|i| if i > 0 && i + 1 < n && nov[i] >= nov[i - 1] && nov[i] > nov[i + 1] { nov[i] } else { 0.0 }).collect();
    let positive: Vec<f32> = peaks.iter().filter(|v| **v > 0.0).map(|v| *v as f32).collect();
    let top = percentile(&positive, 90.0) as f64 + 1e-9;
    peaks.iter().map(|v| (v / top).min(1.0).powi(2)).collect()
}

/// Bass drops as (beat, weight 0..1): a quiet low end, then at least 8 loud beats.
/// The first kick of a drop is the clearest "one" a club track has.
pub fn drops(x: &[f32], bpm: f64, start: f64) -> Vec<(usize, f64)> {
    let e = rms(&band(x, 35.0, 110.0), HOP);
    let beat = 60.0 / bpm;
    let loud = percentile(&e, 90.0) as f64 + 1e-9;
    let n = ((x.len() as f64 / SR as f64 - start) / beat).max(0.0) as usize;
    let ix = |k: usize| (((start + k as f64 * beat).max(0.0) * SR as f64 / HOP as f64) as usize).min(e.len());
    let l: Vec<f64> = (0..n)
        .map(|i| {
            let s = &e[ix(i)..ix(i + 1)];
            s.iter().sum::<f32>() as f64 / s.len().max(1) as f64 / loud
        })
        .collect();
    let (mut out, mut i) = (Vec::new(), 4);
    while i + 8 < n {
        let before = l[i - 4..i].iter().cloned().fold(0.0, f64::max);
        let after = l[i..i + 8].iter().cloned().fold(f64::MAX, f64::min);
        if after > 0.3 && before < 0.5 * after {
            out.push((i, (1.0 - before / after).powi(2)));
            i += 8;
        } else {
            i += 1;
        }
    }
    out
}

/// Decoders disagree on where an mp3 starts, so Traktor's grid is exact only for lossless files
pub fn trusted(file: &str) -> bool {
    file.rsplit('.').next().is_some_and(|e| ["flac", "wav", "aif", "aiff"].contains(&e.to_lowercase().as_str()))
}

/// `x`: mono at SR. With `grid` (from Traktor) `bpm` is exact; without it, approximate.
/// `trust` is false for formats whose decoders disagree with Traktor's by some milliseconds.
pub fn analyse(x: &[f32], bpm: f64, grid: Option<f64>, trust: bool) -> Grid {
    let secs = x.len() as f64 / SR as f64;
    let bpm = if grid.is_some() { bpm } else { tempo(x, bpm) };
    let beat = 60.0 / bpm;
    let ph = match grid {
        None => phase(x, bpm),
        Some(g) if trust => g,
        Some(g) => {
            let d = (phase(x, bpm) - g + beat / 2.0).rem_euclid(beat) - beat / 2.0;
            g + if d.abs() < 0.06 { d } else { 0.0 }
        }
    }
    .rem_euclid(beat);
    let bands: Vec<Vec<f32>> =
        [(35.0, 120.0), (120.0, 400.0), (400.0, 1500.0), (1500.0, 5000.0), (5000.0, 9500.0)].iter().map(|&(lo, hi)| rms(&band(x, lo, hi), HOP)).collect();
    let nov = novelty(&bands, secs, ph, beat, 8);
    let mut score = [0.0f64; 4];
    nov.iter().enumerate().for_each(|(i, v)| score[i % 4] += v);
    let sum = score.iter().sum::<f64>().max(1e-9);
    score.iter_mut().for_each(|v| *v /= sum);
    let drops = drops(x, bpm, ph);
    for (i, w) in &drops {
        score[i % 4] += DROP * w;
    }
    let mut down = argmax(&score);
    if let Some(g) = grid {
        // The track must clearly disagree before Traktor's downbeat is dropped. A grid at 0 is often just the start of the file.
        let t = (((g - ph) / beat).round() as i64).rem_euclid(4) as usize;
        if score[down] < score[t] + if g < 0.02 { 0.15 } else { 0.5 } {
            down = t;
        }
    }
    let (start, bar) = (ph + down as f64 * beat, 4.0 * beat);
    let mut nov = novelty(&bands, secs, start, bar, 4);
    for (i, w) in drops {
        if let Some(v) = i.checked_sub(down).filter(|k| k % 4 == 0).and_then(|k| nov.get_mut(k / 4)) {
            *v += w;
        }
    }
    let lines = phrase_bars(&nov);
    let hit: f64 = lines.iter().filter_map(|&i| nov.get(i)).sum();
    let all: f64 = nov.iter().sum();
    Grid { bpm, start, phrases: lines.iter().map(|&i| start + i as f64 * bar).collect(), confidence: if all > 0.0 { hit / all } else { 0.0 } }
}

/// The 8-bar phase that explains most changes over the whole track. It may shift inside the track
/// (an extra 4 bars in a break) when enough later changes support that.
fn phrase_bars(nov: &[f64]) -> Vec<usize> {
    const SHIFT_COST: f64 = 2.5;
    let mut score = [0.0f64; 8];
    let mut back: Vec<[usize; 8]> = Vec::with_capacity(nov.len());
    for (i, v) in nov.iter().enumerate() {
        let q = argmax(&score);
        let (mut next, mut from) = (score, [0, 1, 2, 3, 4, 5, 6, 7]);
        for p in 0..8 {
            if score[q] - SHIFT_COST > next[p] {
                next[p] = score[q] - SHIFT_COST;
                from[p] = q;
            }
        }
        next[i % 8] += v;
        score = next;
        back.push(from);
    }
    let mut p = argmax(&score);
    let mut lines = Vec::new();
    for i in (0..nov.len()).rev() {
        if i % 8 == p {
            lines.push(i);
        }
        p = back[i][p];
    }
    lines.reverse();
    if let Some(&last) = lines.last() {
        if nov.len() - last >= 8 {
            lines.push(last + 8);
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kicks at `bpm` from `at`, with a hat layer switched every 8 bars starting `pickup` bars in.
    fn track(bpm: f64, at: f64, pickup: usize, bars: usize) -> Vec<f32> {
        let beat = 60.0 / bpm;
        let mut x = vec![0.0f32; ((at + bars as f64 * 4.0 * beat) * SR as f64) as usize];
        let mut seed = 1u32;
        for b in 0..bars * 4 {
            let s = ((at + b as f64 * beat) * SR as f64) as usize;
            let loud = (b as i64 / 4 - pickup as i64).div_euclid(8) % 2 == 0;
            for i in 0..(beat * SR as f64) as usize {
                let Some(o) = x.get_mut(s + i) else { break };
                let t = i as f64 / SR as f64;
                *o += ((std::f64::consts::TAU * (50.0 * t + 12.0 * (1.0 - (-t * 40.0).exp()))).sin() * (-t * 12.0).exp() * 0.8) as f32;
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = seed as f32 / u32::MAX as f32 - 0.5;
                if t < 0.004 {
                    *o += noise * 0.8;
                }
                if loud {
                    *o += noise * 0.12;
                }
            }
        }
        x
    }

    #[test]
    fn finds_tempo_phase_and_phrases_when_the_track_starts_off_the_32() {
        let g = analyse(&track(147.0, 0.31, 3, 83), 146.0, None, true);
        assert!((g.bpm - 147.0).abs() < 0.001, "{g:?}");
        let beat = 60.0 / 147.0;
        let off = (g.start - 0.31 + beat / 2.0).rem_euclid(beat) - beat / 2.0;
        assert!(off.abs() < 0.008, "beat off by {off}");
        let first = 0.31 + 3.0 * 4.0 * beat;
        assert!((g.phrases[0] - first).abs() < 0.01, "phrases {:?}, expected {first}", &g.phrases[..2]);
        assert!(g.phrases.windows(2).all(|w| (w[1] - w[0] - 32.0 * beat).abs() < 1e-6));
    }

    #[test]
    fn phrases_shift_only_with_enough_evidence() {
        let mut nov = vec![0.0; 96];
        (0..96).step_by(8).for_each(|i| nov[i] = 1.0);
        nov[20] = 1.0;
        assert_eq!(phrase_bars(&nov)[..4], [0, 8, 16, 24]);
        let mut nov = vec![0.0; 100];
        (0..48).step_by(8).for_each(|i| nov[i] = 1.0);
        (52..100).step_by(8).for_each(|i| nov[i] = 1.0);
        let l = phrase_bars(&nov);
        assert!(l.contains(&40) && l.contains(&52) && l.contains(&60) && !l.contains(&56), "{l:?}");
    }

    #[test]
    fn silence_and_very_short_audio_do_not_panic() {
        analyse(&vec![0.0; SR as usize * 20], 128.0, None, true);
        analyse(&[0.0; 100], 128.0, Some(0.0), false);
    }
}
