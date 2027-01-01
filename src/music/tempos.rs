//! The tempos of a track that changes its tempo on the way. It then has two times: its own seconds, and even ones, in which
//! every beat is as long as at its first tempo. The mix counts in even seconds, so that its grid goes through the change.
use super::audio::Pcm;
use super::speed::{SpeedCurve, SpeedPoint};
use serde::{Deserialize, Serialize};

/// From one steady tempo to another
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Change {
    /// Its own seconds between which the tempo is neither
    pub from: f64,
    pub to: f64,
    pub before: f64,
    pub after: f64,
    /// That are counted in between
    pub beats: f64,
}
/// In order; empty: it goes at one tempo
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tempos(pub Vec<Change>);

impl Tempos {
    /// The first and the last one
    pub fn ends(&self) -> Option<(f64, f64)> {
        Some((self.0.first()?.before, self.0.last()?.after))
    }
    /// How fast the track goes at each of its even seconds, 1: as at `bpm`. Its own second of an even one is the curve's time
    pub fn curve(&self, bpm: f64) -> SpeedCurve {
        let (mut even, mut own) = (0.0, 0.0);
        let mut points = Vec::new();
        for c in &self.0 {
            let (before, after) = (c.before / bpm, c.after / bpm);
            even += (c.from - own) * before;
            let long = c.beats * 60.0 / bpm;
            let takes = if (after - before).abs() < 1e-9 { long / before } else { long * (after / before).ln() / (after - before) };
            // A little faster or slower than straight from one to the other, so that the beats come out
            let times = takes / (c.to - c.from);
            points.extend([(even, before), (even, before * times), (even + long, after * times), (even + long, after)]);
            (even, own) = (even + long, c.to);
        }
        if points.is_empty() {
            return SpeedCurve::default();
        }
        SpeedCurve::new(points.into_iter().map(|(x, speed)| SpeedPoint { x, speed }).collect())
    }
    /// The even seconds at which each change begins and ends
    pub fn places(&self, bpm: f64) -> Vec<(f64, f64)> {
        let curve = self.curve(bpm);
        self.0.iter().map(|c| (curve.place_at(c.from), curve.place_at(c.to))).collect()
    }
    /// The sound with even beats. Its pitch goes along: only for listening to beats
    pub fn even(&self, x: &[f32], rate: f64, bpm: f64) -> Vec<f32> {
        let curve = self.curve(bpm);
        let long = (curve.place_at(x.len() as f64 / rate) * rate) as usize;
        let at = |i: usize| {
            let place = curve.time_of(i as f64 / rate) * rate;
            let (a, share) = (place as usize, place.fract() as f32);
            let y = |i: usize| x.get(i).copied().unwrap_or(0.0);
            y(a) * (1.0 - share) + y(a + 1) * share
        };
        (0..long).map(at).collect()
    }
}

impl Pcm {
    /// A tone, to hear how it is stretched in tests
    #[cfg(test)]
    pub fn clicks(rate: u32, long: f64, at: &[f64]) -> Self {
        let mut data = vec![0.0; (long * f64::from(rate)) as usize * 2];
        for second in at {
            let from = (second * f64::from(rate)) as usize;
            for i in (from..from + rate as usize / 100).take_while(|i| i * 2 + 1 < (long * f64::from(rate)) as usize * 2) {
                let y = ((i - from) as f32 * 0.4).sin() * 0.8;
                data[i * 2..i * 2 + 2].fill(y);
            }
        }
        Self { rate, data }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beats_are_even_through_the_change() {
        let change = Change { from: 24.0, to: 50.0, before: 140.0, after: 150.0, beats: 64.0 };
        let tempos = Tempos(vec![change]);
        for bpm in [140.0, 150.0, 128.0] {
            let (curve, beat) = (tempos.curve(bpm), 60.0 / bpm);
            let beats = |from: f64, to: f64| (curve.place_at(to) - curve.place_at(from)) / beat;
            assert!((beats(0.0, 24.0) - 56.0).abs() < 1e-9);
            assert!((beats(24.0, 50.0) - 64.0).abs() < 1e-9);
            assert!((beats(50.0, 90.0) - 100.0).abs() < 1e-9);
            assert!((0..90).all(|t| (curve.time_of(curve.place_at(f64::from(t))) - f64::from(t)).abs() < 1e-9));
        }
        assert_eq!(tempos.ends(), Some((140.0, 150.0)));
        assert_eq!(Tempos::default().curve(128.0).as_constant(), Some(1.0));
    }
}
