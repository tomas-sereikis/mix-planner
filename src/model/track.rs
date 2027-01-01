use super::EPS;
use crate::music::library;
use crate::music::tempos::Tempos;
use serde::Deserialize;
use std::borrow::Cow;

/// Beats between two of the lines that everything is lined up by
pub const PHRASE: usize = 32;

/// A track with a known tempo, and its grid of beats, bars and 32-beat phrases. Its seconds are even ones: in them every beat
/// is as long as at `bpm`, also when the track changes its tempo on the way. With one tempo they are its own
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Track {
    pub file: String,
    pub title: String,
    pub artist: String,
    pub bpm: f64,
    /// Open Key, e.g. "8m"; empty when unknown
    pub key: String,
    /// The one it begins with, if there are several
    #[serde(default)]
    pub tempos: Tempos,
    pub len: f64,
    /// Second of a downbeat
    pub grid: Option<f64>,
    /// Seconds of the 32-beat lines, once analysed
    #[serde(default)]
    pub phrases: Vec<f64>,
    /// 0..1: how sure the analysis is about the 32s
    #[serde(default)]
    pub confidence: Option<f64>,
    /// The grid was moved by hand
    #[serde(default)]
    pub corrected: bool,
    /// LUFS of its loud parts, once analysed
    #[serde(default)]
    pub loudness: Option<f64>,
    /// Its file cannot be found now. It keeps its place in the mix, and is not heard
    #[serde(default)]
    pub gone: bool,
    /// Its tempo is not known yet: what stands here only holds the place
    #[serde(default)]
    pub guessed: bool,
}

impl Track {
    /// None: its tempo is not known
    pub fn of(t: &library::Track) -> Option<Self> {
        let (file, title, artist, key) = (t.file.clone(), t.title.clone(), t.artist.clone(), t.key.clone());
        let tempos = t.tempos.clone().unwrap_or_default();
        let bpm = t.bpm?;
        let (known, first) = (bpm, tempos.ends().map_or(bpm, |e| e.0));
        Some(Self {
            file,
            title,
            artist,
            bpm: first,
            key,
            len: tempos.curve(first).place_at(t.len),
            grid: t.grid.filter(|_| (known - first).abs() < 0.1),
            tempos,
            phrases: Vec::new(),
            confidence: None,
            corrected: false,
            loudness: None,
            gone: false,
            guessed: false,
        })
    }
    pub fn is_silent(&self) -> bool {
        self.gone || self.guessed
    }
    pub fn beat(&self) -> f64 {
        60.0 / self.bpm
    }
    pub fn bar(&self) -> f64 {
        4.0 * self.beat()
    }

    /// The 32 lines. Until the track is analysed they are counted from Traktor's grid
    pub fn phrases(&self) -> Cow<'_, [f64]> {
        if self.phrases.len() > 1 {
            return Cow::Borrowed(&self.phrases);
        }
        let (first, long) = (self.grid.unwrap_or(0.0), PHRASE as f64 * self.beat());
        let count = ((self.len - first) / long).floor().max(1.0) as usize;
        (0..=count).map(|i| first + i as f64 * long).collect::<Vec<_>>().into()
    }

    /// A line every `step` beats, counted from the 32 lines
    pub fn lines(&self, step: usize) -> Vec<f64> {
        let (phrases, gap) = (self.phrases(), step as f64 * self.beat());
        let mut lines = Vec::new();
        let mut x = phrases[0] - gap;
        while x >= -EPS {
            lines.push(x.max(0.0));
            x -= gap;
        }
        lines.reverse();
        for (i, &line) in phrases.iter().enumerate() {
            let end = phrases.get(i + 1).copied().unwrap_or(self.len + EPS);
            lines.push(line); // also when it falls on the very end of the file
            let mut x = line + gap;
            while x < end - 0.05 {
                lines.push(x);
                x += gap;
            }
        }
        lines
    }

    /// From the first 32 line to the last: what of the track is used unless it is cut by hand
    pub fn whole(&self) -> (f64, f64) {
        let phrases = self.phrases();
        (phrases[0].max(0.0), phrases[phrases.len() - 1].min(self.len))
    }

    /// Where a second sits: the number of its phrase (0 before the first) and the beat 0..31 in it
    pub fn position(&self, second: f64) -> (usize, usize) {
        let phrases = self.phrases();
        let after = phrases.partition_point(|&line| line <= second + EPS);
        let beat = ((second - phrases[after.saturating_sub(1)]) / self.beat() + 0.05).floor();
        (after, beat.rem_euclid(PHRASE as f64) as usize)
    }

    /// The second of its file that is heard at one of its even ones, and back
    pub fn own(&self, second: f64) -> f64 {
        self.tempos.curve(self.bpm).time_of(second)
    }
    pub fn even(&self, own: f64) -> f64 {
        self.tempos.curve(self.bpm).place_at(own)
    }

    /// A 32 begins at this second, and the beats go by it; the track is then taken as correct
    pub fn set_one(&mut self, second: f64) {
        if !self.tempos.0.is_empty() {
            return self.set_one_of_part(second);
        }
        let long = PHRASE as f64 * self.beat();
        let first = second.rem_euclid(long);
        self.phrases = (0..).map(|i| first + f64::from(i) * long).take_while(|x| *x <= self.len + EPS).collect();
        self.grid = Some(first % self.bar());
        self.confidence = Some(1.0);
        self.corrected = true;
    }
    /// Moves the 32 lines by some beats; the track is then taken as correct
    pub fn shift(&mut self, beats: f64) {
        let long = PHRASE as f64 * self.beat();
        let mut phrases: Vec<f64> = self.phrases().iter().map(|x| x + beats * self.beat()).collect();
        while phrases[0] - long >= -EPS {
            phrases.insert(0, phrases[0] - long);
        }
        while phrases[phrases.len() - 1] + long <= self.len + EPS {
            phrases.push(phrases[phrases.len() - 1] + long);
        }
        phrases.retain(|&x| x >= -EPS && x <= self.len + EPS);
        phrases.iter_mut().for_each(|x| *x = x.max(0.0));
        self.grid = phrases.first().map(|x| x % self.bar());
        self.phrases = phrases;
        self.confidence = Some(1.0);
        self.corrected = true;
    }
}
