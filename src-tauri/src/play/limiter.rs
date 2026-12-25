//! Two tracks together may be louder than the sound card can take. This turns such places down just before they come.
use super::RATE;
use std::collections::VecDeque;

/// Frames it looks ahead, 5 ms; the sound comes out this much later
pub const AHEAD: usize = 220;
const CEILING: f32 = 0.96;
/// Seconds to come back up
const RELEASE: f32 = 0.12;

pub struct Limiter {
    /// The sound on its way out
    waiting: VecDeque<[f32; 2]>,
    /// Lowest gain wanted within the look-ahead: rising gains with the frame they are for
    lowest: VecDeque<(u64, f32)>,
    /// The last gains, averaged so that turning down is smooth
    gains: VecDeque<f32>,
    sum: f64,
    gain: f32,
    frame: u64,
}

impl Default for Limiter {
    fn default() -> Self {
        let mut lowest = VecDeque::new();
        lowest.reserve(AHEAD + 2);
        Self { waiting: [[0.0; 2]; AHEAD].into(), lowest, gains: [1.0; AHEAD].into(), sum: AHEAD as f64, gain: 1.0, frame: 0 }
    }
}

impl Limiter {
    pub fn run(&mut self, sound: &mut [f32]) {
        let back = 1.0 - (-1.0 / (RELEASE * RATE as f32)).exp();
        for s in sound.as_chunks_mut::<2>().0 {
            let peak = s[0].abs().max(s[1].abs());
            let wanted = if peak > CEILING { CEILING / peak } else { 1.0 };
            while self.lowest.back().is_some_and(|l| l.1 >= wanted) {
                self.lowest.pop_back();
            }
            self.lowest.push_back((self.frame, wanted));
            if self.lowest[0].0 + (AHEAD as u64) < self.frame {
                self.lowest.pop_front();
            }
            self.frame += 1;
            let low = self.lowest[0].1;
            self.gain = low.min(self.gain + (low - self.gain) * back);
            self.sum += f64::from(self.gain) - f64::from(self.gains.pop_front().unwrap_or(1.0));
            self.gains.push_back(self.gain);
            self.waiting.push_back(*s);
            let out = self.waiting.pop_front().unwrap_or_default();
            let gain = (self.sum / AHEAD as f64) as f32;
            // The average may be off by a rounding
            *s = out.map(|v| (v * gain).clamp(-CEILING, CEILING));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(level: impl Fn(u32) -> f32) -> Vec<f32> {
        (0..RATE).flat_map(|i| [(i as f32 * 0.05).sin() * level(i); 2]).collect()
    }

    #[test]
    fn what_fits_only_comes_later() {
        let sound = tone(|_| 0.9);
        let mut out = sound.clone();
        Limiter::default().run(&mut out);
        for (a, b) in sound.iter().zip(&out[AHEAD * 2..]) {
            assert!((a - b).abs() < 1e-6);
        }
    }
    #[test]
    fn a_loud_place_is_turned_down_smoothly_and_comes_back() {
        let mut out = tone(|i| if (10_000..20_000).contains(&i) { 1.8 } else { 0.5 });
        let quiet = out.clone();
        Limiter::default().run(&mut out);
        assert!(out.iter().all(|v| v.abs() <= CEILING));
        // Without being cut off: the wave keeps its shape
        let shape = (12_000..18_000).map(|i| (out[(i + AHEAD) * 2], quiet[i * 2])).filter(|(_, x)| x.abs() > 0.1);
        let ratios: Vec<f32> = shape.map(|(y, x)| y / x).collect();
        let (min, max) = ratios.iter().fold((9f32, 0f32), |(a, b), r| (a.min(*r), b.max(*r)));
        assert!(max - min < 0.02, "{min}..{max}");
        let last = out.len() - 2000;
        assert!((out[last] - quiet[last - AHEAD * 2]).abs() < 0.01);
    }
}
