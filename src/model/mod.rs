//! The mix without any screen or sound.
mod changes;
mod clip;
mod cuts;
mod edit;
pub mod folders;
mod keys;
mod levels;
mod loops;
mod mix;
mod pitch;
mod saved;
pub mod search;
mod track;

pub use clip::{Clip, TempoPoint};
pub use cuts::{Cut, FADES};
pub use edit::Edge;
pub use keys::{relate, KeyRelation};
pub use levels::{incoming, outgoing, usual, Band, Gains, LevelName, Levels, BANDS, LEVELS};
pub use loops::Loop;
pub use mix::{Mix, PlacedTempo, FASTEST, SLOWEST};
pub use pitch::{transposed, KeyPart, KeyTurn, FARTHEST};
pub use saved::{Document, GridChange, GridState, History, SavedClip, Snapshot, Step, UNTITLED};
pub use track::{Track, PHRASE};

/// Seconds by which a line may miss and still count as met
pub const EPS: f64 = 0.02;

/// The value closest to `target`; the first one when two are equally close
pub fn nearest(values: impl IntoIterator<Item = f64>, target: f64) -> Option<f64> {
    values.into_iter().reduce(|best, v| if (v - target).abs() < (best - target).abs() { v } else { best })
}
