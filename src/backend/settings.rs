//! What the user set up: music folders, their tags and Traktor. One file that can be read and copied to another computer.
use super::Export;
use crate::model::folders::{is_in, Tags};
use crate::store;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub folders: Vec<String>,
    #[serde(with = "traktor")]
    pub traktor: Traktor,
    pub tags: Tags,
    pub export: Export,
}
/// Where Traktor's collection is taken from
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Traktor {
    /// The newest one in the usual place
    #[default]
    Auto,
    Off,
    File(String),
}

impl Settings {
    /// `~` in the file is the home folder
    pub fn read(path: &Path, home: &Path) -> Self {
        let kept: Self = super::read(path);
        let whole = |p: &str| p.strip_prefix("~/").map_or_else(|| p.to_string(), |rest| home.join(rest).to_string_lossy().into());
        kept.with_paths(whole)
    }
    pub fn write(&self, path: &Path, home: &Path) -> Result<(), String> {
        let home = home.to_string_lossy();
        let short = |p: &str| if p != home && is_in(p, &home) { format!("~{}", &p[home.len()..]) } else { p.to_string() };
        store::write_atomic(path, &serde_json::to_vec_pretty(&self.clone().with_paths(short)).unwrap())
    }
    pub fn with_paths(self, change: impl Fn(&str) -> String) -> Self {
        let traktor = match self.traktor {
            Traktor::File(p) => Traktor::File(change(&p)),
            other => other,
        };
        let tags = self.tags.into_iter().map(|(p, tags)| (change(&p), tags)).collect();
        let export = Export { folder: self.export.folder.map(|p| change(&p)), ..self.export };
        Self { folders: self.folders.iter().map(|p| change(p)).collect(), traktor, tags, export }
    }
    /// A folder that already is among them, or inside one of them, is refused; those inside the new one become part of it
    pub fn add(&mut self, folder: &Path) -> Result<(), String> {
        if !folder.is_dir() {
            return Err(format!("{} is not a folder", folder.display()));
        }
        let new = PathBuf::from_iter(folder.components()).to_string_lossy().into_owned();
        if let Some(there) = self.folders.iter().find(|f| is_in(&new, f)) {
            let why = if *there == new { "is already here" } else { "is inside a folder that is already here" };
            return Err(format!("{} {why}", folder.file_name().unwrap_or_default().to_string_lossy()));
        }
        self.folders.retain(|f| !is_in(f, &new));
        self.folders.push(new);
        Ok(())
    }
    pub fn tag(&mut self, folder: &str, tag: &str, on: bool) {
        let tags = self.tags.entry(folder.into()).or_default();
        tags.retain(|t| t != tag);
        if on {
            tags.push(tag.into());
            tags.sort_by_key(|t| t.to_lowercase());
        }
        self.tags.retain(|_, tags| !tags.is_empty());
    }
}
/// "auto", "off" or a path
mod traktor {
    use super::Traktor;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(traktor: &Traktor, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(match traktor {
            Traktor::Auto => "auto",
            Traktor::Off => "off",
            Traktor::File(path) => path,
        })
    }
    pub fn deserialize<'a, D: Deserializer<'a>>(from: D) -> Result<Traktor, D::Error> {
        Ok(match String::deserialize(from)?.as_str() {
            "auto" => Traktor::Auto,
            "off" => Traktor::Off,
            path => Traktor::File(path.into()),
        })
    }
}
