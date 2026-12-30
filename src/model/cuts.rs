//! Places in the middle of a clip that are left out. What is before goes over into what is after within a bar or so.
use super::edit::SHORTEST;
use super::{Clip, Edge, Mix, EPS};
use crate::music::repeats::Repeat;
use serde::{Deserialize, Serialize};

/// Beats the change-over may take; one bar at first
pub const FADES: [u32; 5] = [0, 1, 4, 8, 16];
const USUAL: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cut {
    /// Track second
    pub at: f64,
    pub beats: u32,
    /// Beats of the change-over, which end at the cut
    pub fade: u32,
}

impl Clip {
    fn left_out(&self, c: &Cut) -> Repeat {
        let beat = self.track.beat();
        Repeat { from: c.at, long: f64::from(c.beats) * beat, times: 0, fade: f64::from(c.fade) * beat }
    }
    fn lies_inside(&self, c: &Cut) -> bool {
        c.at > self.from + EPS && self.left_out(c).end() < self.to - EPS
    }
    /// Those between its ends; the others sleep
    pub(super) fn whole_cuts(&self) -> Vec<Repeat> {
        self.cuts.iter().filter(|c| self.lies_inside(c)).map(|c| self.left_out(c)).collect()
    }
    /// The cuts that are heard: which it is, and the played second at which it is
    pub fn heard_cuts(&self) -> Vec<(usize, f64)> {
        let repeats = self.repeats();
        let whole = (0..self.cuts.len()).filter(|&i| self.lies_inside(&self.cuts[i]));
        whole.zip(repeats.places().filter(|(_, r)| r.is_cut())).map(|(i, (place, _))| (i, place)).collect()
    }
}

impl Mix {
    /// Leaves out what is played between two played seconds of clip j, with the loops and cuts in it.
    /// At an end of the clip that end is moved instead. Tells why not
    pub fn cut_out(&mut self, j: usize, (from, to): (f64, f64)) -> Result<(), &'static str> {
        let clip = &self.clips[j];
        let end = clip.from + clip.length();
        if clip.length() - (to - from) < SHORTEST * clip.track.bar() - EPS {
            return Err("A track keeps at least 32 beats: cut out less, or remove the track");
        }
        if from <= clip.from + EPS || to >= end - EPS {
            let (edge, at) = if from <= clip.from + EPS { (Edge::Start, to) } else { (Edge::End, from) };
            self.trim(j, edge, at, false);
            return Ok(());
        }
        let repeats = clip.repeats();
        let split = |(place, r): (f64, &Repeat)| {
            let after = place + r.whole();
            !r.is_cut() && ((from > place + EPS && from < after - EPS) || (to > place + EPS && to < after - EPS))
        };
        if repeats.places().any(split) {
            return Err("Cut out the whole loop, or none of it");
        }
        // Just inside of both, so that a cut there already is taken in
        let (mut first, mut last) = (repeats.heard(from - EPS) + EPS, repeats.heard(to + EPS) - EPS);
        if !clip.heard_cuts().iter().any(|(_, at)| (at - from).abs() < EPS) {
            first = repeats.heard(from);
        }
        if !clip.heard_cuts().iter().any(|(_, at)| (at - to).abs() < EPS) {
            last = repeats.heard(to - EPS) + EPS;
        }
        let beat = clip.track.beat();
        let new = Cut { at: first, beats: ((last - first) / beat).round() as u32, fade: USUAL };
        let clip = &mut self.clips[j];
        let inside = |at: f64, beats: u32| at < last - EPS && at + f64::from(beats) * beat > first + EPS;
        clip.loops.retain(|l| !inside(l.at, l.beats));
        clip.cuts.retain(|c| !inside(c.at, c.beats));
        let i = clip.cuts.partition_point(|c| c.at < new.at);
        clip.cuts.insert(i, new);
        self.layout();
        Ok(())
    }
    pub fn put_back(&mut self, j: usize, i: usize) {
        self.clips[j].cuts.remove(i);
        self.layout();
    }
}

#[cfg(test)]
mod tests {
    use super::super::loops::tests::mix;
    use super::*;

    #[test]
    fn a_cut_shortens_the_track_and_comes_back() {
        let before = mix();
        let mut mix = before.clone();
        mix.cut_out(0, (64.0, 80.0)).unwrap();
        assert_eq!(mix.clips[0].cuts, [Cut { at: 64.0, beats: 32, fade: 4 }]);
        assert_eq!((mix.clips[0].end, mix.total()), (before.clips[0].end - 16.0, before.total() - 16.0));
        assert_eq!((mix.to_track(&mix.clips[0], 64.0), mix.to_mix(&mix.clips[0], 100.0)), (80.0, 84.0));
        assert_eq!(mix.clips[1].overlap, before.clips[1].overlap);
        // The 32s go on over it
        assert!(mix.clips[0].phrases().windows(2).all(|w| (w[1] - w[0] - 16.0).abs() < 1e-9));
        assert_eq!(mix.off_by(1), 0);
        // One more beside it, and one around both, become one
        mix.cut_out(0, (64.0, 72.0)).unwrap();
        assert_eq!(mix.clips[0].cuts, [Cut { at: 64.0, beats: 48, fade: 4 }]);
        mix.cut_out(0, (56.0, 64.0)).unwrap();
        assert_eq!(mix.clips[0].cuts, [Cut { at: 56.0, beats: 64, fade: 4 }]);
        mix.cut_out(0, (48.0, 72.0)).unwrap();
        assert_eq!(mix.clips[0].cuts, [Cut { at: 48.0, beats: 112, fade: 4 }]);
        mix.put_back(0, 0);
        assert!(mix == before);
    }
    #[test]
    fn loops_and_ends_and_cuts() {
        let mut mix = mix();
        mix.loop_bars(0, (100.0, 108.0));
        assert!(mix.cut_out(0, (104.0, 140.0)).is_err(), "half a loop");
        assert!(mix.loop_bars(0, (40.0, 48.0)).is_some());
        mix.cut_out(0, (100.0, 140.0)).unwrap();
        assert_eq!((mix.clips[0].loops.len(), mix.clips[0].cuts[0]), (1, Cut { at: 92.0, beats: 64, fade: 4 }), "the loop goes with it");
        assert_eq!(mix.loop_bars(0, (96.0, 104.0)), None, "no loop over a cut");
        // At its ends it is a trim, and never too much
        let long = mix.clips[0].length();
        mix.cut_out(0, (0.0, 16.0)).unwrap();
        assert_eq!((mix.clips[0].from, mix.clips[0].length(), mix.clips[0].cuts.len()), (16.0, long - 16.0, 1));
        assert!(mix.cut_out(0, (20.0, 16.0 + mix.clips[0].length() - 8.0)).is_err());
        // Ending at the cut leaves nothing of what is after it
        let at = mix.clips[0].heard_cuts()[0].1;
        mix.trim(0, Edge::End, at, false);
        assert!((mix.clips[0].to - 92.0).abs() < 1e-6 && mix.clips[0].heard_cuts().is_empty(), "{}", mix.clips[0].to);
    }
}
