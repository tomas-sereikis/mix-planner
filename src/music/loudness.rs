//! How loud a track is, by ITU-R BS.1770. In its loud parts: a long quiet break does not make a drop any softer.
use super::audio::Pcm;

/// Seconds that are taken together, and the share of the loudest of them
const WINDOW: f64 = 3.0;
const LOUDEST: f64 = 0.25;
const STEPS: usize = 10;

/// `b`, `a` of the filters that weigh a sound as the ear does: a shelf for the head, and the lows less
fn weights(rate: f64) -> [([f64; 3], [f64; 2]); 2] {
    let shape = |hertz: f64, q: f64| {
        let k = (std::f64::consts::PI * hertz / rate).tan();
        (k, k / q, 1.0 + k / q + k * k)
    };
    let poles = |(k, kq, a0): (f64, f64, f64)| [2.0 * (k * k - 1.0) / a0, (1.0 - kq + k * k) / a0];
    let head @ (k, kq, a0) = shape(1_681.974_450_955_533, 0.707_175_236_955_419_6);
    let high = 10f64.powf(3.999_843_853_973_347 / 20.0);
    let band = high.powf(0.499_666_774_154_541_6);
    let shelf = [(high + band * kq + k * k) / a0, 2.0 * (k * k - high) / a0, (high - band * kq + k * k) / a0];
    [(shelf, poles(head)), ([1.0, -2.0, 1.0], poles(shape(38.135_470_876_024_44, 0.500_327_037_323_877_3)))]
}

/// LUFS of the loudest quarter; none: too short, or silent
pub fn of_loud_parts(pcm: &Pcm) -> Option<f64> {
    let step = pcm.rate as usize / STEPS;
    let filters = weights(f64::from(pcm.rate));
    let mut z = [[[0.0f64; 2]; 2]; 2];
    let mut power = Vec::with_capacity(pcm.data.len() / 2 / step.max(1));
    for frames in pcm.data.as_chunks::<2>().0.chunks_exact(step) {
        let mut sum = 0.0;
        for frame in frames {
            for (channel, z) in frame.iter().zip(&mut z) {
                let mut x = f64::from(*channel);
                for ((b, a), z) in filters.iter().zip(z) {
                    let y = b[0] * x + z[0];
                    *z = [b[1] * x - a[0] * y + z[1], b[2] * x - a[1] * y];
                    x = y;
                }
                sum += x * x;
            }
        }
        power.push(sum / step as f64);
    }
    let window = (WINDOW * STEPS as f64) as usize;
    let mut windows: Vec<f64> = power.windows(window).map(|w| w.iter().sum::<f64>() / window as f64).collect();
    windows.sort_by(|a, b| b.total_cmp(a));
    windows.truncate((windows.len() as f64 * LOUDEST).ceil() as usize);
    let mean = windows.iter().sum::<f64>() / windows.len().max(1) as f64;
    (mean > 1e-7).then(|| 10.0 * mean.log10() - 0.691)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tone in both channels, louder in some of its seconds
    fn tone(rate: u32, level: impl Fn(u32) -> f64) -> Pcm {
        let at = |i: u32| (f64::from(i) * 997.0 * std::f64::consts::TAU / f64::from(rate)).sin() * level(i / rate);
        Pcm { rate, data: (0..rate * 40).flat_map(|i| [at(i) as f32; 2]).collect() }
    }

    #[test]
    fn a_tone_is_as_loud_as_the_standard_says() {
        for rate in [44_100, 48_000] {
            // Both channels of a full 997 Hz tone: 0 LUFS
            assert!(of_loud_parts(&tone(rate, |_| 1.0)).unwrap().abs() < 0.05);
            assert!((of_loud_parts(&tone(rate, |_| 0.5)).unwrap() + 6.02).abs() < 0.05);
        }
        // What is quiet for most of it counts by its loud part
        assert!((of_loud_parts(&tone(44_100, |s| if s < 25 { 0.05 } else { 0.5 })).unwrap() + 6.02).abs() < 0.05);
        assert_eq!(of_loud_parts(&tone(44_100, |_| 0.0)), None);
        assert_eq!(of_loud_parts(&Pcm { rate: 44_100, data: vec![0.5; 1000] }), None);
    }
}
