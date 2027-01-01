//! The key of a track changed: all of it, or from some places on.
use super::{nearest, Clip, Mix, EPS};
use crate::play::Pitch;
use serde::{Deserialize, Serialize};

/// Semitones up or down
pub const FARTHEST: i32 = 6;

/// From here on the track is played so many semitones higher
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct KeyTurn {
    /// Track second
    pub at: f64,
    pub semitones: i32,
}
/// A stretch of a clip in one key
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyPart {
    /// The turn it begins with; none: the start of the clip
    pub turn: Option<usize>,
    /// Played seconds
    pub from: f64,
    pub to: f64,
    pub semitones: i32,
}

/// A key on the Open Key wheel some semitones higher; one that is not known stays so
pub fn transposed(key: &str, semitones: i32) -> String {
    let digits = key.trim_end_matches(['m', 'd']);
    match digits.parse::<i32>() {
        Ok(number) => format!("{}{}", (number - 1 + 7 * semitones).rem_euclid(12) + 1, &key[digits.len()..]),
        Err(_) => key.into(),
    }
}

impl Clip {
    /// In order. Turns that were cut off sleep until the clip is made longer again
    pub fn key_parts(&self) -> Vec<KeyPart> {
        let (repeats, end) = (self.repeats(), self.from + self.length());
        let mut parts = vec![KeyPart { turn: None, from: self.from, to: end, semitones: self.semitones }];
        let mut turns: Vec<usize> = (0..self.turns.len()).filter(|&i| self.turns[i].at > self.from + EPS && self.turns[i].at < self.to - EPS).collect();
        turns.sort_by(|&a, &b| self.turns[a].at.total_cmp(&self.turns[b].at));
        for i in turns {
            let from = repeats.played(self.turns[i].at);
            if let Some(last) = parts.last_mut() {
                last.to = from;
            }
            parts.push(KeyPart { turn: Some(i), from, to: end, semitones: self.turns[i].semitones });
        }
        parts
    }
    fn semitones_at(&self, played: f64) -> i32 {
        self.key_parts().iter().rev().find(|p| p.from <= played + EPS).map_or(self.semitones, |p| p.semitones)
    }
    /// The key it is heard in at a played second
    pub fn key_at(&self, played: f64) -> String {
        transposed(&self.track.key, self.semitones_at(played))
    }
    /// The one it ends in: what comes next has to go with it
    pub fn last_key(&self) -> String {
        self.key_at(f64::INFINITY)
    }
    pub fn is_transposed(&self) -> bool {
        self.key_parts().iter().any(|p| p.semitones != 0)
    }
    /// For the player
    pub fn pitch(&self) -> Pitch {
        let parts = self.key_parts();
        if parts.iter().all(|p| p.semitones == 0) {
            return Pitch::default();
        }
        Pitch(parts.into_iter().map(|p| (p.from, p.semitones)).collect())
    }
}

impl Mix {
    /// The keys that meet where the bass changes over to clip j
    pub fn meeting_keys(&self, j: usize) -> (String, String) {
        let at = |clip: &Clip| clip.key_at(self.to_played(clip, self.swap_second(j)));
        (at(&self.clips[j - 1]), at(&self.clips[j]))
    }
    /// A place from which the key can be changed, on the nearest 4 beats. It is as before until then
    pub fn add_turn(&mut self, j: usize, second: f64) -> Option<usize> {
        let at = self.turn_place(j, second, false)?;
        let clip = &mut self.clips[j];
        if clip.turns.iter().any(|t| (t.at - at).abs() < EPS) {
            return None;
        }
        let semitones = clip.semitones_at(clip.repeats().played(at));
        clip.turns.push(KeyTurn { at, semitones });
        Some(clip.turns.len() - 1)
    }
    fn turn_place(&self, j: usize, second: f64, coarse: bool) -> Option<f64> {
        let clip = &self.clips[j];
        let (repeats, played) = (clip.repeats(), self.to_played(clip, second));
        let lines = clip.track.lines(if coarse { 32 } else { 4 }).into_iter().filter(|&l| l > clip.from + EPS && l < clip.to - EPS);
        nearest(lines.map(|l| repeats.played(l)), played).map(|p| repeats.heard(p))
    }
    pub fn move_turn(&mut self, j: usize, i: usize, second: f64, coarse: bool) {
        if let Some(at) = self.turn_place(j, second, coarse) {
            self.clips[j].turns[i].at = at;
        }
    }
    /// Of the part that begins with a turn, or of the first one
    pub fn set_semitones(&mut self, j: usize, turn: Option<usize>, semitones: i32) {
        let clip = &mut self.clips[j];
        *turn.map_or(&mut clip.semitones, |i| &mut clip.turns[i].semitones) = semitones.clamp(-FARTHEST, FARTHEST);
    }
    pub fn remove_turn(&mut self, j: usize, i: usize) {
        self.clips[j].turns.remove(i);
    }
}

#[cfg(test)]
mod tests {
    use super::super::Track;
    use super::*;

    #[test]
    fn keys_go_up_by_semitones() {
        // Gm down a semitone is F#m, up four is Bm
        assert_eq!([-1, 0, 1, 4, 12, -12].map(|s| transposed("11m", s)), ["4m", "11m", "6m", "3m", "11m", "11m"]);
        assert_eq!((transposed("1d", 2).as_str(), transposed("", 3).as_str()), ("3d", ""));
    }
    #[test]
    fn the_key_changes_from_a_turn_on() {
        let track = Track {
            file: "a".into(),
            title: "a".into(),
            artist: String::new(),
            bpm: 120.0,
            key: "11m".into(),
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
        mix.add(track, 0);
        assert!(mix.clips[0].pitch().0.is_empty());
        let i = mix.add_turn(0, 100.7).unwrap();
        assert_eq!(mix.add_turn(0, 100.2), None, "one is there");
        assert!(!mix.clips[0].is_transposed(), "nothing is heard yet");
        mix.set_semitones(0, Some(i), -1);
        assert_eq!(mix.clips[0].pitch().0, [(0.0, 0), (100.0, -1)]);
        assert_eq!((mix.clips[0].key_at(99.0).as_str(), mix.clips[0].last_key().as_str()), ("11m", "4m"));
        // It stays with the music when a loop comes before it
        mix.loop_bars(0, (40.0, 48.0));
        assert_eq!(mix.clips[0].pitch().0, [(0.0, 0), (108.0, -1)]);
        mix.move_turn(0, i, 170.0, true);
        assert_eq!(mix.clips[0].turns[i].at, 160.0);
        mix.set_semitones(0, None, 99);
        assert_eq!(mix.clips[0].key_parts()[0].semitones, FARTHEST);
        mix.trim(0, super::super::Edge::End, 100.0, false);
        assert_eq!(mix.clips[0].key_parts().len(), 1, "cut off");
    }
}
