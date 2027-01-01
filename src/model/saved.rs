//! The file formats of a mix and of its undo steps. Field names must not change: people's mixes are stored with them.
use super::levels::{usual, LevelName, Levels, LEVELS};
use super::{Clip, Cut, KeyTurn, Loop, Mix, TempoPoint, Track};
use crate::music::tempos::Tempos;
use serde::{Deserialize, Serialize};

pub const UNTITLED: &str = "New mix";

/// Missing or null in mixes saved by older versions
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SavedLevels {
    in_from: Option<f64>,
    in_level: Option<f64>,
    out_level: Option<f64>,
    out_to: Option<f64>,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct SavedEq {
    low: SavedLevels,
    mid: SavedLevels,
    high: SavedLevels,
}
/// What has to be known of a track to lay it out, also when its file cannot be found or nobody knows it any more
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Facts {
    bpm: f64,
    len: f64,
    key: String,
    grid: Option<f64>,
    /// The seconds of the clip are even ones by these
    #[serde(default, skip_serializing_if = "is_none")]
    tempos: Tempos,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedClip {
    pub file: String,
    pub title: String,
    pub artist: String,
    #[serde(rename = "inP")]
    from: f64,
    #[serde(rename = "outP")]
    to: f64,
    /// Bars of overlap
    ov: f64,
    swap: f64,
    #[serde(flatten)]
    volume: SavedLevels,
    #[serde(default)]
    eq: SavedEq,
    #[serde(default)]
    trimmed: bool,
    /// Not in mixes saved by older versions
    #[serde(default, skip_serializing_if = "Option::is_none")]
    track: Option<Facts>,
    #[serde(default)]
    tempo: Vec<TempoPoint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    loops: Vec<Loop>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    cuts: Vec<Cut>,
    #[serde(default, skip_serializing_if = "is_none")]
    semitones: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    turns: Vec<KeyTurn>,
    /// Decibels by hand
    #[serde(default, skip_serializing_if = "is_none")]
    gain: f64,
}

fn is_none<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// Everything about a mix that undo brings back
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub name: String,
    #[serde(default)]
    pub tempo: Option<f64>,
    pub clips: Vec<SavedClip>,
    /// Files of the tracks marked as candidates for this mix
    #[serde(default)]
    pub maybe: Vec<String>,
}
impl Default for Snapshot {
    fn default() -> Self {
        Self { name: UNTITLED.into(), tempo: None, clips: Vec::new(), maybe: Vec::new() }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub id: String,
    #[serde(flatten)]
    pub mix: Snapshot,
}

/// The grid of a track before or after it was moved by hand
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GridState {
    pub grid: Option<f64>,
    #[serde(default)]
    pub phrases: Vec<f64>,
    #[serde(default)]
    pub confidence: Option<f64>,
    #[serde(default)]
    pub corrected: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tempos: Option<Tempos>,
}
/// Grids belong to tracks, not to the mix, so a change of one goes along with its step
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GridChange {
    pub file: String,
    pub before: GridState,
    pub after: GridState,
}
/// One step back or forward
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    #[serde(with = "as_text")]
    pub mix: Snapshot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<GridChange>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub undo: Vec<Step>,
    pub redo: Vec<Step>,
}
impl History {
    pub fn move_files(&mut self, new: &impl Fn(&str) -> Option<String>) {
        for step in self.undo.iter_mut().chain(&mut self.redo) {
            step.mix.move_files(new);
            if let Some(grid) = &mut step.grid {
                grid.file = new(&grid.file).unwrap_or_else(|| std::mem::take(&mut grid.file));
            }
        }
    }
}
/// Steps hold their mix as JSON inside a text
mod as_text {
    use super::Snapshot;
    use serde::{de, ser, Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(mix: &Snapshot, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&serde_json::to_string(mix).map_err(ser::Error::custom)?)
    }
    pub fn deserialize<'a, D: Deserializer<'a>>(from: D) -> Result<Snapshot, D::Error> {
        serde_json::from_str(&String::deserialize(from)?).map_err(de::Error::custom)
    }
}

impl GridState {
    pub fn of(track: &Track) -> Self {
        Self {
            grid: track.grid,
            phrases: track.phrases.clone(),
            confidence: track.confidence,
            corrected: Some(track.corrected),
            tempos: Some(track.tempos.clone()),
        }
    }
    pub fn restore(&self, track: &mut Track) {
        if let Some(tempos) = &self.tempos {
            track.set_tempos(tempos.clone());
        }
        track.grid = self.grid;
        track.phrases.clone_from(&self.phrases);
        (track.confidence, track.corrected) = (self.confidence, self.corrected == Some(true));
    }
}

impl SavedLevels {
    fn of(levels: Levels) -> Self {
        let level = |name: LevelName| Some(levels.get(name));
        Self { in_from: level(LevelName::InFrom), in_level: level(LevelName::InLevel), out_level: level(LevelName::OutLevel), out_to: level(LevelName::OutTo) }
    }
    /// What an older version did not save stays as usual
    fn over(self, mut levels: Levels) -> Levels {
        for (name, saved) in LEVELS.into_iter().zip([self.in_from, self.in_level, self.out_level, self.out_to]) {
            levels.set(name, saved.unwrap_or(levels.get(name)));
        }
        levels
    }
}

impl Snapshot {
    pub fn of(name: &str, maybe: &[String], mix: &Mix) -> Self {
        Self { name: name.into(), tempo: mix.tempo, clips: mix.clips.iter().map(SavedClip::of).collect(), maybe: maybe.to_vec() }
    }
    /// Whether it can be laid out without the library
    pub fn knows_its_tracks(&self) -> bool {
        self.clips.iter().all(|c| c.track.is_some())
    }
    /// `new`: where a file is now, if it was moved
    pub fn move_files(&mut self, new: &impl Fn(&str) -> Option<String>) {
        let files = self.clips.iter_mut().map(|c| &mut c.file).chain(&mut self.maybe);
        files.for_each(|f| *f = new(f).unwrap_or_else(|| std::mem::take(f)));
    }
    /// Every clip keeps its place, also one that `find` does not know
    pub fn load(&self, find: impl Fn(&str) -> Option<Track>) -> Mix {
        let mut mix = Mix::default();
        mix.tempo = self.tempo;
        mix.clips = self.clips.iter().map(|s| s.load(find(&s.file), self.tempo)).collect();
        mix.layout();
        mix
    }
}
impl SavedClip {
    fn of(clip: &Clip) -> Self {
        let [low, mid, high, volume] = clip.levels.map(SavedLevels::of);
        let Track { file, title, artist, bpm, len, key, grid, guessed, tempos, .. } = clip.track.clone();
        let track = (!guessed).then_some(Facts { bpm, len, key, grid, tempos });
        let (from, to, ov, swap, trimmed, tempo) = (clip.from, clip.to, clip.overlap, clip.swap, clip.trimmed, clip.tempo.clone());
        Self {
            file,
            title,
            artist,
            track,
            from,
            to,
            ov,
            swap,
            volume,
            eq: SavedEq { low, mid, high },
            trimmed,
            tempo,
            loops: clip.loops.clone(),
            cuts: clip.cuts.clone(),
            gain: clip.volume,
            semitones: clip.semitones,
            turns: clip.turns.clone(),
        }
    }
    /// Seconds of its track, if they were saved
    pub fn track_length(&self) -> Option<f64> {
        self.track.as_ref().map(|t| t.tempos.curve(t.bpm).time_of(t.len))
    }
    /// The track as it was when the mix was saved, or else just something as long
    fn remembered(&self, tempo: Option<f64>) -> Track {
        let Facts { bpm, len, key, grid, tempos } = match self.track.clone() {
            Some(facts) => facts,
            None => Facts { bpm: tempo.unwrap_or(128.0), len: self.to, key: String::new(), grid: Some(self.from), tempos: Tempos::default() },
        };
        Track {
            file: self.file.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            bpm,
            key,
            len,
            grid,
            phrases: Vec::new(),
            confidence: None,
            corrected: false,
            loudness: None,
            tempos,
            gone: false,
            guessed: self.track.is_none(),
        }
    }
    fn load(&self, found: Option<Track>, tempo: Option<f64>) -> Clip {
        // One that is not found cannot tell its ends either
        let known = found.is_some();
        let was = self.remembered(tempo);
        let mut track = found.unwrap_or_else(|| was.clone());
        // Until it is analysed the mix knows more about it
        if track.phrases.is_empty() && track.tempos.0.is_empty() && !was.tempos.0.is_empty() {
            (track.bpm, track.len, track.grid, track.tempos) = (was.bpm, was.len, was.grid, was.tempos.clone());
        }
        let [low, mid, high, volume] = usual();
        let mut clip = Clip::new(track);
        clip.levels = [self.eq.low.over(low), self.eq.mid.over(mid), self.eq.high.over(high), self.volume.over(volume)];
        (clip.overlap, clip.swap, clip.trimmed) = (self.ov, self.swap, self.trimmed);
        clip.tempo.clone_from(&self.tempo);
        clip.loops.clone_from(&self.loops);
        clip.cuts.clone_from(&self.cuts);
        clip.set_volume(self.gain);
        clip.semitones = self.semitones;
        clip.turns.clone_from(&self.turns);
        if self.trimmed || !known {
            (clip.from, clip.to) = (self.from, self.to);
        }
        clip.count_anew(&was, self.trimmed || !known);
        clip
    }
}

#[cfg(test)]
mod tests {
    use super::super::loops::tests::mix;
    use super::*;

    #[test]
    fn a_mix_keeps_every_place_without_its_library() {
        let mut mix = mix();
        mix.set_overlap(1, 16.0);
        let saved = Snapshot::of("Set", &[], &mix);
        let places = |m: &Mix| m.clips.iter().map(|c| (c.track.file.clone(), c.from, c.to, c.start, c.end, c.overlap)).collect::<Vec<_>>();
        let only_last = |file: &str| mix.clips.iter().map(|c| c.track.clone()).find(|t| t.file == file && file == "c");
        for known in [saved.load(|_| None), saved.load(only_last)] {
            assert_eq!(places(&known), places(&mix));
            assert!(known.clips.iter().all(|c| !c.track.guessed));
            assert!(Snapshot::of("Set", &[], &known) == saved, "and saving it again loses nothing");
        }
        // Saved by an older version: as good as can be, in the same order, and it is not taken for known
        let mut old = serde_json::to_value(&saved).unwrap();
        old["tempo"] = 120.0.into();
        old["clips"].as_array_mut().unwrap().iter_mut().for_each(|c| drop(c.as_object_mut().unwrap().remove("track")));
        let old: Snapshot = serde_json::from_value(old).unwrap();
        let guessed = old.load(only_last);
        assert_eq!(places(&guessed), places(&mix));
        assert_eq!(guessed.clips.iter().map(|c| c.track.guessed).collect::<Vec<_>>(), [true, true, false]);
        assert!(!Snapshot::of("Set", &[], &guessed).knows_its_tracks());
    }
}
