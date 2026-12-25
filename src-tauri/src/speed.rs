//! How fast a track is played, second by second. The UI has the same in `SpeedCurve.ts`; both must agree on where a beat falls.
use std::str::FromStr;

/// Speeds at some seconds of the track, with a straight line between them and the same speed on beyond the ends.
/// Two points at one second make a jump.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(try_from = "String")]
pub struct SpeedCurve(Vec<(f64, f64)>);

impl SpeedCurve {
    pub fn constant(speed: f64) -> Self {
        Self(vec![(0.0, speed)])
    }
    pub fn as_constant(&self) -> Option<f64> {
        let first = self.0[0].1;
        self.0.iter().all(|p| (p.1 - first).abs() < 1e-9).then_some(first)
    }
    /// Seconds it takes to play up to second `x` of the track
    pub fn duration(&self, x: f64) -> f64 {
        self.since_first(x) - self.since_first(0.0)
    }
    fn since_first(&self, x: f64) -> f64 {
        let (x0, v0) = self.0[0];
        if x <= x0 {
            return (x - x0) / v0;
        }
        let mut t = 0.0;
        for w in self.0.windows(2) {
            if x < w[1].0 {
                return t + part(w[0], w[1], x);
            }
            t += part(w[0], w[1], w[1].0);
        }
        let (last, v) = self.0[self.0.len() - 1];
        t + (x - last) / v
    }
    /// The second of the track heard after `time` seconds of playing
    pub fn place(&self, time: f64) -> f64 {
        let mut t = time + self.since_first(0.0);
        let (x0, v0) = self.0[0];
        if t <= 0.0 {
            return x0 + t * v0;
        }
        for w in self.0.windows(2) {
            let whole = part(w[0], w[1], w[1].0);
            if t < whole {
                let ((x, v), k) = (w[0], slope(w[0], w[1]));
                return x + if k.abs() < 1e-12 { t * v } else { v * (k * t).exp_m1() / k };
            }
            t -= whole;
        }
        let (last, v) = self.0[self.0.len() - 1];
        last + t * v
    }
}
fn slope(a: (f64, f64), b: (f64, f64)) -> f64 {
    if b.0 > a.0 {
        (b.1 - a.1) / (b.0 - a.0)
    } else {
        0.0
    }
}
/// Time from point `a` to second `x`, before point `b`
fn part(a: (f64, f64), b: (f64, f64), x: f64) -> f64 {
    let (d, k) = (x - a.0, slope(a, b));
    if k.abs() < 1e-12 {
        d / a.1
    } else {
        (k * d / a.1).ln_1p() / k
    }
}

/// "1.02", or "12.5:1,80:1.1" for second:speed
impl FromStr for SpeedCurve {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let number = |v: &str| v.parse::<f64>().ok().filter(|n| n.is_finite());
        let points: Option<Vec<_>> = if s.is_empty() {
            Some(vec![(0.0, 1.0)])
        } else if s.contains(':') {
            s.split(',').map(|p| p.split_once(':').and_then(|(x, v)| Some((number(x)?, number(v)?)))).collect()
        } else {
            number(s).map(|v| vec![(0.0, v)])
        };
        let good = |p: &Vec<(f64, f64)>| p.len() <= 1000 && p.iter().all(|p| (0.2..=5.0).contains(&p.1)) && p.windows(2).all(|w| w[0].0 <= w[1].0);
        points.filter(good).map(Self).ok_or_else(|| "Bad tempo".into())
    }
}

impl TryFrom<String> for SpeedCurve {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        s.parse()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        let c: SpeedCurve = "10:1,20:1.2,20:0.9,40:0.9,50:1.1".parse().unwrap();
        for i in -20..600 {
            let x = f64::from(i) / 10.0;
            assert!((c.place(c.duration(x)) - x).abs() < 1e-9, "{x}");
        }
        assert_eq!(c.duration(0.0), 0.0);
        // Against adding up small steps
        let speed = |x: f64| 1.0 + (x - 10.0) * 0.02;
        let sum: f64 = (0..100_000).map(|i| 1e-4 / speed(10.0 + (f64::from(i) + 0.5) * 1e-4)).sum();
        assert!((c.duration(20.0) - c.duration(10.0) - sum).abs() < 1e-6);
    }
    #[test]
    fn only_sensible_speeds() {
        for bad in ["x", "NaN", "0", "9", "1:1,0:1", "1:", "inf", "0:1,5:0"] {
            assert!(bad.parse::<SpeedCurve>().is_err(), "{bad}");
        }
        assert_eq!("".parse::<SpeedCurve>().unwrap().as_constant(), Some(1.0));
        assert_eq!("3:1.1,9:1.1".parse::<SpeedCurve>().unwrap().as_constant(), Some(1.1));
    }
}
