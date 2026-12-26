//! The file format of a mix, the same as that of the app it was made in. Field names must not change.
use super::levels::{usual, LevelName, Levels, LEVELS};
use super::{Clip, Mix, TempoPoint, Track};
use serde::{Deserialize, Serialize};

/// Missing or null in mixes saved by older versions
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SavedLevels {
    in_from: Option<f64>,
    in_level: Option<f64>,
    out_level: Option<f64>,
    out_to: Option<f64>,
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
struct SavedEq {
    low: SavedLevels,
    mid: SavedLevels,
    high: SavedLevels,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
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
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MixFile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub tempo: Option<f64>,
    pub clips: Vec<SavedClip>,
    /// Files of the tracks marked as candidates for this mix
    #[serde(default)]
    pub maybe: Vec<String>,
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

impl MixFile {
    /// Clips whose file is gone are left out and returned
    pub fn load(&self, find: impl Fn(&str) -> Option<Track>) -> (Mix, Vec<SavedClip>) {
        let mut mix = Mix::default();
        mix.tempo = self.tempo;
        let mut missing = Vec::new();
        for s in &self.clips {
            let Some(track) = find(&s.file) else {
                missing.push(s.clone());
                continue;
            };
            let [low, mid, high, volume] = usual();
            let mut clip = Clip::new(track);
            clip.levels = [s.eq.low.over(low), s.eq.mid.over(mid), s.eq.high.over(high), s.volume.over(volume)];
            (clip.overlap, clip.swap, clip.trimmed) = (s.ov, s.swap, s.trimmed);
            clip.tempo.clone_from(&s.tempo);
            if s.trimmed {
                (clip.from, clip.to) = (s.from, s.to);
            }
            mix.clips.push(clip);
        }
        mix.layout();
        (mix, missing)
    }
    /// The mix as it is now
    pub fn take(&mut self, mix: &Mix) {
        self.tempo = mix.tempo;
        self.clips = mix.clips.iter().map(SavedClip::of).collect();
    }
}
impl SavedClip {
    fn of(clip: &Clip) -> Self {
        let [low, mid, high, volume] = clip.levels.map(SavedLevels::of);
        let Track { file, title, artist, .. } = clip.track.clone();
        let (from, to, ov, swap, trimmed, tempo) = (clip.from, clip.to, clip.overlap, clip.swap, clip.trimmed, clip.tempo.clone());
        Self { file, title, artist, from, to, ov, swap, volume, eq: SavedEq { low, mid, high }, trimmed, tempo }
    }
}
