//! The file formats of a mix and of its undo steps. Field names must not change: people's mixes are stored with them.
use super::levels::{usual, LevelName, Levels, LEVELS};
use super::{Clip, Cut, KeyTurn, Loop, Mix, TempoPoint, Track};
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
        Self { grid: track.grid, phrases: track.phrases.clone(), confidence: track.confidence, corrected: Some(track.corrected) }
    }
    pub fn restore(&self, track: &mut Track) {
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
    /// `new`: where a file is now, if it was moved
    pub fn move_files(&mut self, new: &impl Fn(&str) -> Option<String>) {
        let files = self.clips.iter_mut().map(|c| &mut c.file).chain(&mut self.maybe);
        files.for_each(|f| *f = new(f).unwrap_or_else(|| std::mem::take(f)));
    }
    /// Clips whose file is gone are left out and returned
    pub fn load(&self, find: impl Fn(&str) -> Option<Track>) -> (Mix, Vec<SavedClip>) {
        let mut mix = Mix::default();
        mix.tempo = self.tempo;
        let mut missing = Vec::new();
        for s in &self.clips {
            match find(&s.file) {
                Some(track) => mix.clips.push(s.load(track)),
                None => missing.push(s.clone()),
            }
        }
        mix.layout();
        (mix, missing)
    }
}
impl SavedClip {
    fn of(clip: &Clip) -> Self {
        let [low, mid, high, volume] = clip.levels.map(SavedLevels::of);
        let Track { file, title, artist, .. } = clip.track.clone();
        let (from, to, ov, swap, trimmed, tempo) = (clip.from, clip.to, clip.overlap, clip.swap, clip.trimmed, clip.tempo.clone());
        Self {
            file,
            title,
            artist,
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
    fn load(&self, track: Track) -> Clip {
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
        if self.trimmed {
            (clip.from, clip.to) = (self.from, self.to);
        }
        clip
    }
}
