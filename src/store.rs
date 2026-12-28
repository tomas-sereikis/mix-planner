//! Mixes on disk, one JSON file each. Writes are atomic; a deleted mix is moved aside, never erased.
use crate::model::{Document, History};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Store {
    dir: PathBuf,
}
#[derive(Debug, Clone, PartialEq)]
pub struct MixSummary {
    pub id: String,
    pub name: String,
    pub tracks: usize,
}
#[derive(Serialize)]
struct Saved<'a> {
    #[serde(flatten)]
    mix: &'a Document,
    /// Milliseconds since 1970
    saved: u64,
}
/// What the list of mixes needs of a file
#[derive(Deserialize)]
struct Glance {
    id: String,
    name: String,
    #[serde(default)]
    saved: u64,
    clips: Vec<serde::de::IgnoredAny>,
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension(format!("tmp{:?}", std::thread::current().id()).replace(['(', ')'], ""));
    fs::write(&tmp, bytes).and_then(|_| fs::rename(&tmp, path)).map_err(|e| format!("Cannot save {}: {e}", path.display()))
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl Store {
    pub fn new(dir: PathBuf) -> Result<Self, String> {
        for sub in ["deleted", "history"] {
            fs::create_dir_all(dir.join(sub)).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
        }
        Ok(Self { dir })
    }
    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }
    fn history_path(&self, id: &str) -> PathBuf {
        self.dir.join("history").join(format!("{id}.json"))
    }

    /// Newest first
    pub fn list(&self) -> Vec<MixSummary> {
        let files = fs::read_dir(&self.dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json"));
        let mut all: Vec<Glance> = files.filter_map(|e| serde_json::from_slice(&fs::read(e.path()).ok()?).ok()).collect();
        all.sort_by_key(|m| std::cmp::Reverse(m.saved));
        all.into_iter().map(|m| MixSummary { id: m.id, name: m.name, tracks: m.clips.len() }).collect()
    }
    pub fn load(&self, id: &str) -> Result<Document, String> {
        let bytes = fs::read(self.path(id)).map_err(|e| format!("Cannot open the mix: {e}"))?;
        serde_json::from_slice(&bytes).map_err(|e| format!("The mix file is damaged: {e}"))
    }
    pub fn has(&self, id: &str) -> bool {
        self.path(id).exists()
    }
    /// Steps of undo; none kept yet: empty
    pub fn history(&self, id: &str) -> Result<History, String> {
        match fs::read(self.history_path(id)) {
            // Without its steps a mix still opens
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
            Err(_) => Ok(History::default()),
        }
    }
    pub fn save(&self, mix: &Document, history: &History) -> Result<(), String> {
        self.write(mix, history, now_ms())
    }
    fn write(&self, mix: &Document, history: &History, saved: u64) -> Result<(), String> {
        write_atomic(&self.path(&mix.id), &serde_json::to_vec_pretty(&Saved { mix, saved }).unwrap())?;
        write_atomic(&self.history_path(&mix.id), &serde_json::to_vec(history).unwrap())
    }
    /// Music files were moved: every mix and its steps point to the new places
    pub fn move_files(&self, new: &impl Fn(&str) -> Option<String>) -> Result<(), String> {
        for id in self.list().into_iter().map(|m| m.id) {
            let (mut mix, mut history) = (self.load(&id)?, self.history(&id)?);
            let before = (mix.clone(), history.clone());
            mix.mix.move_files(new);
            history.move_files(new);
            if before != (mix.clone(), history.clone()) {
                self.write(&mix, &history, self.saved_at(&id))?;
            }
        }
        Ok(())
    }
    fn saved_at(&self, id: &str) -> u64 {
        fs::read(self.path(id)).ok().and_then(|b| serde_json::from_slice::<Glance>(&b).ok()).map_or(0, |g| g.saved)
    }
    pub fn delete(&self, id: &str) -> Result<(), String> {
        fs::rename(self.path(id), self.dir.join("deleted").join(format!("{id}-{}.json", now_ms()))).map_err(|e| format!("Cannot delete the mix: {e}"))
    }
}
