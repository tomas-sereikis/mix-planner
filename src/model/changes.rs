//! Tracks that change their tempo on the way: their grid, and the mix going along with them.
use super::{Clip, Edge, Mix, TempoPoint, Track, EPS, PHRASE};
use crate::music::tempos::Tempos;

impl Track {
    /// It lasts as long as before
    pub fn set_tempos(&mut self, tempos: Tempos) {
        let long = self.own(self.len);
        self.tempos = tempos;
        self.len = self.even(long);
    }
    /// Other tempos than were found, by the user: none, or those that were found after all. Its 32s are counted from the first one
    pub fn correct_tempos(&mut self, tempos: Tempos) {
        let first = self.phrases()[0];
        self.set_tempos(tempos);
        let long = PHRASE as f64 * self.beat();
        self.phrases = (0..).map(|i| first + f64::from(i) * long).take_while(|x| *x <= self.len + EPS).collect();
        self.grid = Some(first % self.bar());
        (self.confidence, self.corrected) = (Some(1.0), true);
    }
    /// A 32 begins at this second of a part with a tempo of its own. The other parts stay as they are on their beats
    pub(super) fn set_one_of_part(&mut self, second: f64) {
        let (beat, grid) = (self.beat(), self.grid.unwrap_or(0.0));
        let places = self.tempos.places(self.bpm);
        let part = places.iter().filter(|(from, to)| second > (from + to) / 2.0).count();
        let beats = (second - grid) / beat;
        let off = beats - beats.round();
        let mut lines = self.phrases().into_owned();
        let own_long = self.own(self.len);
        let changes = &mut self.tempos.0;
        let (mut second, long) = (second, PHRASE as f64 * beat);
        // What is between two parts gets longer or shorter by that
        if let Some(next) = changes.get_mut(part) {
            next.beats += off;
        }
        if part == 0 {
            self.grid = Some((grid + off * beat).rem_euclid(4.0 * beat));
            lines.iter_mut().for_each(|line| *line += off * beat);
        } else {
            changes[part - 1].beats -= off;
            second -= off * beat;
        }
        let places = self.tempos.places(self.bpm);
        let from = if part == 0 { 0.0 } else { places[part - 1].1 - EPS };
        let to = places.get(part).map_or(f64::INFINITY, |p| p.1 - EPS);
        self.len = self.even(own_long);
        let new = (0..).map(|i| second - ((second - from) / long).floor() * long + f64::from(i) * long).take_while(|x| *x <= self.len.min(to) + EPS);
        lines.retain(|line| *line < from || *line >= to);
        lines.extend(new);
        lines.sort_by(f64::total_cmp);
        // Two lines hardly a bar apart: the one before belongs to what was
        lines = (0..lines.len()).filter(|&i| lines.get(i + 1).is_none_or(|next| next - lines[i] > 3.5 * beat)).map(|i| lines[i]).collect();
        self.phrases = lines;
        (self.confidence, self.corrected) = (Some(1.0), true);
    }
}

impl Clip {
    /// Its track has other tempos than `old`, by which its places were counted: they stay on the same music.
    /// `ends`: those too. Tells whether anything was to do
    pub(crate) fn count_anew(&mut self, old: &Track, ends: bool) -> bool {
        let new = &self.track;
        if old.tempos == new.tempos && (new.tempos.0.is_empty() || old.bpm == new.bpm) {
            return false;
        }
        let (was, now) = (old.tempos.curve(old.bpm), new.tempos.curve(new.bpm));
        let moved = |second: f64| now.place_at(was.time_of(second));
        let places = self.loops.iter_mut().map(|l| &mut l.at).chain(self.cuts.iter_mut().map(|c| &mut c.at));
        places.chain(self.turns.iter_mut().map(|t| &mut t.at)).chain(self.tempo.iter_mut().map(|t| &mut t.at)).for_each(|at| *at = moved(*at));
        if ends {
            (self.from, self.to) = (moved(self.from), moved(self.to).min(self.track.len));
        }
        true
    }
    /// The changes of tempo that are played: the track seconds between which each is, and by how much faster it is after it
    pub fn tempo_changes(&self) -> Vec<(f64, f64, f64)> {
        let places = self.track.tempos.places(self.track.bpm);
        let all = places.into_iter().zip(&self.track.tempos.0).map(|((from, to), c)| (from, to, c.after / c.before));
        all.filter(|(from, to, _)| *from >= self.from - EPS && *to <= self.to + EPS).collect()
    }
    /// Whether the mix changes its tempo with it
    pub fn leads(&self) -> bool {
        let changes = self.tempo_changes();
        let at = |second: f64| self.tempo.iter().any(|p| (p.at - second).abs() < EPS);
        !changes.is_empty() && changes.iter().all(|(from, to, _)| at(*from) && at(*to))
    }
}

impl Mix {
    /// The tempo of the mix changes together with track j, or no longer does
    pub fn go_along(&mut self, j: usize, along: bool) {
        let changes = self.clips[j].tempo_changes();
        let inside = |at: f64| changes.iter().any(|(from, to, _)| at > from - EPS && at < to + EPS);
        self.clips[j].tempo.retain(|p| !inside(p.at));
        self.layout();
        if along {
            for (from, to, times) in changes {
                let bpm = self.bpm_at(self.to_mix(&self.clips[j], from));
                self.clips[j].tempo.extend([TempoPoint { at: from, bpm }, TempoPoint { at: to, bpm: bpm * times }]);
                self.layout();
            }
        }
    }
    /// Ends track j where its tempo begins to change. False: too little of it would be left
    pub fn end_at_change(&mut self, j: usize) -> bool {
        let clip = &self.clips[j];
        let Some((from, ..)) = clip.tempo_changes().first().copied() else { return false };
        let to = clip.repeats().played(from);
        if to - clip.from < super::edit::SHORTEST * clip.track.bar() - EPS {
            return false;
        }
        self.trim(j, Edge::End, to, false);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::loops::tests::mix;
    use super::super::{GridState, Loop, Snapshot};
    use super::*;
    use crate::music::tempos::Change;

    /// At 120 BPM: 2 s a bar, 16 s a 32. From 64 s on it goes over to 150 within 20 s
    fn changing(track: &mut Track) {
        let change = Change { from: 64.0, to: 84.0, before: track.bpm, after: track.bpm * 1.25, beats: 44.0 };
        track.set_tempos(Tempos(vec![change]));
    }

    #[test]
    fn a_clip_stays_on_its_music_when_a_change_is_found() {
        let mut mix = mix();
        let (beat, own) = (mix.clips[0].track.beat(), mix.clips[0].track.len);
        mix.clips[0].loops = vec![Loop { at: mix.clips[0].from + 16.0 * beat, beats: 4, times: 2 }];
        (mix.clips[0].trimmed, mix.clips[0].to) = (true, 120.0);
        let at = mix.clips[0].loops[0].at;
        let mut track = mix.clips[0].track.clone();
        changing(&mut track);
        assert!((track.own(track.len) - own).abs() < 1e-9 && track.len > own, "it lasts as long");
        mix.regrid(&track);
        let clip = &mix.clips[0];
        assert!((clip.loops[0].at - at).abs() < 1e-6, "before the change nothing moves");
        assert!((track.own(clip.to) - 120.0).abs() <= beat, "{}", track.own(clip.to));
        // A saved mix keeps it without its library, and with one that does not know of the change yet
        let saved = Snapshot::of("x", &[], &mix);
        let plain = {
            let mut t = track.clone();
            t.set_tempos(Tempos::default());
            t.phrases.clear();
            t
        };
        for loaded in [saved.load(|_| None), saved.load(|f| (f == plain.file).then(|| plain.clone()))] {
            assert_eq!((loaded.clips[0].from, loaded.clips[0].to, &loaded.clips[0].track.tempos), (clip.from, clip.to, &track.tempos));
        }
        // Undone: one tempo again, and the clip is where it was
        let mut steady = track.clone();
        steady.correct_tempos(Tempos::default());
        let state = GridState::of(&track);
        mix.regrid(&steady);
        assert!((mix.clips[0].to - 120.0).abs() <= 2.0 * beat);
        state.restore(&mut steady);
        assert_eq!((steady.tempos, steady.len), (track.tempos, track.len));
    }
    #[test]
    fn the_mix_goes_along() {
        let mut mix = mix();
        let mut track = mix.clips[0].track.clone();
        changing(&mut track);
        mix.regrid(&track);
        assert!(!mix.clips[0].leads());
        let bpm = mix.bpm();
        mix.go_along(0, true);
        assert!(mix.clips[0].leads());
        assert!((mix.bpm_at(mix.total()) - bpm * 1.25).abs() < 1e-6);
        // Then it is heard as it was made, whatever the grid
        let speed = mix.speed_of(&mix.clips[0]);
        let own = track.tempos.curve(track.bpm);
        for second in [10.0, 63.0, 130.0, 150.0] {
            assert!((speed.speed_at(second) / own.speed_at(second) - 1.0).abs() < 1e-6, "{second}");
        }
        mix.go_along(0, false);
        assert!(mix.tempo_points().is_empty());
        assert!(mix.end_at_change(0) && mix.clips[0].tempo_changes().is_empty());
    }
    #[test]
    fn a_kick_moves_only_its_part() {
        let mut track = mix().clips[0].track.clone();
        changing(&mut track);
        let (beat, lines) = (track.beat(), track.phrases().into_owned());
        let (from, to) = track.tempos.places(track.bpm)[0];
        // A third of a beat after one, in the second part
        let pressed = track.grid.unwrap_or(0.0) + (((to - track.grid.unwrap_or(0.0)) / beat).ceil() + 9.0 + 1.0 / 3.0) * beat;
        let own = track.own(pressed);
        let mut later = track.clone();
        later.set_one(pressed);
        let now = later.even(own);
        assert!(later.phrases.iter().any(|l| (l - now).abs() < 1e-6), "{now} {:?}", later.phrases);
        assert_eq!(later.grid, track.grid);
        assert!(lines.iter().filter(|l| **l < from).all(|l| later.phrases.iter().any(|m| (l - m).abs() < 1e-9)));
        // In the first one: the second keeps its beats
        let was = track.own(to + 8.0 * beat);
        let grid = |t: &Track, own: f64| ((t.even(own) - t.grid.unwrap_or(0.0)) / t.beat() + 0.5).rem_euclid(1.0) - 0.5;
        let mut first = track.clone();
        first.set_one(track.grid.unwrap_or(0.0) + 5.25 * beat);
        assert!((grid(&first, was) - grid(&track, was)).abs() < 1e-6);
        assert!(first.phrases.iter().any(|l| (l - track.grid.unwrap_or(0.0) - 5.25 * beat).abs() < 1e-6));
    }
}
