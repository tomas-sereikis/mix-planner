//! Mixes written into the folder the user chose for them, again after every change.
use super::Backend;
use crate::export::{file_name, Format};
use crate::model::Mix;
use crate::store;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
        Self { auto: false, folder: None, formats: vec![Format::Rekordbox, Format::Playlist] }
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

/// Which mix each exported file is of, by its path: no other file is ever written over or removed
#[derive(Default)]
pub struct Exported {
    file: PathBuf,
    of: BTreeMap<String, String>,
}
impl Exported {
    pub fn read(file: PathBuf) -> Self {
        Self { of: super::read(&file), file }
    }
    /// "Name.xml", or "Name 2.xml" where the first is something else
    fn place(&self, folder: &Path, name: &str, format: Format, free: impl Fn(&str) -> bool) -> PathBuf {
        let named = |n: usize| folder.join(file_name(&if n > 1 { format!("{name} {n}") } else { name.to_string() }, format));
        let ours = |p: &PathBuf| !p.exists() || self.of.get(&*p.to_string_lossy()).is_some_and(|mix| free(mix));
        (1..).map(named).find(ours).unwrap_or_else(|| named(1))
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
    /// Writes the mix in every chosen format. Under a new name it leaves the files of the old one
    pub fn export_mix(&self, id: &str, name: &str, mix: &Mix) -> Result<(), String> {
        let settings = self.0.settings.lock().unwrap().clone();
        let folder = PathBuf::from(settings.export.folder.as_ref().ok_or("Choose a folder for exports first")?);
        self.permit(&settings);
        if !folder.is_dir() {
            return Err(format!("Cannot export: the folder {} is not there", folder.display()));
        }
        let mut exported = self.0.exported.lock().unwrap();
        // What a deleted mix left may be taken by another one
        let free = |of: &str| of == id || !self.0.mixes.has(of);
        for format in settings.export.formats {
            let path = exported.place(&folder, name, format, free);
            let bytes = format.write(name, mix);
            if std::fs::read(&path).ok().as_ref() != Some(&bytes) {
                store::write_atomic(&path, &bytes).map_err(|why| why.replacen("save", "export to", 1))?;
            }
            let path = path.to_string_lossy().into_owned();
            let old = |p: &str, of: &str| of == id && p != path && Path::new(p).parent() == Some(&folder) && p.ends_with(&format!(".{}", format.extension()));
            for renamed in exported.of.iter().filter(|(p, of)| old(p, of)).map(|(p, _)| p.clone()).collect::<Vec<_>>() {
                let _ = std::fs::remove_file(&renamed);
                exported.of.remove(&renamed);
            }
            exported.of.insert(path, id.into());
        }
        store::write_atomic(&exported.file, &serde_json::to_vec_pretty(&exported.of).unwrap())?;
        Ok(())
    }
}
