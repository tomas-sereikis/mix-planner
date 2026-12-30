//! Changes of a mix that snap to the beats: transitions and cutting.
use super::{nearest, Mix, EPS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
}
/// The shortest a track may be cut to, in bars
pub(super) const SHORTEST: f64 = 8.0;

/// A transition as it was before an edit
#[derive(Clone, Copy)]
struct TransitionState {
    overlap: f64,
    swap: f64,
    on32: bool,
}

fn step(coarse: bool) -> usize {
    if coarse {
        32
    } else {
        4
    }
}

impl Mix {
    /* ---------- transitions ---------- */

    /// Puts the bass swap `x` seconds into the overlap, on the incoming track's nearest 4 beats, or 32 with `coarse`
    pub fn set_swap(&mut self, j: usize, x: f64, coarse: bool) {
        let clip = &self.clips[j];
        let (length, rate) = (self.overlap_seconds(clip), self.rate(&clip.track));
        let place = |step: usize| {
            let inside = clip.lines(step).into_iter().map(|line| (line - clip.from) / rate).filter(|v| (-0.01..=length + 0.01).contains(v));
            nearest(inside, x)
        };
        let place = if length > 0.0 { place(step(coarse)).or_else(|| place(4)) } else { None };
        self.clips[j].swap = place.map_or(0.5, |v| (v / length).clamp(0.0, 1.0));
    }
    pub fn set_overlap(&mut self, j: usize, bars: f64) {
        self.clips[j].overlap = bars;
        self.layout();
        self.set_swap(j, self.overlap_seconds(&self.clips[j]) / 2.0, false);
    }
    /// Moves clip j to start at mix second `want`, on a bar of the clip before it; `coarse`: their 32s together.
    /// If it would then end first, the end of the clip before it is cut.
    pub fn slide(&mut self, j: usize, want: f64, coarse: bool) {
        let (clip, before) = (&self.clips[j], &self.clips[j - 1]);
        let (swap, step) = (clip.swap * self.overlap_seconds(clip), step(coarse));
        let own = clip.lines(step).into_iter().find(|&line| line >= clip.from - EPS).unwrap_or(clip.from);
        let lead = (own - clip.from) / self.rate(&clip.track);
        let earliest = self.earliest(j);
        let places = before.lines(step).into_iter().map(|line| self.from_played(before, line) - lead);
        let start = nearest(places.filter(|&v| v >= earliest - 0.01 && v <= before.end + 0.01), want).unwrap_or(want.max(earliest));
        self.make_room(j, start);
        self.clips[j].overlap = ((self.clips[j - 1].end - start) / self.bar()).round().max(0.0);
        self.layout();
        let length = self.overlap_seconds(&self.clips[j]);
        self.set_swap(j, swap.min(length), false);
    }
    fn make_room(&mut self, j: usize, start: f64) {
        let clip = &self.clips[j];
        let longest = (clip.length() / self.rate(&clip.track) / self.bar() + 1e-6).floor() * self.bar();
        let excess = self.clips[j - 1].end - (start + longest);
        if excess <= EPS {
            return;
        }
        let rate = self.rate(&self.clips[j - 1].track);
        let before = &mut self.clips[j - 1];
        before.cut_at(Edge::End, before.from + before.length() - excess * rate, f64::floor);
        before.end = before.start + before.length() / rate;
        before.trimmed = true;
    }
    /// Beats by which clip j's 32 lines miss those of the clip before it, measured where the bass changes over. 0 = on the 32
    pub fn off_by(&self, j: usize) -> usize {
        let (clip, before) = (&self.clips[j], &self.clips[j - 1]);
        let swap_at = self.to_played(clip, self.swap_second(j));
        let line = nearest(clip.phrases(), swap_at).unwrap_or(swap_at);
        before.beat_of_phrase(self.to_played(before, self.from_played(clip, line)))
    }
    /// Mix second at which the bass changes over to clip j
    pub fn swap_second(&self, j: usize) -> f64 {
        let clip = &self.clips[j];
        clip.start + clip.swap * self.overlap_seconds(clip)
    }

    /* ---------- cutting ---------- */

    /// Moves one end of clip j to a played second. Its sound and the other tracks stay where they are in the mix, only
    /// the overlap changes; a neighbour comes closer only when there would be silence between them.
    pub fn trim(&mut self, j: usize, edge: Edge, to: f64, coarse: bool) {
        // The transition at that edge
        let index = if edge == Edge::Start { j } else { j + 1 };
        let changed = (index > 0 && index < self.clips.len()).then_some(index);
        let swap_at = changed.map_or(0.0, |k| self.swap_second(k));
        let line = nearest(self.clips[j].lines(step(coarse)), to).unwrap_or(to);
        let start = self.set_end(j, edge, line);
        self.clips[j].trimmed = true;
        if edge == Edge::End {
            let clip = &self.clips[j];
            self.clips[j].end = start + clip.length() / self.rate(&clip.track);
        }
        let Some(k) = changed else { return self.layout() };
        let wanted = if edge == Edge::Start { start } else { self.clips[k].start };
        self.clips[k].overlap = ((self.clips[k - 1].end - wanted) / self.bar()).round().max(0.0);
        self.layout();
        self.set_swap(k, swap_at - self.clips[k].start, false);
    }
    /// Returns the mix second at which the clip then starts, if its sound is to stay in place
    fn set_end(&mut self, j: usize, edge: Edge, line: f64) -> f64 {
        let rate = self.rate(&self.clips[j].track);
        let clip = &mut self.clips[j];
        let (bar, was, long) = (clip.track.bar(), clip.clone(), clip.length());
        let end = clip.from + long;
        if edge == Edge::Start {
            clip.cut_at(edge, line.min((end - SHORTEST * bar).max(0.0)).max(0.0), f64::round);
        } else {
            clip.cut_at(edge, line.max(clip.from + SHORTEST * bar), f64::round);
            while clip.to > clip.track.len + EPS {
                clip.to -= bar;
            }
        }
        // A loop goes by whole passes: too little may be left then
        if clip.length() < (SHORTEST * bar).min(long) - EPS {
            *clip = was;
        }
        if edge == Edge::Start {
            clip.start + (long - clip.length()) / rate
        } else {
            clip.start
        }
    }
    /// Cuts the track that plays at `second` so that it starts or ends there. In a transition the start is the incoming
    /// track's and the end the outgoing one's. Returns the clip's index, or none when too little of it would be left.
    pub fn cut(&mut self, edge: Edge, second: f64) -> Option<usize> {
        let playing: Vec<usize> = (0..self.clips.len()).filter(|&j| self.clips[j].start <= second + EPS && self.clips[j].end > second + EPS).collect();
        let j = *if edge == Edge::Start { playing.last() } else { playing.first() }?;
        let clip = &self.clips[j];
        let at = nearest(clip.lines(4), self.to_played(clip, second))?;
        let left = if edge == Edge::Start { clip.from + clip.length() - at } else { at - clip.from };
        if left < SHORTEST * clip.track.bar() - EPS {
            return None;
        }
        let transitions = [self.transition(j), self.transition(j + 1)];
        // With its neighbour playing too, everything can stay in place. Otherwise the neighbour comes along
        // with its whole transition, instead of being left with none
        let alone = playing.len() == 1 && if edge == Edge::Start { j > 0 } else { j + 1 < self.clips.len() };
        self.trim(j, edge, at, false);
        if alone {
            self.settle(j, transitions);
        }
        Some(j)
    }
    fn transition(&self, k: usize) -> TransitionState {
        match self.clips.get(k).filter(|_| k > 0) {
            Some(clip) => TransitionState { overlap: clip.overlap, swap: clip.swap, on32: clip.overlap > 0.0 && self.off_by(k) == 0 },
            None => TransitionState { overlap: 0.0, swap: 0.5, on32: false },
        }
    }
    /// Both transitions keep their length if the track is still long enough for them, otherwise they share it.
    /// A cut may fall between two 32 lines: the overlap then changes a little, so the tracks stay on the 32.
    fn settle(&mut self, j: usize, [into, out_of]: [TransitionState; 2]) {
        let bars = self.clips[j].bars();
        let first = into.overlap.min((bars / 2.0).floor().max(bars - out_of.overlap));
        if into.overlap > 0.0 {
            self.clips[j].overlap = first;
        }
        if out_of.overlap > 0.0 {
            self.clips[j + 1].overlap = out_of.overlap.min(bars - first);
        }
        self.layout();
        if into.overlap > 0.0 {
            self.align(j, into);
        }
        if out_of.overlap > 0.0 {
            self.align(j + 1, out_of);
        }
    }
    /// Finds the nearest length that puts the 32s together where the bass changes over
    fn align(&mut self, j: usize, TransitionState { swap, on32, .. }: TransitionState) {
        let wanted = self.clips[j].overlap;
        let mut fits = |bars: f64| {
            self.clips[j].overlap = bars;
            self.layout();
            self.set_swap(j, swap * self.overlap_seconds(&self.clips[j]), false);
            self.clips[j].overlap == bars && self.off_by(j) == 0
        };
        if fits(wanted) || !on32 {
            return;
        }
        for d in 1..=16 {
            for bars in [wanted + f64::from(d), wanted - f64::from(d)] {
                if bars >= wanted.min(4.0) && fits(bars) {
                    return;
                }
            }
        }
        fits(wanted);
    }
}
