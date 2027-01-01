//! Finds the tracks that change their tempo on the way: which parts go at one tempo, and how many beats there are between.
use super::beatgrid::{self, argmax, Grid, SR};
use super::tempo::{self, Attacks};
use super::tempos::{Change, Tempos};
use std::f64::consts::TAU;

/// Seconds that are listened to at once, and from one look to the next
const WINDOW: f64 = 12.0;
const EVERY: f64 = 4.0;
/// By how much the best tempo has to stand out of the others
const CLEAR: f64 = 5.0;
/// Looks in a row that have to agree
const LOOKS: usize = 5;
/// BPM by which two looks may differ, and by which two parts have to
const SAME: f64 = 0.6;
const OTHER: f64 = 1.5;
/// How a syncopated rhythm is heard: as the same tempo times one of these, not as another tempo
const SYNCOPATED: [f64; 8] = [2.0 / 3.0, 3.0 / 2.0, 3.0 / 4.0, 4.0 / 3.0, 4.0 / 5.0, 5.0 / 4.0, 1.0 / 2.0, 2.0];
const LOWEST: f64 = 88.0;
const STEP: f64 = 0.25;
const TEMPOS: usize = 352;

/// A part of a track at one tempo, in its seconds
#[derive(Debug, Clone, Copy)]
struct Part {
    from: f64,
    to: f64,
    bpm: f64,
}

/// The tempo heard around a second, and how clearly
fn look(attacks: &[f32], rate: f64, from: usize, count: usize) -> (f64, f64) {
    // Silence is no tempo, however even it is
    let heard = &attacks[from..from + count];
    let mean = heard.iter().map(|v| f64::from(*v)).sum::<f64>() / count as f64;
    if heard.iter().all(|v| (f64::from(*v) - mean).abs() < 1e-3) {
        return (0.0, 0.0);
    }
    let wave: Vec<f64> = (0..count).map(|i| (f64::from(attacks[from + i]) - mean) * (0.5 - 0.5 * (TAU * i as f64 / count as f64).cos())).collect();
    let fits: Vec<f64> = (0..TEMPOS)
        .map(|t| {
            let cycles = (LOWEST + t as f64 * STEP) / 60.0 / rate;
            [1.0, 2.0, 4.0].iter().map(|times| tempo::strength(&wave, times * cycles)).sum()
        })
        .collect();
    let best = argmax(&fits);
    let mut sorted = fits.clone();
    sorted.sort_by(f64::total_cmp);
    (LOWEST + best as f64 * STEP, fits[best] / sorted[TEMPOS / 2].max(1e-9))
}

fn rate() -> f64 {
    f64::from(SR) / Attacks::HOP as f64
}

/// The parts at a steady tempo, if there are several tempos
fn parts(x: &[f32]) -> Vec<Part> {
    let (attacks, rate) = (Attacks::new(x).sum(), rate());
    let (count, step) = ((WINDOW * rate) as usize, (EVERY * rate) as usize);
    let looks: Vec<(f64, f64, f64)> = (0..attacks.len().saturating_sub(count))
        .step_by(step)
        .map(|from| {
            let (bpm, clear) = look(&attacks, rate, from, count);
            (from as f64 / rate, bpm, clear)
        })
        .collect();
    let mut runs: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut open = false;
    for &(at, bpm, clear) in &looks {
        if clear < CLEAR {
            open = false;
            continue;
        }
        match runs.last_mut().filter(|r| open && (r[r.len() - 1].1 - bpm).abs() <= SAME && (r[0].1 - bpm).abs() <= SAME) {
            Some(run) => run.push((at, bpm)),
            None => runs.push(vec![(at, bpm)]),
        }
        open = true;
    }
    runs.retain(|r| r.len() >= LOOKS);
    let middle = |run: &[(f64, f64)]| run.iter().map(|r| r.1).sum::<f64>() / run.len() as f64;
    let main = runs.iter().max_by_key(|r| r.len()).map_or(0.0, |r| middle(r));
    let mut parts: Vec<Part> = Vec::new();
    for run in runs {
        let (from, to) = (run[0].0, run[run.len() - 1].0 + WINDOW);
        let bpm = middle(&run);
        if SYNCOPATED.iter().any(|times| (bpm / main / times - 1.0).abs() < 0.008) {
            continue;
        }
        match parts.last_mut().filter(|p| (p.bpm - bpm).abs() < OTHER) {
            Some(last) => last.to = to,
            None => parts.push(Part { from, to, bpm }),
        }
    }
    if parts.len() < 2 {
        return Vec::new();
    }
    for p in &mut parts {
        let slice = &x[(p.from * f64::from(SR)) as usize..((p.to * f64::from(SR)) as usize).min(x.len())];
        p.bpm = tempo::exact(slice, p.bpm);
    }
    parts
}

/// How the tempo of a track changes; empty: it does not. `known`: its tempo and the second of a downbeat, by somebody who knows
pub fn find(x: &[f32], known: Option<(f64, f64)>) -> Tempos {
    let mut parts = parts(x);
    if parts.is_empty() {
        return Tempos::default();
    }
    let attacks = Attacks::new(x).sum();
    let ones: Vec<f64> = parts
        .iter_mut()
        .enumerate()
        .map(|(i, p)| {
            // At its ends something else may be heard already
            let inside = p.from + WINDOW / 2.0;
            let slice = &x[(inside * f64::from(SR)) as usize..(((p.to - WINDOW / 2.0) * f64::from(SR)) as usize).min(x.len())];
            let known = known.filter(|&(bpm, at)| i == 0 && at < p.to && (bpm - p.bpm).abs() < 0.1);
            if let Some((bpm, _)) = known {
                p.bpm = bpm;
            }
            let bar = 240.0 / p.bpm;
            let found = beatgrid::analyse(slice, p.bpm, known.map(|k| (k.1 - inside).rem_euclid(bar)), false);
            p.bpm = found.bpm;
            let one = inside + found.start;
            reach(&attacks, p, one);
            one
        })
        .collect();
    let between = |i: usize| {
        let (before, after) = (parts[i], parts[i + 1]);
        let bars = |p: Part| 240.0 / p.bpm;
        // From the last bar of one to the first of the other
        let mut from = ones[i] + ((before.to - ones[i]) / bars(before) + 0.1).floor() * bars(before);
        let to = ones[i + 1] + ((after.from - ones[i + 1]) / bars(after) - 0.1).ceil() * bars(after);
        // The looks at two that follow at once lie over each other
        while to < from + bars(before) {
            from -= bars(before);
        }
        let beats = (to - from) * (before.bpm + after.bpm) / 2.0 / 60.0;
        (from > before.from && to < after.to).then(|| Change { from, to, before: before.bpm, after: after.bpm, beats: (beats / 4.0).round() * 4.0 })
    };
    let changes: Option<Vec<Change>> = (0..parts.len() - 1).map(between).collect();
    let mut tempos = Tempos(changes.unwrap_or_default());
    if !tempos.0.is_empty() {
        grid(x, &mut tempos, known.map(|k| k.1), false);
    }
    tempos
}

/// The beats and 32s of a track that changes its tempo, in its even seconds. Every part has 32s of its own: what is between two
/// may take any number of bars, and is made a beat or two longer where the bars would not meet
pub fn grid(x: &[f32], tempos: &mut Tempos, known: Option<f64>, trust: bool) -> Grid {
    /// Beats before a part that are listened to with it: its first kick is the clearest sign of a 32
    const BEFORE: f64 = 16.0;
    let rate = f64::from(SR);
    let bpm = tempos.ends().map_or(0.0, |e| e.0);
    let beat = 60.0 / bpm;
    let known = known.filter(|at| *at < tempos.0[0].from);
    let mut all = beatgrid::analyse(&tempos.even(x, rate, bpm), bpm, known, trust);
    for i in 0..tempos.0.len() {
        let even = tempos.even(x, rate, bpm);
        let places = tempos.places(bpm);
        let begin = places[i].1;
        let from = (begin - BEFORE * beat).max(0.0);
        let to = places.get(i + 1).map_or(even.len(), |p| ((p.0 * rate) as usize).min(even.len()));
        let own = beatgrid::analyse(&even[((from * rate) as usize).min(to)..to], bpm, None, trust);
        let count = |second: f64| ((second - all.start) / beat).round();
        let Some(first) = own.phrases.first().map(|line| count(from + line)) else { continue };
        let off = (first + 1.0).rem_euclid(4.0) - 1.0;
        tempos.0[i].beats -= off;
        let begin = begin - off * beat;
        let lines: Vec<f64> = own.phrases.iter().map(|line| all.start + (count(from + line) - off) * beat).filter(|line| *line > begin - beat / 2.0).collect();
        let first = lines.first().copied().unwrap_or(begin);
        all.phrases.retain(|line| *line < first - 3.5 * beat);
        // The last ones before it are as far as they go in between
        all.phrases.extend(lines);
    }
    all
}

/// The ends of a part to where its beats are really heard: a look is seconds long
fn reach(attacks: &[f32], part: &mut Part, one: f64) {
    const ENOUGH: f64 = 0.5;
    let bar = 240.0 / part.bpm;
    let loud = |k: i64| -> f64 {
        let beat = |b: i64| {
            let at = ((one + (k as f64 + b as f64 / 4.0) * bar) * rate()) as i64;
            let near = (at - 2..at + 4).filter_map(|i| attacks.get(usize::try_from(i).ok()?));
            f64::from(near.copied().fold(0.0, f32::max))
        };
        (0..4).map(beat).sum()
    };
    let (first, last) = (((part.from - one) / bar).ceil() as i64, ((part.to - one) / bar).floor() as i64);
    let mut all: Vec<f64> = (first..last).map(loud).collect();
    all.sort_by(f64::total_cmp);
    let enough = all.get(all.len() / 2).map_or(f64::INFINITY, |v| v * ENOUGH);
    let far = (WINDOW / bar) as i64;
    let heard = |k: &i64| loud(*k) >= enough;
    // Up to a look inwards, and outwards as long as there is no hole
    let begin = (first..first + far).find(heard).unwrap_or(first);
    let end = (last - far..last).rev().find(heard).unwrap_or(last - 1);
    let begin = (begin - far..begin).rev().take_while(heard).last().unwrap_or(begin);
    let end = (end + 1..end + far).take_while(heard).last().unwrap_or(end) + 1;
    (part.from, part.to) = ((one + begin as f64 * bar).max(0.0), one + end as f64 * bar);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kicks and hats at one tempo, a break without beats, and kicks at another
    fn track(parts: &[(f64, f64, f64)], long: f64) -> Vec<f32> {
        let mut x = vec![0.0f32; (long * f64::from(SR)) as usize];
        let mut seed = 1u32;
        for &(from, to, bpm) in parts {
            let half = 30.0 / bpm;
            for k in 0..((to - from) / half).round() as usize {
                let at = ((from + k as f64 * half) * f64::from(SR)) as usize;
                for i in 0..SR as usize / 5 {
                    let Some(y) = x.get_mut(at + i) else { break };
                    let t = i as f64 / f64::from(SR);
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let noise = f64::from(seed) / f64::from(u32::MAX) - 0.5;
                    *y += if k % 2 == 0 {
                        ((TAU * (50.0 * t + 12.0 * (1.0 - (-t * 40.0).exp()))).sin() * (-t * 12.0).exp() * 0.8 + noise * (-t * 400.0).exp()) as f32
                    } else {
                        (noise * (-t * 60.0).exp() * 0.3) as f32
                    };
                }
            }
        }
        x
    }

    #[test]
    fn a_change_is_found_with_its_beats() {
        let bar = 240.0 / 140.0;
        let (out, back) = (40.0 * bar, 110.0);
        let Tempos(found) = find(&track(&[(0.0, out, 140.0), (back, 190.0, 150.0)], 190.0), None);
        assert_eq!(found.len(), 1, "{found:?}");
        let c = found[0];
        assert_eq!((c.before, c.after), (140.0, 150.0));
        assert!((c.from - out).abs() < bar * 1.1 && (c.to - back).abs() < bar * 1.1, "{c:?}");
        let off = (c.to - back).rem_euclid(0.4);
        assert!(off.min(0.4 - off) < 0.012, "its end is on a beat, {off}: {c:?}");
        assert_eq!(c.beats % 4.0, 0.0);
    }
    #[test]
    fn one_tempo_is_no_change() {
        assert_eq!(find(&track(&[(0.0, 70.0, 138.0), (100.0, 180.0, 138.0)], 180.0), None), Tempos::default());
        // Hits on every third half of a beat are no other tempo
        assert_eq!(find(&track(&[(0.0, 70.0, 138.0), (100.0, 150.0, 92.0), (150.0, 220.0, 138.0)], 220.0), None), Tempos::default());
        assert_eq!(find(&[0.0; 4000], None), Tempos::default());
    }
}
