use super::cuts::Cut;
use super::levels::{usual, Levels};
use super::loops::Loop;
use super::pitch::KeyTurn;
use super::Track;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

/// LUFS that the loud parts of every track are brought to: about what club tracks have, so that most change little
/// and the limiter has nothing to do for it
const EVEN: f64 = -5.5;
/// Decibels by which a track may be turned up or down for that, and by hand
const MATCHING: (f64, f64) = (-12.0, 6.0);
const BY_HAND: f64 = 12.0;

/// The master tempo at one place of the track; between two such places it changes evenly
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TempoPoint {
    /// Track second
    pub at: f64,
    pub bpm: f64,
}

/// A track's part in the mix. It plays track seconds `from`..`to`, stretched to the master tempo
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    /// The same in every copy of the mix, so that what plays is found again after an edit or undo
    pub id: u64,
    pub track: Track,
    pub from: f64,
    pub to: f64,
    /// Mix seconds, worked out by `Mix::layout`
    pub start: f64,
    pub end: f64,
    /// Bars shared with the clip before it
    pub overlap: f64,
    /// Where in the overlap the bass changes over, 0..1
    pub swap: f64,
    /// By band. Also those of the clip before it: the whole transition is kept with the incoming track
    pub levels: [Levels; 4],
    /// Changes of the master tempo while this track plays: they go along when it is moved
    pub tempo: Vec<TempoPoint>,
    /// In order, none over another
    pub loops: Vec<Loop>,
    /// Places that are left out: in order, over no loop
    pub cuts: Vec<Cut>,
    /// How much higher it is played, until the first of the turns
    pub semitones: i32,
    pub turns: Vec<KeyTurn>,
    /// Decibels it is turned up by hand, beside what makes it as loud as the others
    pub volume: f64,
    /// Cut by hand: a new analysis no longer moves its ends
    pub trimmed: bool,
}

impl Clip {
    pub fn new(track: Track) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let (from, to) = track.whole();
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            track,
            from,
            to,
            start: 0.0,
            end: 0.0,
            overlap: 32.0,
            swap: 0.5,
            levels: usual(),
            tempo: Vec::new(),
            loops: Vec::new(),
            cuts: Vec::new(),
            semitones: 0,
            turns: Vec::new(),
            volume: 0.0,
            trimmed: false,
        }
    }
    /// Whole bars that are played of it
    pub fn bars(&self) -> f64 {
        (self.length() / self.track.bar() + 1e-6).floor()
    }
    /// Decibels that make it as loud as the others
    pub fn matching(&self) -> f64 {
        self.track.loudness.map_or(0.0, |loud| (EVEN - loud).clamp(MATCHING.0, MATCHING.1))
    }
    /// All it is turned up or down by
    pub fn decibels(&self) -> f64 {
        self.matching() + self.volume
    }
    pub fn set_volume(&mut self, decibels: f64) {
        self.volume = decibels.clamp(-BY_HAND, BY_HAND);
    }
    pub fn covers(&self, second: f64) -> bool {
        second >= self.start && second <= self.end
    }
    pub fn use_whole(&mut self) {
        (self.from, self.to) = self.track.whole();
    }
}
