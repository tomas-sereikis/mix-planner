//! Tempo and key of the tracks that neither Traktor nor their own tags know, measured in the background and kept.
use super::library::Track;
use super::{audio, beatgrid, key, tempo};
use crate::store;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// At once, so the computer stays usable meanwhile. Few, but not put last: on a busy computer they would never get their turn,
/// and a track cannot go into a mix without its tempo
const THREADS: usize = 2;
/// Seconds; anything shorter is a sample, not a track
const SHORTEST: f64 = 20.0;

#[derive(Serialize, Deserialize, Debug, PartialEq, Default)]
pub struct Found {
    pub bpm: Option<f64>,
    /// Open Key; empty when it cannot be told
    pub key: String,
}

impl Found {
    /// `x`: mono at SR
    pub fn listen(x: &[f32]) -> Self {
        if (x.len() as f64) < SHORTEST * f64::from(beatgrid::SR) {
            return Self::default();
        }
        Self { bpm: tempo::find(x), key: key::find(x).unwrap_or_default() }
    }
    fn kept(path: &Path) -> Option<Self> {
        serde_json::from_slice(&std::fs::read(path).ok()?).ok()
    }
}

/// Fills in what was found, if it was measured already. What was known stays
pub fn complete(t: &mut Track, kept: &Path) {
    if is_known(t) {
        return;
    }
    let Some(found) = Found::kept(kept) else { return };
    t.measured = true;
    t.bpm = t.bpm.or(found.bpm);
    if t.key.is_empty() {
        t.key = found.key;
    }
}
pub fn is_known(t: &Track) -> bool {
    t.bpm.is_some() && !t.key.is_empty()
}

#[derive(Default)]
pub struct Unknown {
    running: AtomicBool,
}

impl Unknown {
    /// Files and where to keep what is found
    pub fn measure(self: &Arc<Self>, jobs: Vec<(String, PathBuf)>) {
        if jobs.is_empty() || self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            if let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(THREADS).build() {
                // One that cannot be read stays unknown, and is tried again the next time
                pool.install(|| jobs.par_iter().for_each(|(file, kept)| drop(measure(file, kept))));
            }
            me.running.store(false, Ordering::SeqCst);
        });
    }
    pub fn busy(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

fn measure(file: &str, kept: &Path) -> Result<(), String> {
    let found = Found::listen(&audio::decode(Path::new(file))?.mono(beatgrid::SR));
    store::write_atomic(kept, &serde_json::to_vec(&found).unwrap())
}
