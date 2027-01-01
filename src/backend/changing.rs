//! Which tracks of the library change their tempo on the way, found out one by one in the background and kept.
use super::{listen, Backend};
use crate::music::changes;
use crate::music::tempos::Tempos;
use crate::store;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Raise when they are found in another way
const TEMPOS: u32 = 1;

#[derive(Default)]
pub struct Changing {
    running: AtomicBool,
    /// Looked at since somebody asked
    found: Mutex<Vec<(String, Tempos)>>,
}

impl Backend {
    fn kept_tempos(&self, file: &str) -> PathBuf {
        self.0.folders.data.join("tempos").join(self.cached("tempos", file, TEMPOS).file_name().unwrap_or_default())
    }
    /// None: nobody has looked yet
    pub(super) fn known_tempos(&self, file: &str) -> Option<Tempos> {
        serde_json::from_slice(&std::fs::read(self.kept_tempos(file)).ok()?).ok()
    }
    /// `x`: how it sounds, `known`: its tempo and the second of a downbeat
    pub(super) fn tempos_of(&self, file: &str, x: &[f32], known: Option<(f64, f64)>) -> Tempos {
        self.known_tempos(file).unwrap_or_else(|| {
            let tempos = changes::find(x, known);
            // Without it they are found again the next time
            let _ = store::write_atomic(&self.kept_tempos(file), &serde_json::to_vec(&tempos).unwrap());
            tempos
        })
    }
    /// Looks through these files, one at a time: it is not urgent
    pub fn look_for_changes(&self, files: Vec<(String, Option<(f64, f64)>)>) {
        if files.is_empty() || self.0.changing.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            for (file, known) in files {
                let tempos = me.known_tempos(&file).or_else(|| Some(me.tempos_of(&file, &listen(&file).ok()?.1, known)));
                if let Some(tempos) = tempos {
                    me.0.changing.found.lock().unwrap().push((file, tempos));
                }
            }
            me.0.changing.running.store(false, Ordering::SeqCst);
        });
    }
    /// What was found since the last time, and whether it goes on
    pub fn found_changes(&self) -> (Vec<(String, Tempos)>, bool) {
        let busy = self.0.changing.running.load(Ordering::SeqCst);
        (std::mem::take(&mut *self.0.changing.found.lock().unwrap()), busy)
    }
}
