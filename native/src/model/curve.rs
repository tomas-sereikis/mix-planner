use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeedPoint {
    /// Seconds
    pub x: f64,
    pub speed: f64,
}
const FLAT: f64 = 1e-12;

fn slope(a: SpeedPoint, b: SpeedPoint) -> f64 {
    if b.x > a.x {
        (b.speed - a.speed) / (b.x - a.x)
    } else {
        0.0
    }
}
/// Time from point `a` to `x`, before point `b`
fn part(a: SpeedPoint, b: SpeedPoint, x: f64) -> f64 {
    let k = slope(a, b);
    if k.abs() < FLAT {
        (x - a.x) / a.speed
    } else {
        (k * (x - a.x) / a.speed).ln_1p() / k
    }
}

/// How fast something is played, second by second: straight lines between the points, the same speed on beyond them.
/// Two points at one place make a jump.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    points: Vec<SpeedPoint>,
    since_first: f64,
}

impl Default for Curve {
    fn default() -> Self {
        Self::new(vec![SpeedPoint { x: 0.0, speed: 1.0 }])
    }
}

impl Curve {
    /// There has to be a point
    pub fn new(points: Vec<SpeedPoint>) -> Self {
        let speed = points[0].speed;
        let same = points.iter().all(|p| (p.speed - speed).abs() < 1e-9);
        let mut curve = Self { points: if same { vec![SpeedPoint { x: 0.0, speed }] } else { points }, since_first: 0.0 };
        curve.since_first = curve.time_since_first(0.0);
        curve
    }
    pub fn points(&self) -> &[SpeedPoint] {
        &self.points
    }
    pub fn speed_at(&self, x: f64) -> f64 {
        let next = self.points.partition_point(|p| p.x <= x);
        match (next.checked_sub(1).map(|i| self.points[i]), self.points.get(next)) {
            (Some(a), Some(&b)) => a.speed + slope(a, b) * (x - a.x),
            (Some(last), None) => last.speed,
            (None, _) => self.points[0].speed,
        }
    }
    /// Time it takes to play up to `x`
    pub fn time_of(&self, x: f64) -> f64 {
        self.time_since_first(x) - self.since_first
    }
    /// What is heard after that time
    pub fn place_at(&self, time: f64) -> f64 {
        let mut left = time + self.since_first;
        let first = self.points[0];
        if left <= 0.0 {
            return first.x + left * first.speed;
        }
        for w in self.points.windows(2) {
            let whole = part(w[0], w[1], w[1].x);
            if left < whole {
                let k = slope(w[0], w[1]);
                return w[0].x + if k.abs() < FLAT { left * w[0].speed } else { w[0].speed * (k * left).exp_m1() / k };
            }
            left -= whole;
        }
        let last = self.points[self.points.len() - 1];
        last.x + left * last.speed
    }
    fn time_since_first(&self, x: f64) -> f64 {
        let first = self.points[0];
        if x <= first.x {
            return (x - first.x) / first.speed;
        }
        let mut time = 0.0;
        for w in self.points.windows(2) {
            if x < w[1].x {
                return time + part(w[0], w[1], x);
            }
            time += part(w[0], w[1], w[1].x);
        }
        let last = self.points[self.points.len() - 1];
        time + (x - last.x) / last.speed
    }
}

/// As the player reads it: one speed, or second:speed pairs. The same text is the same sound
impl fmt::Display for Curve {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let [only] = self.points[..] {
            return write!(f, "{}", only.speed);
        }
        for (i, p) in self.points.iter().enumerate() {
            write!(f, "{}{:.6}:{:.9}", if i > 0 { "," } else { "" }, p.x, p.speed)?;
        }
        Ok(())
    }
}
