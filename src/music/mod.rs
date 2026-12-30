//! The music itself: Traktor's collection, sound files, and what can be told from their sound.
/// Threads for work that can wait: whatever is played or drawn goes first
fn aside(threads: usize) -> Option<rayon::ThreadPool> {
    let last = |_| drop(thread_priority::set_current_thread_priority(thread_priority::ThreadPriority::Min));
    rayon::ThreadPoolBuilder::new().num_threads(threads).start_handler(last).build().ok()
}

pub mod audio;
pub mod beatgrid;
pub mod key;
pub mod library;
pub mod loudness;
pub mod repeats;
pub mod sound;
pub mod sounds;
pub mod speed;
pub mod tempo;
pub mod traktor;
pub mod unknown;
