//! Tells when something changed in the music folders, once it is quiet again.
use crate::music::library::is_audio;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// A track that is being copied changes all the time
const QUIET: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Watch {
    watcher: Option<RecommendedWatcher>,
    last: Arc<Mutex<Option<Instant>>>,
    folders: Vec<PathBuf>,
    collection: Option<PathBuf>,
    seen: Vec<Option<SystemTime>>,
}

impl Watch {
    /// Watches these from now on
    pub fn over(&mut self, folders: Vec<PathBuf>, collection: Option<PathBuf>) {
        (self.folders, self.collection) = (folders, collection);
        self.seen = self.look();
        let last = self.last.clone();
        // Without a watcher the list is still read anew by its button
        self.watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
            if event.is_ok_and(|e| matters(&e)) {
                *last.lock().unwrap() = Some(Instant::now());
            }
        })
        .ok();
        if let Some(watcher) = &mut self.watcher {
            for folder in &self.folders {
                let _ = watcher.watch(folder, RecursiveMode::Recursive);
            }
        }
    }
    /// Whether the folders are there, and when the collection was written
    fn look(&self) -> Vec<Option<SystemTime>> {
        let there = self.folders.iter().map(|f| f.is_dir().then_some(SystemTime::UNIX_EPOCH));
        there.chain([self.collection.as_ref().and_then(|c| c.metadata().ok()?.modified().ok())]).collect()
    }
    pub fn changed(&mut self) -> bool {
        let now = self.look();
        if now != self.seen {
            self.seen = now;
            return true;
        }
        let mut last = self.last.lock().unwrap();
        let quiet = last.is_some_and(|at| at.elapsed() >= QUIET);
        if quiet {
            *last = None;
        }
        quiet
    }
}
/// Other programs keep small files of their own beside the music
fn matters(event: &Event) -> bool {
    let is_folder = |p: &Path| p.extension().is_none() && !p.file_name().unwrap_or_default().to_string_lossy().starts_with('.');
    !matches!(event.kind, EventKind::Access(_)) && event.paths.iter().any(|p| is_audio(p) || is_folder(p) || p.is_dir())
}
