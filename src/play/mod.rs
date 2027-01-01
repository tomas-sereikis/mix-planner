//! What is heard. The planner sends a score, everything after that happens here:
//! `player` loads the tracks, `mixer` lays them over each other, `output` hands the result to the sound card.
mod eq;
mod limiter;
mod mixer;
mod output;
mod player;
mod prepared;
mod record;
mod resample;
mod score;
mod way;

pub use output::Kind;
pub use player::{Player, Request, Start, Status};
pub use record::record;
pub use score::{Part, Pitch};

/// Frames a second of everything that is mixed. Tracks and a sound card that differ are converted
pub const RATE: u32 = 44_100;
