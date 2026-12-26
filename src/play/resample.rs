//! From one number of frames a second to another, without changing the sound.
use rayon::prelude::*;
use std::f64::consts::PI;

/// Zero crossings of the filter on each side
const WIDTH: usize = 24;

/// Between two rates that are `up` : `down`
struct Filter {
    up: usize,
    down: usize,
    /// Input frames for one of output
    taps: usize,
    /// `taps` weights for every place an output frame may have between two of input
    weights: Vec<f32>,
}

impl Filter {
    fn new(from: u32, to: u32) -> Self {
        let gcd = |mut a: u32, mut b: u32| {
            while b > 0 {
                (a, b) = (b, a % b);
            }
            a
        };
        let g = gcd(from, to);
        let (up, down) = ((to / g) as usize, (from / g) as usize);
        // Nothing above half of the lower rate may be left, or it folds back
        let cut = 0.95 * (f64::from(to) / f64::from(from)).min(1.0);
        let half = (WIDTH as f64 / cut).ceil();
        let taps = half as usize * 2;
        let bessel = |x: f64| (1..30).fold((1.0, 1.0), |(sum, t), k| (sum + t * (x / 2.0 / f64::from(k)).powi(2), t * (x / 2.0 / f64::from(k)).powi(2))).0;
        let weight = |x: f64| {
            let sinc = if x == 0.0 { cut } else { (PI * x * cut).sin() / (PI * x) };
            sinc * bessel(9.0 * (1.0 - (x / half).powi(2)).max(0.0).sqrt()) / bessel(9.0)
        };
        let weights = (0..up)
            .flat_map(|phase| {
                let row: Vec<f64> = (0..taps).map(|k| weight(k as f64 - (half - 1.0) - phase as f64 / up as f64)).collect();
                let sum: f64 = row.iter().sum();
                row.into_iter().map(move |w| (w / sum) as f32)
            })
            .collect();
        Self { up, down, taps, weights }
    }
    /// Input frames before the one an output frame lies at
    fn before(&self) -> usize {
        self.taps / 2 - 1
    }
    fn frame(&self, phase: usize, input: &[[f32; 2]]) -> [f32; 2] {
        let row = &self.weights[phase * self.taps..][..self.taps];
        input.iter().zip(row).fold([0.0; 2], |s, (x, w)| [s[0] + x[0] * w, s[1] + x[1] * w])
    }
}

/// A whole track, interleaved stereo
pub fn whole(data: Vec<f32>, from: u32, to: u32) -> Vec<f32> {
    if from == to {
        return data;
    }
    let filter = Filter::new(from, to);
    let frames = data.len() / 2 * filter.up / filter.down;
    let mut input = vec![[0.0; 2]; filter.before()];
    input.extend_from_slice(data.as_chunks::<2>().0);
    drop(data);
    input.resize(input.len() + filter.taps, [0.0; 2]);
    let mut out = vec![0.0; frames * 2];
    out.par_chunks_mut(8192).enumerate().for_each(|(chunk, part)| {
        for (i, y) in part.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let at = (chunk * 4096 + i) * filter.down;
            *y = filter.frame(at % filter.up, &input[at / filter.up..][..filter.taps]);
        }
    });
    out
}

/// The same for sound that is still being made
pub struct Stream {
    filter: Filter,
    input: Vec<[f32; 2]>,
    /// The place of the next output frame in `input`, in 1/`up` of a frame
    at: usize,
}

impl Stream {
    pub fn new(from: u32, to: u32) -> Self {
        let filter = Filter::new(from, to);
        let mut input = Vec::with_capacity(1 << 16);
        input.resize(filter.before(), [0.0; 2]);
        Self { filter, input, at: 0 }
    }
    /// `more` makes the next frames of the input
    pub fn fill(&mut self, out: &mut [f32], mut more: impl FnMut(&mut [f32])) {
        let (up, down, taps) = (self.filter.up, self.filter.down, self.filter.taps);
        let frames = out.len() / 2;
        if frames == 0 {
            return;
        }
        let need = (self.at + (frames - 1) * down) / up + taps;
        let held = self.input.len();
        if need > held {
            self.input.resize(need, [0.0; 2]);
            more(self.input[held..].as_flattened_mut());
        }
        for y in out.as_chunks_mut::<2>().0 {
            *y = self.filter.frame(self.at % up, &self.input[self.at / up..][..taps]);
            self.at += down;
        }
        let used = (self.at / up).min(self.input.len());
        self.input.drain(..used);
        self.at -= used * up;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hertz: f64, rate: u32, frames: usize) -> Vec<f32> {
        (0..frames).flat_map(|i| [(2.0 * PI * hertz * i as f64 / f64::from(rate)).sin() as f32 * 0.5; 2]).collect()
    }
    fn worst(a: &[f32], b: &[f32]) -> f32 {
        a.iter().zip(b).skip(400).take(80_000).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn a_tone_stays_the_same_tone_in_the_same_place() {
        for (from, to) in [(48_000, 44_100), (44_100, 48_000), (96_000, 44_100), (22_050, 44_100)] {
            for hertz in [50.0, 5_000.0, 9_000.0] {
                let out = whole(tone(hertz, from, from as usize * 2), from, to);
                assert_eq!(out.len(), to as usize * 4);
                let off = worst(&out, &tone(hertz, to, to as usize * 2));
                assert!(off < 2e-4, "{hertz} Hz {from} > {to}: {off}");
            }
        }
        // Above what the lower rate can hold: gone, not folded back
        let high = whole(tone(23_500.0, 48_000, 96_000), 48_000, 44_100);
        assert!(high[2000..160_000].iter().all(|v| v.abs() < 1e-3));
    }
    #[test]
    fn piece_by_piece_is_the_same_as_the_whole() {
        let sound = tone(700.0, 44_100, 44_100);
        let expected = whole(sound.clone(), 44_100, 48_000);
        let (mut stream, mut read, mut out) = (Stream::new(44_100, 48_000), 0, vec![]);
        for size in [512, 1, 480, 333, 1024, 7].into_iter().cycle().take(100) {
            let mut piece = vec![0.0; size * 2];
            stream.fill(&mut piece, |x| {
                x.copy_from_slice(&sound[read..read + x.len()]);
                read += x.len();
            });
            out.extend(piece);
        }
        assert_eq!(out[..], expected[..out.len()]);
    }
}
