//! What is to be played. Its seconds are real time from the start of the mix.
use crate::music::repeats::Repeats;
use crate::music::speed::SpeedCurve;

/// A second and how far low, mid, high and volume are turned up there, 0..1. Two at one second make a jump
pub type Knobs = [f64; 5];

/// Semitones by which a track is played higher, from played seconds on; empty: as it is
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pitch(pub Vec<(f64, i32)>);
impl Pitch {
    pub fn at(&self, second: f64) -> i32 {
        let next = self.0.partition_point(|p| p.0 <= second);
        self.0.get(next.saturating_sub(1)).map_or(0, |p| p.1)
    }
}

/// One track being played
#[derive(Debug, Clone)]
pub struct Part {
    pub file: String,
    /// Its seconds, and so all below, are those of what is played, repeats included
    pub repeats: Repeats,
    /// Its tempo on the way, if it changes: all seconds are even ones by it
    pub tempos: SpeedCurve,
    pub speed: SpeedCurve,
    pub pitch: Pitch,
    /// When it starts
    pub at: f64,
    /// The seconds of the track at that speed between which it plays; no end: the whole of it
    pub from: f64,
    pub to: Option<f64>,
    /// With straight lines between them; none: everything is turned up
    pub fades: Vec<Knobs>,
    /// How much it is turned up besides, 1: as it is
    pub gain: f64,
}

impl Part {
    pub fn end(&self) -> f64 {
        self.at + self.to.map_or(f64::INFINITY, |to| to - self.from)
    }
    pub fn sounds_at(&self, second: f64) -> bool {
        second >= self.at && second < self.end()
    }
    /// The second of the track, repeats included, that is heard at `second`
    fn place(&self, second: f64) -> f64 {
        self.speed.place_at(second - self.at + self.from)
    }
    pub fn is_same_sound(&self, other: &Self) -> bool {
        self.file == other.file && self.repeats == other.repeats && self.tempos == other.tempos && self.pitch == other.pitch && self.speed == other.speed
    }
    pub fn knobs(&self, second: f64) -> [f64; 4] {
        let next = self.fades.partition_point(|k| k[0] <= second);
        let (Some(a), b) = (self.fades.get(next.saturating_sub(1)), self.fades.get(next)) else {
            return [1.0, 1.0, 1.0, self.gain];
        };
        let b = b.unwrap_or(a);
        let p = if b[0] > a[0] { ((second - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0) } else { 0.0 };
        let [low, mid, high, volume] = std::array::from_fn(|i| a[i + 1] + (b[i + 1] - a[i + 1]) * p);
        [low, mid, high, volume * self.gain]
    }
}

/// Where the music goes on after an edit, so that what is heard at `second` is not interrupted.
/// Also gives the part heard and the one it became.
pub fn follow(old: &[Part], second: f64, new: &[Part]) -> (f64, Option<(usize, usize)>) {
    let heard = old.iter().enumerate().filter(|(_, p)| p.sounds_at(second));
    let moved = heard.filter_map(|(i, was)| {
        let far = |p: &Part| (p.at - was.at).abs();
        let (j, now) = new.iter().enumerate().filter(|(_, p)| p.file == was.file).min_by(|a, b| far(a.1).total_cmp(&far(b.1)))?;
        Some((now.at - now.from + now.speed.time_of(was.repeats.carry(was.place(second), &now.repeats)), i, j))
    });
    let mut first = None;
    for (to, i, j) in moved {
        if new[j].sounds_at(to) {
            return (to, Some((i, j)));
        }
        first.get_or_insert((to.clamp(new[j].at, new[j].end()), Some((i, j))));
    }
    first.unwrap_or((second, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(file: &str, speed: f64, at: f64, from: f64, to: f64) -> Part {
        Part {
            file: file.into(),
            repeats: Repeats::default(),
            tempos: Default::default(),
            speed: SpeedCurve::constant(speed),
            at,
            from,
            to: Some(to),
            fades: vec![],
            gain: 1.0,
            pitch: Default::default(),
        }
    }

    #[test]
    fn knobs_move_in_straight_lines_and_jump() {
        let mut p = part("a", 1.0, 0.0, 0.0, 100.0);
        assert_eq!(p.knobs(5.0), [1.0; 4]);
        p.fades = vec![[10.0, 0.0, 1.0, 1.0, 0.0], [20.0, 0.0, 1.0, 1.0, 0.5], [20.0, 1.0, 1.0, 1.0, 1.0]];
        assert_eq!(p.knobs(0.0), [0.0, 1.0, 1.0, 0.0]);
        assert_eq!(p.knobs(15.0), [0.0, 1.0, 1.0, 0.25]);
        assert_eq!(p.knobs(20.0), [1.0; 4]);
        assert_eq!(p.knobs(90.0), [1.0; 4]);
        p.gain = 0.5;
        assert_eq!(p.knobs(15.0), [0.0, 1.0, 1.0, 0.125]);
    }
    #[test]
    fn the_track_heard_goes_on_wherever_an_edit_puts_it() {
        let old = [part("a", 1.0, 0.0, 5.0, 105.0), part("b", 1.0, 80.0, 0.0, 100.0)];
        // Slid later, cut at its start, and slowed down
        assert_eq!(follow(&old, 30.0, &[part("a", 1.0, 12.0, 5.0, 105.0)]).0, 42.0);
        assert_eq!(follow(&old, 30.0, &[part("a", 1.0, 0.0, 10.0, 105.0)]).0, 25.0);
        let slower = follow(&old, 30.0, &[part("a", 0.5, 0.0, 10.0, 210.0)]).0;
        assert!((slower - 60.0).abs() < 1e-9);
        // In a transition the one that still plays there decides
        let (at, who) = follow(&old, 90.0, &[part("a", 1.0, 0.0, 5.0, 50.0), part("b", 1.0, 40.0, 0.0, 100.0)]);
        assert_eq!((at, who), (50.0, Some((1, 1))));
        // Removed: the same second of the mix
        assert_eq!(follow(&old, 30.0, &[part("b", 1.0, 0.0, 0.0, 100.0)]), (30.0, None));
        // The same track twice: the nearer one
        let twice = [part("a", 1.0, 300.0, 5.0, 105.0), part("a", 1.0, 1.0, 5.0, 105.0)];
        assert_eq!(follow(&old, 30.0, &twice).0, 31.0);
    }
}
