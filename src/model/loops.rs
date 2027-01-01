//! Places of a clip that repeat, and what it is with them.
use super::{nearest, Clip, Edge, Mix, EPS, PHRASE};
use crate::music::repeats::{Repeat, Repeats};
use serde::{Deserialize, Serialize};

/// Beats of the longest one
const LONGEST: u32 = 128;
/// The most it may add, in passes; short ones a bar at a time
const MOST: u32 = 31;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Loop {
    /// Track second
    pub at: f64,
    pub beats: u32,
    /// How often it is heard, the first time included
    pub times: u32,
}
impl Loop {
    /// Passes in the least that may be added: the tracks stay on each other's bars
    fn step(self) -> u32 {
        (4 / self.beats.max(1)).max(1)
    }
    /// The nearest number of passes it can have, at least two
    pub fn with_times(self, times: f64) -> Self {
        let step = self.step();
        let more = ((times - 1.0) / f64::from(step)).round().max(1.0) as u32 * step;
        Self { times: 1 + more.min(MOST.next_multiple_of(step)), ..self }
    }
    pub fn with_beats(self, beats: f64) -> Self {
        // Whole bars, or a half or a quarter of one
        let beats = if beats < 3.0 {
            if beats < 1.5 {
                1
            } else {
                2
            }
        } else {
            (beats / 4.0).round().clamp(1.0, f64::from(LONGEST / 4)) as u32 * 4
        };
        Self { beats, ..self }.with_times(self.times.into())
    }
    /// One bar more or less, or one pass if it is longer
    pub fn longer(self, by: i32) -> Self {
        self.with_times(f64::from(self.times) + f64::from(by) * f64::from(self.step()))
    }
}

impl Clip {
    fn repeat(&self, l: &Loop) -> Repeat {
        Repeat { from: l.at, long: f64::from(l.beats) * self.track.beat(), times: l.times.max(1), fade: 0.0 }
    }
    fn is_whole(&self, l: &Loop) -> bool {
        l.at >= self.from - EPS && self.repeat(l).end() <= self.to + EPS
    }
    /// Those of its loops that lie whole between its ends; the others sleep until it is made longer again
    pub fn repeats(&self) -> Repeats {
        let mut all: Vec<Repeat> = self.loops.iter().filter(|l| self.is_whole(l)).map(|l| self.repeat(l)).chain(self.whole_cuts()).collect();
        all.sort_by(|a, b| a.from.total_cmp(&b.from));
        Repeats(all)
    }
    /// The loops that are heard: which it is, the played second at which it begins, and the length of a pass
    pub fn heard_loops(&self) -> Vec<(usize, f64, f64)> {
        let whole = (0..self.loops.len()).filter(|&i| self.is_whole(&self.loops[i]));
        whole.zip(self.repeats().places().filter(|(_, r)| !r.is_cut())).map(|(i, (place, r))| (i, place, r.long)).collect()
    }
    /// Track seconds that are played, repeats included
    pub fn length(&self) -> f64 {
        self.to - self.from + self.repeats().more()
    }
    /// The played seconds of a line every `step` beats
    pub fn lines(&self, step: usize) -> Vec<f64> {
        self.lay(self.track.lines(step), step)
    }
    pub fn phrases(&self) -> Vec<f64> {
        self.lay(self.track.phrases().into_owned(), PHRASE)
    }
    fn lay(&self, lines: Vec<f64>, step: usize) -> Vec<f64> {
        let repeats = self.repeats();
        if repeats.0.is_empty() {
            return lines;
        }
        let gap = step as f64 * self.track.beat();
        let mut played = Vec::new();
        let is_out = |line: f64| repeats.0.iter().any(|r| r.is_cut() && line > r.from - EPS && line < r.end() - EPS);
        for line in lines.into_iter().filter(|&line| !is_out(line)) {
            let first = repeats.played(line);
            played.push(first);
            // In a loop shorter than the step not every pass has one
            if let Some((place, r)) = repeats.places().find(|(place, r)| first > place - EPS && line < r.end() - EPS && line > r.from - EPS) {
                let every = (gap / r.long - 1e-6).ceil().max(1.0) * r.long;
                played.extend((1..).map(|k| first + f64::from(k) * every).take_while(|p| *p < place + r.whole() - EPS));
            }
        }
        played.sort_by(f64::total_cmp);
        // There is always one to count from
        if played.is_empty() {
            played.push(self.from);
        }
        played
    }
    /// The beat 0..31 after the last 32 line at a played second
    pub(super) fn beat_of_phrase(&self, played: f64) -> usize {
        let phrases = self.phrases();
        let after = phrases.partition_point(|&line| line <= played + EPS);
        let beat = ((played - phrases[after.saturating_sub(1)]) / self.track.beat() + 0.05).floor();
        beat.rem_euclid(PHRASE as f64) as usize
    }
    /// Moves an end to a played second. In a loop as many passes stay as `round` makes of it
    pub(super) fn cut_at(&mut self, edge: Edge, played: f64, round: fn(f64) -> f64) {
        let inside = self.heard_loops().into_iter().find(|&(i, place, long)| {
            let end = place + long * f64::from(self.loops[i].times);
            played > place + EPS && played < end - EPS
        });
        let Some((i, place, long)) = inside else {
            // An end at a cut is before what is left out
            let aside = if edge == Edge::End { EPS } else { 0.0 };
            let second = self.repeats().heard(played - aside) + aside;
            *(if edge == Edge::Start { &mut self.from } else { &mut self.to }) = second;
            return;
        };
        let it = self.loops[i];
        let passes = (played - place) / long;
        let passes = round(if edge == Edge::Start { f64::from(it.times) - passes } else { passes } + 1e-6) as u32;
        let kept = if passes > 1 { 1 + (passes - 1) / it.step() * it.step() } else { passes };
        if kept > 1 {
            self.loops[i].times = kept;
        } else {
            self.loops.remove(i);
        }
        let (start, end) = (it.at, it.at + long);
        match edge {
            Edge::Start => self.from = if kept > 0 { start } else { end },
            Edge::End => self.to = if kept > 0 { end } else { start },
        }
    }
    /// The grid was moved: they stay on the beats
    pub(super) fn settle_loops(&mut self) {
        if self.loops.is_empty() && self.cuts.is_empty() {
            return;
        }
        let beats = self.track.lines(1);
        for at in self.loops.iter_mut().map(|l| &mut l.at).chain(self.cuts.iter_mut().map(|c| &mut c.at)) {
            *at = nearest(beats.iter().copied(), *at).filter(|beat| (beat - *at).abs() > 1e-3).unwrap_or(*at);
        }
    }
    /// Whether a loop lies in the clip and over no other one that is heard but `but`
    fn has_room(&self, l: &Loop, but: Option<usize>) -> bool {
        let new = self.repeat(l);
        let free = |other: Repeat| new.end() <= other.from + EPS || new.from >= other.end() - EPS;
        self.is_whole(l)
            && self.whole_cuts().into_iter().all(free)
            && self.heard_loops().iter().all(|&(i, ..)| Some(i) == but || free(self.repeat(&self.loops[i])))
    }
    /// Puts it in its place. One that sleeps there goes
    fn put_loop(&mut self, l: Loop) -> usize {
        let new = self.repeat(&l);
        let beat = 60.0 / self.track.bpm;
        self.loops.retain(|o| new.end() <= o.at + EPS || new.from >= o.at + f64::from(o.beats) * beat - EPS);
        let i = self.loops.partition_point(|o| o.at < l.at);
        self.loops.insert(i, l);
        i
    }
}

impl Mix {
    /// The clip a loop at that mix second is meant for; in a transition the one that has the bass there
    pub fn leading(&self, second: f64) -> Option<usize> {
        let playing = |j: &usize| self.clips[*j].start <= second + EPS && self.clips[*j].end > second + EPS;
        let last = (0..self.clips.len()).rev().find(playing)?;
        let before = last.checked_sub(1).filter(|j| playing(j) && second < self.swap_second(last) - EPS);
        Some(before.unwrap_or(last))
    }
    /// The loop of clip j heard at a mix second
    pub fn loop_at(&self, j: usize, second: f64) -> Option<usize> {
        let clip = self.clips.get(j)?;
        let played = self.to_played(clip, second);
        let inside = |&(i, place, long): &(usize, f64, f64)| played > place - EPS && played < place + long * f64::from(clip.loops[i].times) - EPS;
        clip.heard_loops().into_iter().find(inside).map(|(i, ..)| i)
    }
    /// The whole bars of clip j, or its 32s with `coarse`, that two mix seconds lie in: played seconds
    pub fn bars_between(&self, j: usize, one: f64, other: f64, coarse: bool) -> Option<(f64, f64)> {
        let clip = &self.clips[j];
        let (one, other) = (self.to_played(clip, one), self.to_played(clip, other));
        let (first, last) = (clip.from - EPS, clip.from + clip.length() + EPS);
        let lines: Vec<f64> = clip.lines(if coarse { PHRASE } else { 4 }).into_iter().filter(|l| (first..=last).contains(l)).collect();
        let from = lines.partition_point(|&l| l <= one.min(other) + EPS).saturating_sub(1).min(lines.len().checked_sub(2)?);
        let to = lines.partition_point(|&l| l < one.max(other) - EPS).clamp(from + 1, lines.len() - 1);
        Some((lines[from], lines[to]))
    }
    /// Loops these bars, twice. None: there is a loop in them already
    pub fn loop_bars(&mut self, j: usize, (from, to): (f64, f64)) -> Option<usize> {
        let clip = &self.clips[j];
        let bars = ((to - from) / clip.track.bar()).round().clamp(1.0, f64::from(LONGEST / 4)) as u32;
        let new = Loop { at: clip.repeats().heard(from), beats: bars * 4, times: 2 };
        if !clip.has_room(&new, None) {
            return None;
        }
        let i = self.clips[j].put_loop(new);
        self.layout();
        Some(i)
    }
    /// Another place on the beat, length or number of passes; none: no room for it, nothing is changed
    pub fn set_loop(&mut self, j: usize, i: usize, to: Loop, coarse: bool) -> Option<usize> {
        let clip = &self.clips[j];
        let was = clip.loops[i];
        let step = match to.beats {
            _ if coarse => PHRASE,
            1 | 2 => 1,
            _ => 4,
        };
        let at = if to.at == was.at { Some(was.at) } else { nearest(clip.track.lines(step), to.at) };
        let to = at.map(|at| Loop { at, ..to }).filter(|l| clip.has_room(l, Some(i)))?;
        self.clips[j].loops.remove(i);
        let i = self.clips[j].put_loop(to);
        self.layout();
        Some(i)
    }
    pub fn remove_loop(&mut self, j: usize, i: usize) {
        self.clips[j].loops.remove(i);
        self.layout();
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::Track;
    use super::*;

    /// 120 BPM: a beat is half a second, a 32 is 16 s
    pub fn mix() -> Mix {
        let track = |file: &str| Track {
            file: file.into(),
            title: file.into(),
            artist: String::new(),
            bpm: 120.0,
            key: "1m".into(),
            len: 320.0,
            grid: Some(0.0),
            phrases: Vec::new(),
            confidence: None,
            corrected: false,
            loudness: None,
            tempos: Default::default(),
            gone: false,
            guessed: false,
        };
        let mut mix = Mix::default();
        ["a", "b", "c"].into_iter().for_each(|f| mix.add(track(f), mix.clips.len()));
        mix
    }

    #[test]
    fn a_loop_makes_room_and_the_rest_moves_along() {
        let before = mix();
        let mut mix = before.clone();
        // Before the bass is handed over the loop is the outgoing track's
        let at = before.clips[1].start + 5.0;
        assert_eq!((mix.leading(at), mix.leading(before.swap_second(1) + 1.0)), (Some(0), Some(1)));
        let bars = mix.bars_between(0, 267.0, 260.5, false).unwrap();
        assert_eq!(bars, (260.0, 268.0));
        assert_eq!(mix.bars_between(0, 260.5, 260.5, false), Some((260.0, 262.0)));
        assert_eq!(mix.bars_between(0, 260.5, 275.0, true), Some((256.0, 288.0)));
        let i = mix.loop_bars(0, bars).unwrap();
        assert_eq!(mix.clips[0].loops[i], Loop { at: 260.0, beats: 16, times: 2 });
        assert_eq!(mix.set_loop(0, i, mix.clips[0].loops[i].with_times(4.0), false), Some(0));
        assert_eq!(mix.clips[0].end, before.clips[0].end + 24.0);
        assert_eq!(mix.total(), before.total() + 24.0);
        assert_eq!(mix.clips[1].overlap, before.clips[1].overlap);
        assert_eq!((mix.to_track(&mix.clips[0], 270.0), mix.to_mix(&mix.clips[0], 268.0)), (262.0, 292.0));
        assert_eq!((mix.loop_at(0, 291.0), mix.loop_at(0, 292.0), mix.loop_at(0, 259.0)), (Some(0), None, None));
        // Not over another one, and not beyond the end
        assert_eq!(mix.loop_bars(0, (276.0, 300.0)), None);
        assert_eq!(mix.loop_bars(0, (292.0, 300.0)).map(|k| mix.clips[0].loops[k].at), Some(268.0));
        assert_eq!(mix.set_loop(0, 0, Loop { at: 268.0, beats: 16, times: 2 }, false), None);
        mix.remove_loop(0, 1);
        mix.remove_loop(0, 0);
        assert!(mix == before);
    }
    #[test]
    fn short_loops_add_whole_bars() {
        let l = Loop { at: 0.0, beats: 1, times: 2 }.with_times(2.0);
        assert_eq!((l.times, l.longer(1).times, l.longer(-1).times, l.with_times(99.0).times), (5, 9, 5, 33));
        assert_eq!(l.with_beats(2.2).times, 5);
        assert_eq!([12.0, 6.0, 3.0, 1.0, 999.0].map(|b| l.with_beats(b).beats), [12, 8, 4, 1, 128]);
        assert_eq!(l.with_beats(16.0).longer(-9).times, 2);
        assert_eq!(l.with_beats(16.0).with_times(99.0).times, 32);
    }
    #[test]
    fn cuts_take_whole_passes() {
        let mut mix = mix();
        let i = mix.loop_bars(1, (200.0, 208.0)).unwrap();
        mix.set_loop(1, i, mix.clips[1].loops[i].with_times(4.0), false);
        let whole = mix.clone();
        // Two and a bit of its passes stay
        mix.trim(1, Edge::End, 217.0, false);
        assert_eq!((mix.clips[1].loops[0].times, mix.clips[1].to), (2, 208.0));
        assert_eq!(mix.clips[1].end - mix.clips[1].start, 216.0);
        mix.clone_from(&whole);
        mix.trim(1, Edge::End, 201.0, false);
        assert_eq!((mix.clips[1].length(), mix.clips[1].to), (200.0, 200.0));
        mix.clone_from(&whole);
        mix.trim(1, Edge::Start, 208.0, false);
        assert_eq!((mix.clips[1].loops[0].times, mix.clips[1].from), (3, 200.0));
        // Cut before it, it sleeps, and comes back
        mix.clone_from(&whole);
        mix.trim(1, Edge::End, 160.0, false);
        assert_eq!((mix.clips[1].length(), mix.clips[1].loops.len()), (160.0, 1));
        mix.trim(1, Edge::End, 240.0, false);
        assert_eq!(mix.clips[1].length(), 264.0);
        // Everything still lies on the bars
        mix.slide(2, mix.clips[2].start - 60.0, false);
        let into = mix.to_played(&mix.clips[1], mix.clips[2].start);
        assert!((into / 2.0 - (into / 2.0).round()).abs() < 1e-6, "{into}");
    }
    #[test]
    fn tempo_changes_stay_with_the_music() {
        let mut mix = mix();
        mix.loop_bars(0, (64.0, 72.0));
        mix.add_tempo(80.0);
        assert_eq!((mix.clips[0].tempo[0].at, mix.tempo_points()[0].second), (72.0, 80.0));
        mix.remove_loop(0, 0);
        assert_eq!(mix.tempo_points()[0].second, 72.0);
    }
}
