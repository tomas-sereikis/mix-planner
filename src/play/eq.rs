//! The three EQ knobs and the volume of a track.
use super::RATE;
use std::f64::consts::{SQRT_2, TAU};

/// The knobs are read and the filters set once in so many frames
pub const BLOCK: usize = 32;
/// Share of the way to a new setting in every block: about 5 ms, so a jump does not click
const GLIDE: f64 = 0.15;

/// A knob as decibels: 1 is untouched, 0 is out
fn decibels(knob: f64) -> f64 {
    if knob >= 0.99 {
        0.0
    } else {
        (40.0 * (knob - 1.0)).max(-40.0)
    }
}

/// Second-order filter for two channels, by the RBJ cookbook
#[derive(Clone, Copy)]
struct Filter {
    kind: Kind,
    sin: f64,
    cos: f64,
    gain: f64,
    b: [f64; 3],
    a: [f64; 2],
    z: [[f64; 2]; 2],
}
#[derive(Clone, Copy)]
enum Kind {
    LowShelf,
    Peak,
    HighShelf,
}

impl Filter {
    fn new(kind: Kind, hertz: f64) -> Self {
        let (sin, cos) = (TAU * hertz / f64::from(RATE)).sin_cos();
        Self { kind, sin, cos, gain: 0.0, b: [1.0, 0.0, 0.0], a: [0.0; 2], z: [[0.0; 2]; 2] }
    }
    fn set(&mut self, gain: f64) {
        if (gain - self.gain).abs() < 1e-3 && (gain != 0.0 || self.gain == 0.0) {
            return;
        }
        self.gain = gain;
        let (a, c) = (10f64.powf(gain / 40.0), self.cos);
        let shelf = |c: f64, sign: f64| {
            let s = a.sqrt() * self.sin * SQRT_2;
            let (p, m) = (a + 1.0, a - 1.0);
            ([a * (p - m * c + s), sign * 2.0 * a * (m - p * c), a * (p - m * c - s)], [p + m * c + s, sign * -2.0 * (m + p * c), p + m * c - s])
        };
        let (b, d) = match self.kind {
            Kind::LowShelf => shelf(c, 1.0),
            // The low shelf mirrored in frequency
            Kind::HighShelf => shelf(-c, -1.0),
            Kind::Peak => {
                let al = self.sin / 2.0 / 0.7;
                ([1.0 + al * a, -2.0 * c, 1.0 - al * a], [1.0 + al / a, -2.0 * c, 1.0 - al / a])
            }
        };
        self.b = b.map(|v| v / d[0]);
        self.a = [d[1] / d[0], d[2] / d[0]];
    }
    fn run(&mut self, x: f64, channel: usize) -> f64 {
        let z = &mut self.z[channel];
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

#[derive(Clone, Copy)]
pub struct Eq {
    filters: [Filter; 3],
    volume: f64,
    /// Nothing went through it yet: the knobs are taken as they are
    fresh: bool,
}

impl Default for Eq {
    fn default() -> Self {
        let filters = [Filter::new(Kind::LowShelf, 180.0), Filter::new(Kind::Peak, 1000.0), Filter::new(Kind::HighShelf, 3000.0)];
        Self { filters, volume: 0.0, fresh: true }
    }
}

impl Eq {
    /// Adds up to a `BLOCK` of a track to `out`
    pub fn add(&mut self, input: &[f32], knobs: [f64; 4], out: &mut [f32]) {
        let glide = if std::mem::take(&mut self.fresh) { 1.0 } else { GLIDE };
        for (filter, knob) in self.filters.iter_mut().zip(knobs) {
            filter.set(filter.gain + (decibels(knob) - filter.gain) * glide);
        }
        let from = if glide < 1.0 { self.volume } else { knobs[3] };
        self.volume = from + (knobs[3] - from) * glide;
        let step = (self.volume - from) / (input.len() / 2).max(1) as f64;
        for (i, (x, y)) in input.as_chunks::<2>().0.iter().zip(out.as_chunks_mut::<2>().0).enumerate() {
            let volume = from + step * i as f64;
            for channel in 0..2 {
                let sound = self.filters.iter_mut().fold(f64::from(x[channel]), |s, f| f.run(s, channel));
                y[channel] += (sound * volume) as f32;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Loudness of a tone after the EQ, in decibels
    fn through(hertz: f64, knobs: [f64; 4]) -> f64 {
        let tone: Vec<f32> = (0..RATE).flat_map(|i| [(TAU * hertz * f64::from(i) / f64::from(RATE)).sin() as f32; 2]).collect();
        let (mut eq, mut out) = (Eq::default(), vec![0.0; tone.len()]);
        for (x, y) in tone.chunks(BLOCK * 2).zip(out.chunks_mut(BLOCK * 2)) {
            eq.add(x, knobs, y);
        }
        let loud = |x: &[f32]| x[RATE as usize..].iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
        10.0 * (loud(&out) / loud(&tone)).log10()
    }

    #[test]
    fn a_knob_takes_out_its_own_band_only() {
        for hertz in [40.0, 1000.0, 12_000.0] {
            assert!(through(hertz, [1.0; 4]).abs() < 1e-6, "all up changes nothing");
        }
        assert!(through(40.0, [0.0, 1.0, 1.0, 1.0]) < -35.0);
        assert!(through(3000.0, [0.0, 1.0, 1.0, 1.0]).abs() < 0.5);
        assert!(through(1000.0, [1.0, 0.0, 1.0, 1.0]) < -35.0);
        assert!(through(14_000.0, [1.0, 1.0, 0.0, 1.0]) < -35.0);
        assert!(through(200.0, [1.0, 1.0, 0.0, 1.0]).abs() < 0.5);
        assert!((through(1000.0, [1.0, 1.0, 1.0, 0.5]) + 6.02).abs() < 0.01);
    }
}
