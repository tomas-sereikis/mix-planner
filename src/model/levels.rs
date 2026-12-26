use serde::{Deserialize, Serialize};

/// Low, mid, high and volume, each 0..1
pub type Gains = [f64; 4];

/// What can be faded in a transition, in the order of `Gains`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Band {
    Low,
    Mid,
    High,
    Volume,
}
pub const BANDS: [Band; 4] = [Band::Low, Band::Mid, Band::High, Band::Volume];

/// One band 0..1 on the two tracks, with a straight line between each pair
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Levels {
    /// The incoming track starts at this
    pub in_from: f64,
    /// and has reached this at the swap, where it jumps to full
    pub in_level: f64,
    /// The outgoing track drops to this at the swap
    pub out_level: f64,
    /// and ends at this
    pub out_to: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelName {
    InFrom,
    InLevel,
    OutLevel,
    OutTo,
}
pub const LEVELS: [LevelName; 4] = [LevelName::InFrom, LevelName::InLevel, LevelName::OutLevel, LevelName::OutTo];

impl LevelName {
    /// Whether it belongs to the incoming track
    pub fn is_incoming(self) -> bool {
        matches!(self, Self::InFrom | Self::InLevel)
    }
}

impl Levels {
    const fn all(level: f64) -> Self {
        Self { in_from: level, in_level: level, out_level: level, out_to: level }
    }
    pub fn get(&self, name: LevelName) -> f64 {
        match name {
            LevelName::InFrom => self.in_from,
            LevelName::InLevel => self.in_level,
            LevelName::OutLevel => self.out_level,
            LevelName::OutTo => self.out_to,
        }
    }
    pub fn set(&mut self, name: LevelName, level: f64) {
        *match name {
            LevelName::InFrom => &mut self.in_from,
            LevelName::InLevel => &mut self.in_level,
            LevelName::OutLevel => &mut self.out_level,
            LevelName::OutTo => &mut self.out_to,
        } = level;
    }
}

/// The basses change over at the swap, the volumes cross, and the rest of the EQ is left alone
pub const fn usual() -> [Levels; 4] {
    [Levels::all(0.0), Levels::all(1.0), Levels::all(1.0), Levels { in_from: 0.0, in_level: 1.0, out_level: 1.0, out_to: 0.0 }]
}

/// EQ and volume of the incoming track at `p` 0..1 of the overlap; `swap`: where the bass changes over
pub fn incoming(p: f64, swap: f64, levels: &[Levels; 4]) -> Gains {
    levels.map(|l| if p < swap { l.in_from + (l.in_level - l.in_from) * (p / swap) } else { 1.0 })
}

/// EQ and volume of the outgoing track
pub fn outgoing(p: f64, swap: f64, levels: &[Levels; 4]) -> Gains {
    let left = if swap < 1.0 { (1.0 - p) / (1.0 - swap) } else { 0.0 };
    levels.map(|l| if p < swap { 1.0 } else { l.out_to + (l.out_level - l.out_to) * left })
}
