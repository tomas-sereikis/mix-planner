//! Mixes written into the folder the user chose for them, again after every change.
use super::Backend;
use crate::export::{file_name, Format};
use crate::model::Mix;
use crate::mp3::Mp3;
use crate::play::record;
use crate::score::Score;
use crate::store;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// How mixes are exported
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Export {
    /// By itself after changes
    pub auto: bool,
    /// None: not chosen yet
    pub folder: Option<String>,
    pub formats: Vec<Format>,
}
impl Default for Export {
    fn default() -> Self {
        Self { auto: false, folder: None, formats: vec![Format::Mp3] }
    }
}
impl Export {
    pub fn toggle(&mut self, format: Format) {
        if self.formats.contains(&format) {
            self.formats.retain(|f| *f != format);
        } else {
            self.formats.push(format);
        }
    }
}

/// An export while it goes on
#[derive(Default)]
pub struct Work {
    percent: AtomicU32,
    given_up: AtomicBool,
}
impl Work {
    pub fn percent(&self) -> u32 {
        self.percent.load(Ordering::Relaxed)
    }
    pub fn give_up(&self) {
        self.given_up.store(true, Ordering::Relaxed);
    }
    pub fn is_given_up(&self) -> bool {
        self.given_up.load(Ordering::Relaxed)
    }
}

/// Which mix each exported file is of, by its path, and after a space what that mix was like: no other file is ever
/// written over or removed
#[derive(Default)]
pub struct Exported {
    file: PathBuf,
    of: BTreeMap<String, String>,
}
fn id_in(of: &str) -> &str {
    of.split(' ').next().unwrap_or(of)
}
/// Another one when the mix sounds different or has another name
fn print_of(name: &str, mix: &Mix) -> String {
    let mut h = DefaultHasher::new();
    (name, format!("{:?}", Score::new(mix).parts())).hash(&mut h);
    format!("{:016x}", h.finish())
}
fn is_in(path: &str, folder: &Path, format: Format) -> bool {
    Path::new(path).parent() == Some(folder) && Path::new(path).extension().is_some_and(|e| e == format.extension())
}
impl Exported {
    pub fn read(file: PathBuf) -> Self {
        Self { of: super::read(&file), file }
    }
    /// "Name.xml", or "Name 2.xml" where the first is something else
    fn place(&self, folder: &Path, name: &str, format: Format, free: impl Fn(&str) -> bool) -> PathBuf {
        let named = |n: usize| folder.join(file_name(&if n > 1 { format!("{name} {n}") } else { name.to_string() }, format));
        let ours = |p: &PathBuf| !p.exists() || self.of.get(&*p.to_string_lossy()).is_some_and(|of| free(id_in(of)));
        (1..).map(named).find(ours).unwrap_or_else(|| named(1))
    }
    fn set(&mut self, path: &Path, of: String) -> Result<(), String> {
        self.of.insert(path.to_string_lossy().into(), of);
        store::write_atomic(&self.file, &serde_json::to_vec_pretty(&self.of).unwrap())
    }
}

impl Backend {
    pub fn export_settings(&self) -> Export {
        self.0.settings.lock().unwrap().export.clone()
    }
    pub fn set_export(&self, export: Export) -> Result<(), String> {
        if let Some(folder) = export.folder.as_ref().filter(|f| !Path::new(f).is_dir()) {
            return Err(format!("{folder} is not a folder"));
        }
        self.change(|s| {
            s.export = export;
            Ok(())
        })
    }
    /// Whether the folder was chosen in this app: what another edition of it was allowed does not count
    pub fn may_export(&self) -> bool {
        let settings = self.0.settings.lock().unwrap().clone();
        self.permit(&settings);
        settings.export.folder.is_none_or(|f| self.0.permits.lock().unwrap().may_export(&f))
    }
    /// Its files are there, but it was changed after they were made, e.g. the app was quit meanwhile
    pub fn is_export_old(&self, id: &str, name: &str, mix: &Mix) -> bool {
        let set = self.export_settings();
        let Some(folder) = set.folder.as_ref().map(Path::new) else { return false };
        let now = format!("{id} {}", print_of(name, mix));
        let exported = self.0.exported.lock().unwrap();
        let mut ours = exported.of.iter().filter(|(p, of)| id_in(of) == id && set.formats.iter().any(|f| is_in(p, folder, *f)));
        ours.any(|(_, of)| *of != now)
    }
    /// Writes the mix in every chosen format. Under a new name it leaves the files of the old one
    pub fn export_mix(&self, id: &str, name: &str, mix: &Mix, work: &Work) -> Result<(), String> {
        let settings = self.0.settings.lock().unwrap().clone();
        let folder = PathBuf::from(settings.export.folder.as_ref().ok_or("Choose a folder for exports first")?);
        self.permit(&settings);
        if !self.may_export() {
            return Err("macOS lets Mix Planner export there once you press EXPORT and choose the folder".into());
        }
        if !folder.is_dir() {
            return Err(format!("Cannot export: the folder {} is not there", folder.display()));
        }
        // What a deleted mix left may be taken by another one
        let free = |of: &str| of == id || !self.0.mixes.has(of);
        let made = format!("{id} {}", print_of(name, mix));
        let mut formats = settings.export.formats;
        // The playlists are there at once
        formats.sort_by_key(|f| *f == Format::Mp3);
        for format in formats {
            let path = {
                let mut exported = self.0.exported.lock().unwrap();
                let path = exported.place(&folder, name, format, free);
                if path.exists() && exported.of.get(&*path.to_string_lossy()) == Some(&made) {
                    continue;
                }
                // Not made yet: should the app be quit now, it is known to be missing
                exported.set(&path, id.into())?;
                path
            };
            if let Some(bytes) = format.list(name, mix) {
                store::write_atomic(&path, &bytes).map_err(|why| why.replacen("save", "export to", 1))?;
            } else {
                // Its folder may be sent somewhere all the time: it gets the whole file at once
                let sound = self.record(name, mix, work)?;
                let part = path.with_file_name(format!(".{}.part", path.file_name().unwrap_or_default().to_string_lossy()));
                let moved = std::fs::copy(&sound, &part).and_then(|_| std::fs::rename(&part, &path));
                let _ = std::fs::remove_file(sound);
                moved.map_err(|e| format!("Cannot export to {}: {e}", path.display()))?;
            }
            let mut exported = self.0.exported.lock().unwrap();
            let old = |(p, of): &(&String, &String)| id_in(of) == id && Path::new(p) != path && is_in(p, &folder, format);
            for renamed in exported.of.iter().filter(old).map(|(p, _)| p.clone()).collect::<Vec<_>>() {
                let _ = std::fs::remove_file(&renamed);
                exported.of.remove(&renamed);
            }
            exported.set(&path, made.clone())?;
        }
        Ok(())
    }
    /// Into one file, wherever it is. Straight: the app of the App Store may write that one alone, and nothing beside it
    pub fn export_file(&self, format: Format, path: &Path, name: &str, mix: &Mix, work: &Work) -> Result<(), String> {
        let failed = |e: std::io::Error| format!("Cannot export: {e}");
        if let Some(bytes) = format.list(name, mix) {
            return std::fs::write(path, bytes).map_err(failed);
        }
        let sound = self.record(name, mix, work)?;
        let copied = std::fs::File::open(&sound).and_then(|mut from| std::io::copy(&mut from, &mut std::fs::File::create(path)?));
        let _ = std::fs::remove_file(sound);
        copied.map(drop).map_err(failed)
    }
    /// The whole mix as an MP3 among the files that can be rebuilt. One at a time
    fn record(&self, name: &str, mix: &Mix, work: &Work) -> Result<PathBuf, String> {
        let _one_at_a_time = self.0.recording.lock().unwrap();
        let path = self.0.folders.cache.join("export.mp3");
        let mut mp3 = Mp3::create(&path, name)?;
        record(Score::new(mix).parts(), |sound, share| {
            work.percent.store((share * 99.0) as u32, Ordering::Relaxed);
            if work.is_given_up() {
                return Err("The export was given up".into());
            }
            mp3.add(sound)
        })?;
        mp3.finish()?;
        Ok(path)
    }
}
