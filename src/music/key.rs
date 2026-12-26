//! The key of a track, told from which notes are heard in it.
use super::beatgrid::{band, SR};
use super::library::pitch_key;
use std::f64::consts::TAU;
use symphonia::core::dsp::{complex::Complex, fft::Fft};

/// Notes looked at: from a low E, 41 Hz
const LOWEST: usize = 28;
const NOTES: usize = 73;
/// Where the bass and the middle end, in notes from the lowest
const REGISTERS: [usize; 2] = [20, 44];
/// Strength of the twelve notes from C in the bass, the middle and the top
pub type Pitches = [f64; 36];

/// How much each note, counted from the tonic, speaks for a minor and a major key. Learnt from 1205 tracks with a key in
/// Traktor by `examples/check_unknown`; on tracks it had not seen it says the same as Traktor for 78 of 100
#[rustfmt::skip]
const SCALES: [(bool, f64, Pitches); 2] = [
    (true, 0.12, [2.22, 0.08, -0.34, 0.10, -0.42, -0.56, -0.23, 0.31, 0.13, -0.38, -0.68, -0.24, 4.03, -1.61, -0.53, 0.85, -0.09, -1.23, -0.97, 3.58, -0.95, -1.95, 0.03, -1.16, 2.69, -1.00, 0.49, 0.27, -1.00, -0.20, -0.56, 2.00, -1.29, -1.28, 1.10, -1.23]),
    (false, 0.21, [1.46, 0.09, 0.02, -0.51, -0.10, -0.01, 0.10, 0.32, -0.36, -0.19, -0.89, 0.09, 2.49, -0.82, 0.03, -1.15, 1.75, -0.59, -0.92, 2.18, -1.06, -0.57, -1.10, -0.23, 0.92, -0.61, 0.49, -1.21, 0.95, -0.41, -0.48, 1.48, -0.89, -0.30, -0.72, 0.77]),
];

/// Open Key. `x`: mono at SR. None when there are no notes
pub fn find(x: &[f32]) -> Option<String> {
    let p = pitches(x)?;
    let fits = SCALES.iter().flat_map(|(minor, start, scale)| {
        (0..12).map(move |tonic| {
            let fit: f64 = scale.iter().enumerate().map(|(i, w)| w * p[i / 12 * 12 + (i + tonic) % 12]).sum();
            (start + fit, tonic as i32, *minor)
        })
    });
    fits.max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, tonic, minor)| pitch_key(tonic, minor))
}

/// Which notes are heard, averaged over the track and made comparable in each register
pub fn pitches(x: &[f32]) -> Option<Pitches> {
    const N: usize = 16384;
    let rate = f64::from(SR) / 2.0;
    let half: Vec<f32> = band(x, 40.0, 5000.0).into_iter().step_by(2).collect();
    let window: Vec<f32> = (0..N).map(|i| (0.5 - 0.5 * (TAU * i as f64 / N as f64).cos()) as f32).collect();
    let bin = |note: f64| (440.0 * 2f64.powf((note - 69.0) / 12.0) * N as f64 / rate).round() as usize;
    // A narrow band around each note: what lies between two notes belongs to neither
    let bins: Vec<_> = (0..NOTES).map(|i| (LOWEST + i) as f64).map(|n| bin(n - 1.0 / 6.0)..=bin(n + 1.0 / 6.0)).collect();
    let fft = Fft::new(N);
    let mut out = vec![Complex::new(0.0, 0.0); N];
    let mut heard = [0.0f64; NOTES];
    for part in half.windows(N).step_by(N / 2) {
        let input: Vec<Complex> = part.iter().zip(&window).map(|(v, w)| Complex::new(v * w, 0.0)).collect();
        fft.fft(&input, &mut out);
        let notes: Vec<f64> = bins.iter().map(|r| out[r.clone()].iter().map(|c| f64::from(c.re.hypot(c.im))).fold(0.0, f64::max)).collect();
        // A loud moment does not count for more than a quiet one
        let sum = notes.iter().sum::<f64>();
        if sum > 1e-6 {
            heard.iter_mut().zip(&notes).for_each(|(h, n)| *h += n / sum);
        }
    }
    let mut p = [0.0; 36];
    for (i, h) in heard.iter().enumerate() {
        p[REGISTERS.iter().filter(|r| i >= **r).count() * 12 + (LOWEST + i) % 12] += h.sqrt();
    }
    for register in p.as_chunks_mut::<12>().0 {
        let mean = register.iter().sum::<f64>() / 12.0;
        let spread = (register.iter().map(|v| (v - mean).powi(2)).sum::<f64>()).sqrt();
        if spread < 1e-9 {
            return None;
        }
        register.iter_mut().for_each(|v| *v = (*v - mean) / spread);
    }
    Some(p)
}
