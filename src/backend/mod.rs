//! The files behind the app: the library with the user's own marks, saved mixes, and what the analysis found out.
//! Everything here may take a while, so it is called away from the window.
mod changing;
mod exporting;
mod library;
mod permits;
mod settings;
mod watch;
mod waves;

use crate::model::{Document, History, Track};
use crate::music::library::{cover, Track as Listed};
use crate::music::sounds::{Alike, Sounds};
use crate::music::tempos::Tempos;
use crate::music::unknown::Unknown;
use crate::music::{audio, beatgrid};
use crate::play::{Kind, Player};
use crate::store::{self, MixSummary, Store};
use changing::Changing;
use exporting::Exported;
pub use exporting::{Export, Work};
pub use library::{Collection, Library};
use permits::Permits;
use serde::{Deserialize, Serialize};
pub use settings::{Settings, Traktor};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use watch::Watch;
pub use waves::{Bands, Wave};

/// Raise when the analysis changes, so old cached results are not used
const ANALYSIS: u32 = 1;
/// The same for the measured sound
const SOUND: u32 = 1;
/// The same for a tempo and key that nobody knew
const UNKNOWN: u32 = 1;

pub struct Folders {
    pub home: PathBuf,
    /// Mixes, grid corrections and marks
    pub data: PathBuf,
    /// Anything that can be rebuilt
    pub cache: PathBuf,
}

/// Can be copied to other threads: all of them mean the same
#[derive(Clone)]
pub struct Backend(Arc<Inside>);
struct Inside {
    folders: Folders,
    settings: Mutex<Settings>,
    watch: Mutex<Watch>,
    permits: Mutex<Permits>,
    /// The library is being read
    reading: Mutex<()>,
    mixes: Store,
    exported: Mutex<Exported>,
    /// A mix is being made into a sound file
    recording: Mutex<()>,
    grids: Mutex<HashMap<String, Correction>>,
    marks: Mutex<HashMap<String, Mark>>,
    sounds: Arc<Sounds>,
    unknown: Arc<Unknown>,
    changing: Changing,
    player: Player,
    heavy: Slots,
}

/// The user's own correction of a track's 32 grid
#[derive(Clone, Serialize, Deserialize)]
struct Correction {
    grid: f64,
    phrases: Vec<f64>,
    /// Missing: it was made when nobody knew that a tempo may change
    #[serde(default)]
    tempos: Option<Tempos>,
}
/// The user's own stars and hidden tracks. Traktor's collection is never written to
#[derive(Clone, Default, Serialize, Deserialize)]
struct Mark {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stars: Option<u8>,
    #[serde(default)]
    hidden: bool,
}
pub struct Similar {
    /// Of the tracks measured so far, the most alike first
    pub alike: Vec<Alike>,
    /// More are being measured: ask again
    pub busy: bool,
}

/// Decoding takes a lot of memory, so only a few run at a time
struct Slots(Mutex<usize>, Condvar);
struct Slot<'a>(&'a Slots);
impl Slots {
    fn take(&self) -> Slot<'_> {
        let mut n = self.1.wait_while(self.0.lock().unwrap(), |n| *n == 0).unwrap();
        *n -= 1;
        Slot(self)
    }
}
impl Drop for Slot<'_> {
    fn drop(&mut self) {
        *self.0 .0.lock().unwrap() += 1;
        self.0 .1.notify_one();
    }
}

fn read<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

impl Backend {
    pub fn new(folders: Folders, output: Kind) -> Result<Self, String> {
        for kind in ["covers", "waves", "overviews", "sounds", "unknown", "folders"] {
            let dir = folders.cache.join(kind);
            std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
        }
        let tempos = folders.data.join("tempos");
        std::fs::create_dir_all(&tempos).map_err(|e| format!("Cannot create {}: {e}", tempos.display()))?;
        // Older versions kept them in the cache
        let (kept, old) = (folders.data.join("unknown"), folders.cache.join("unknown"));
        if !kept.exists() {
            std::fs::create_dir_all(&kept).map_err(|e| format!("Cannot create {}: {e}", kept.display()))?;
            for file in std::fs::read_dir(old).into_iter().flatten().flatten() {
                let _ = std::fs::copy(file.path(), kept.join(file.file_name()));
            }
        }
        Ok(Self(Arc::new(Inside {
            settings: Mutex::new(Settings::read(&folders.data.join("settings.json"), &folders.home)),
            watch: Mutex::default(),
            permits: Mutex::new(Permits::read(folders.data.join("permits.json"))),
            reading: Mutex::default(),
            mixes: Store::new(folders.data.join("mixes"))?,
            recording: Mutex::default(),
            exported: Mutex::new(Exported::read(folders.data.join("exports.json"))),
            grids: Mutex::new(read(&folders.data.join("grids.json"))),
            marks: Mutex::new(read(&folders.data.join("marks.json"))),
            folders,
            sounds: Arc::default(),
            unknown: Arc::default(),
            changing: Changing::default(),
            player: Player::new(output),
            heavy: Slots(Mutex::new(3), Condvar::new()),
        })))
    }
    pub fn player(&self) -> &Player {
        &self.0.player
    }
    pub fn home(&self) -> &Path {
        &self.0.folders.home
    }
    pub fn data(&self) -> &Path {
        &self.0.folders.data
    }
    /// Where the window keeps what it remembers
    pub fn window_file(&self) -> PathBuf {
        self.0.folders.data.join("window.json")
    }

    /* ---------- tracks ---------- */

    fn cached(&self, kind: &str, file: &str, extra: impl Hash) -> PathBuf {
        let mut h = DefaultHasher::new();
        let modified = Path::new(file).metadata().and_then(|m| m.modified()).ok();
        (file, modified, extra).hash(&mut h);
        self.0.folders.cache.join(kind).join(format!("{:016x}", h.finish()))
    }
    /// The picture as it is in the file; none: it has none
    pub fn cover(&self, file: &str) -> Option<Vec<u8>> {
        let p = self.cached("covers", file, 1);
        let bytes = std::fs::read(&p).unwrap_or_else(|_| {
            let cover = cover(Path::new(file)).unwrap_or_default();
            let _ = store::write_atomic(&p, &cover);
            cover
        });
        (!bytes.is_empty()).then_some(bytes)
    }

    fn mark(&self, file: &str, change: impl FnOnce(&mut Mark)) -> Result<(), String> {
        let mut marks = self.0.marks.lock().unwrap();
        change(marks.entry(file.to_string()).or_default());
        self.write_marks(&marks)
    }
    fn write_marks(&self, marks: &HashMap<String, Mark>) -> Result<(), String> {
        store::write_atomic(&self.0.folders.data.join("marks.json"), &serde_json::to_vec_pretty(marks).unwrap())
    }
    pub fn rate(&self, file: &str, stars: u8) -> Result<(), String> {
        self.mark(file, |m| m.stars = Some(stars.min(5)))
    }
    /// Never to be shown again, or shown as before
    pub fn hide(&self, file: &str, hidden: bool) -> Result<(), String> {
        self.mark(file, |m| m.hidden = hidden)
    }
    /// Keeps the grid of a track that was corrected by hand, or forgets the correction
    pub fn save_grid(&self, track: &Track) -> Result<(), String> {
        let mut grids = self.0.grids.lock().unwrap();
        match track.grid.filter(|_| track.corrected) {
            Some(grid) => drop(grids.insert(track.file.clone(), Correction { grid, phrases: track.phrases.clone(), tempos: Some(track.tempos.clone()) })),
            None => drop(grids.remove(&track.file)),
        }
        self.write_grids(&grids)
    }
    fn write_grids(&self, grids: &HashMap<String, Correction>) -> Result<(), String> {
        store::write_atomic(&self.0.folders.data.join("grids.json"), &serde_json::to_vec_pretty(grids).unwrap())
    }

    /// Tracks that sound like this one. The first time a library is measured in the background: ask again while `busy`
    pub fn similar(&self, this: Listed, all: Vec<Listed>) -> Result<Similar, String> {
        let job = |t: Listed| {
            let kept = self.cached("sounds", &t.file, (SOUND, t.bpm.map(f64::to_bits), t.grid.map(f64::to_bits)));
            (t, kept)
        };
        let this = job(this);
        self.0.sounds.measure_all(all.into_iter().filter(|t| t.bpm.is_some() && !t.away).map(job).collect());
        let busy = self.0.sounds.busy();
        Ok(Similar { alike: self.0.sounds.alike(&this)?, busy })
    }

    /* ---------- mixes ---------- */

    pub fn mixes(&self) -> Vec<MixSummary> {
        self.0.mixes.list()
    }
    pub fn open_mix(&self, id: &str) -> Result<(Document, History), String> {
        Ok((self.0.mixes.load(id)?, self.0.mixes.history(id)?))
    }
    pub fn save_mix(&self, mix: &Document, history: &History) -> Result<(), String> {
        self.0.mixes.save(mix, history)
    }
    /// A copy stays among the deleted ones
    pub fn delete_mix(&self, id: &str) -> Result<(), String> {
        self.0.mixes.delete(id)
    }
}

/// The sound of a track for the analysis
fn listen(file: &str) -> Result<(audio::Pcm, Vec<f32>), String> {
    let pcm = audio::decode(Path::new(file))?;
    let x = pcm.mono(beatgrid::SR);
    Ok((pcm, x))
}
