//! The music itself: Traktor's collection, sound files, and what can be told from their sound.
/// Threads for work that can wait. Only a few, but not put behind everything else: on a busy computer they would never get a turn
fn aside() -> Option<rayon::ThreadPool> {
    rayon::ThreadPoolBuilder::new().num_threads(2).build().ok()
}

pub mod audio;
pub mod beatgrid;
pub mod changes;
pub mod key;
pub mod library;
pub mod loudness;
pub mod repeats;
pub mod sound;
pub mod sounds;
pub mod speed;
pub mod tempo;
pub mod tempos;
pub mod traktor;
pub mod unknown;
