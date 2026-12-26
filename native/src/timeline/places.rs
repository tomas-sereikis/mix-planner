//! Where everything of the timeline lies, in pixels from its top left corner.
use crate::model::{Edge, LevelName, Mix};
use crate::planner::{Planner, View};

pub const RULER: f64 = 24.0;
/// Between the lanes, where the key and the 32s of a transition are shown
pub const GAP: f64 = 20.0;
const FOOT: f64 = 12.0;
/// Title line of a clip, above its waveform
pub const HEADER: f64 = 20.0;
const MIN_LANE: f64 = 40.0;
/// Room for the 32 numbers above full volume, and for the handle below silence
const TOP: f64 = 20.0;
const BOTTOM: f64 = 7.0;

/// The heights, which depend on that of the timeline alone
#[derive(Debug, Clone, Copy)]
pub struct Lanes {
    pub lane: f64,
}
impl Lanes {
    pub fn of(height: f64) -> Self {
        Self { lane: ((height - RULER - GAP - FOOT) / 2.0).max(MIN_LANE) }
    }
    pub fn top(self, j: usize) -> f64 {
        RULER + if j % 2 == 1 { self.lane + GAP } else { 0.0 }
    }
    /// Both lanes and what is between them
    pub fn both(self) -> f64 {
        self.lane * 2.0 + GAP
    }
    pub fn between(self) -> f64 {
        RULER + self.lane
    }
    /// Pixels between silence and full volume
    pub fn volume_room(self) -> f64 {
        (self.lane - HEADER - TOP - BOTTOM).max(1.0)
    }
    /// Volume as height in a clip's waveform: full at the top, silence at the bottom
    pub fn volume_y(self, j: usize, volume: f64) -> f64 {
        self.top(j) + HEADER + TOP + (1.0 - volume) * self.volume_room()
    }
}

/// Left and right edge of clip j
pub fn span(mix: &Mix, view: &View, j: usize) -> (f64, f64) {
    (view.x_of(mix.clips[j].start), view.x_of(mix.clips[j].end))
}
/// The mix second at which a level of the transition into clip j has its handle
pub fn level_second(mix: &Mix, j: usize, name: LevelName) -> f64 {
    let clip = &mix.clips[j];
    match name {
        LevelName::InFrom => clip.start,
        LevelName::InLevel | LevelName::OutLevel => mix.swap_second(j),
        LevelName::OutTo => clip.start + mix.overlap_seconds(clip),
    }
}
/// The lane of the track a level belongs to
pub fn level_clip(j: usize, name: LevelName) -> usize {
    if name.is_incoming() {
        j
    } else {
        j - 1
    }
}
pub fn edge_x((left, right): (f64, f64), edge: Edge) -> f64 {
    if edge == Edge::Start {
        left
    } else {
        right
    }
}

impl Planner {
    pub(super) fn lanes(&self) -> Lanes {
        Lanes::of(self.view.height)
    }
}
