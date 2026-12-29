//! A track with places in it that repeat. It then has two times: its own seconds, and those of what is played of it.
use super::audio::Pcm;

/// By how much a line may miss the end of a repeat and still be after it
const NEAR: f64 = 0.02;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Repeat {
    /// Track second
    pub from: f64,
    pub long: f64,
    /// How often it is heard, the first time included
    pub times: u32,
}
impl Repeat {
    pub fn end(&self) -> f64 {
        self.from + self.long
    }
    /// All its passes together
    pub fn whole(&self) -> f64 {
        self.long * f64::from(self.times)
    }
    /// Seconds by which it makes the track longer
    fn more(&self) -> f64 {
        self.whole() - self.long
    }
}

/// A stretch of the track played without a jump
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    /// Played second at which it begins, and the track second heard there
    pub played: f64,
    pub from: f64,
    pub long: f64,
}
impl Piece {
    pub fn has(&self, second: f64) -> bool {
        second >= self.from - NEAR && second < self.from + self.long - NEAR
    }
    /// The played second of a track second in it
    pub fn at(&self, second: f64) -> f64 {
        self.played + second - self.from
    }
}

/// In order, none over another
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Repeats(pub Vec<Repeat>);

impl Repeats {
    pub fn more(&self) -> f64 {
        self.0.iter().map(Repeat::more).sum()
    }
    /// Each with the played second at which it begins
    pub fn places(&self) -> impl Iterator<Item = (f64, &Repeat)> {
        self.0.iter().scan(0.0, |shift, r| {
            let place = r.from + *shift;
            *shift += r.more();
            Some((place, r))
        })
    }
    /// When a track second is first heard; the end of a repeat: after all of it
    pub fn played(&self, second: f64) -> f64 {
        second + self.0.iter().filter(|r| r.end() <= second + NEAR).map(Repeat::more).sum::<f64>()
    }
    /// The track second heard at a played one
    pub fn heard(&self, played: f64) -> f64 {
        let mut shift = 0.0;
        for r in &self.0 {
            let inside = played - shift - r.from;
            if inside < 0.0 {
                break;
            }
            if inside < r.whole() {
                return r.from + inside % r.long;
            }
            shift += r.more();
        }
        played - shift
    }
    /// Where the same is heard with other repeats: in the same pass if it is still there
    pub fn carry(&self, played: f64, to: &Self) -> f64 {
        if self == to {
            return played;
        }
        let second = self.heard(played);
        let pass = self.places().find_map(|(place, r)| (place..place + r.whole()).contains(&played).then(|| (r, ((played - place) / r.long).floor())));
        let same = pass.and_then(|(was, pass)| {
            let (_, now) = to.places().find(|(_, r)| (r.from, r.long) == (was.from, was.long))?;
            Some(pass.min(f64::from(now.times - 1)) * now.long)
        });
        // The end of a repeat that is no longer there is no end
        let before: f64 = to.0.iter().filter(|r| r.end() <= second).map(Repeat::more).sum();
        second + before + same.unwrap_or(0.0)
    }
    /// What is played between two played seconds
    pub fn pieces(&self, from: f64, to: f64) -> Vec<Piece> {
        let mut pieces = Vec::new();
        let mut add = |played: f64, second: f64, end: f64| {
            let (cut, end) = ((from - played).max(0.0), (end - second).min(to - played));
            if end > cut {
                pieces.push(Piece { played: played + cut, from: second + cut, long: end - cut });
            }
        };
        let (mut second, mut shift) = (from.min(0.0), 0.0);
        for r in &self.0 {
            add(second + shift, second, r.end());
            for pass in 1..r.times {
                add(r.from + shift + f64::from(pass) * r.long, r.from, r.end());
            }
            shift += r.more();
            second = r.end();
        }
        add(second + shift, second, f64::INFINITY);
        pieces
    }
    /// The sound of the played seconds `from`..`to`. `pcm` begins at track second `first`
    pub fn lay_out(&self, pcm: &Pcm, first: f64, from: f64, to: f64) -> Pcm {
        let frame = |second: f64| (second * f64::from(pcm.rate)).round() as i64;
        let source = |at: i64| pcm.data.get(usize::try_from(at * 2).ok()?..)?.first_chunk::<2>().copied();
        // A jump is faded over 5 ms before it, so that the beat it lands on stays sharp
        let fade = i64::from(pcm.rate) / 200;
        let mut data: Vec<f32> = Vec::with_capacity(frame(to - from) as usize * 2);
        let pieces = self.pieces(from, to);
        for (i, piece) in pieces.iter().enumerate() {
            let (begin, done) = (frame(piece.from) - frame(first), (data.len() / 2) as i64);
            let long = (frame(piece.played + piece.long) - frame(from) - done).max(0);
            let next = pieces.get(i + 1).filter(|n| (n.from - piece.from - piece.long).abs() > 1e-6).map(|n| frame(n.from) - frame(first));
            for k in 0..long {
                let mut sound = source(begin + k).unwrap_or_default();
                let left = long - k;
                if let Some(before) = next.filter(|_| left <= fade).and_then(|n| source(n - left)) {
                    let share = 1.0 - left as f32 / (fade + 1) as f32;
                    sound.iter_mut().zip(before).for_each(|(y, x)| *y += (x - *y) * share);
                }
                data.extend(sound);
            }
        }
        Pcm { rate: pcm.rate, data }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two() -> Repeats {
        Repeats(vec![Repeat { from: 10.0, long: 2.0, times: 4 }, Repeat { from: 20.0, long: 4.0, times: 2 }])
    }

    #[test]
    fn both_times_go_together() {
        let r = two();
        assert_eq!(r.more(), 10.0);
        let pairs = [(5.0, 5.0), (10.0, 10.0), (11.5, 11.5), (12.0, 18.0), (20.0, 26.0), (24.0, 34.0), (30.0, 40.0)];
        for (second, played) in pairs {
            assert_eq!(r.played(second), played);
            assert_eq!(r.heard(played), second);
        }
        assert_eq!([12.0, 13.5, 17.0, 31.0].map(|p| r.heard(p)), [10.0, 11.5, 11.0, 21.0]);
        // Every played second lies in one piece, which hears the same
        let pieces = r.pieces(-1.0, 50.0);
        assert_eq!(pieces.iter().map(|p| p.long).sum::<f64>(), 51.0);
        for i in -9..490 {
            let played = f64::from(i) / 10.0 + 0.05;
            let piece = pieces.iter().find(|p| (p.played..p.played + p.long).contains(&played)).unwrap();
            assert!((piece.from + played - piece.played - r.heard(played)).abs() < 1e-9, "{played}");
        }
    }
    #[test]
    fn what_is_heard_is_found_again() {
        let (r, none) = (two(), Repeats::default());
        assert_eq!(r.carry(15.0, &none), 11.0);
        assert_eq!(r.carry(27.0, &none), 21.0);
        assert_eq!(none.carry(25.0, &r), 35.0);
        // In the third pass, with one less, and with another place before it
        let mut other = two();
        other.0[0].times = 3;
        assert_eq!(r.carry(15.0, &other), 15.0);
        assert_eq!(r.carry(17.0, &other), 15.0);
        other.0.remove(0);
        assert_eq!(r.carry(31.0, &other), 25.0);
    }
    #[test]
    fn it_sounds_as_laid_out() {
        // The sound tells its own frame
        let pcm = Pcm { rate: 1000, data: (0..30_000).flat_map(|i| [i as f32; 2]).collect() };
        let r = two();
        let whole = r.lay_out(&pcm, 0.0, 0.0, 40.0);
        assert_eq!(whole.data.len(), 80_000);
        for played in [0, 9_999, 10_000, 11_990, 12_000, 13_000, 16_000, 18_000, 26_000, 30_000, 39_999] {
            let heard = r.heard(f64::from(played) / 1000.0) * 1000.0;
            assert!((f64::from(whole.data[played as usize * 2]) - heard).abs() < 0.01, "{played}");
        }
        // A piece is the same as that place of the whole
        let piece = Pcm { rate: 1000, data: pcm.data[18_000..].to_vec() };
        assert_eq!(r.lay_out(&piece, 9.0, 13.0, 21.0).data[..], whole.data[26_000..42_000]);
    }
}
