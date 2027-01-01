//! The library: the tracks of every music folder with what Traktor and the user know about them, and changes of the folders.
use super::settings::{Settings, Traktor};
use super::{Backend, UNKNOWN};
use crate::model::folders::{is_in, moved, Root, Tags};
use crate::music::library::{self, Track};
use crate::music::traktor::{self, Known};
use crate::music::unknown::{self, Found};
use crate::store;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub struct Library {
    pub tracks: Vec<Track>,
    pub roots: Vec<Root>,
    pub tags: Tags,
    pub traktor: Collection,
    /// What is wrong with Traktor's collection, if anything
    pub note: Option<String>,
    /// The tempo or key of some is being worked out: ask for `measured`
    pub measuring: bool,
}
/// How it is with Traktor's collection
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Collection {
    #[default]
    Missing,
    Off,
    Damaged,
    /// `chosen`: the file was chosen by hand
    Read {
        chosen: bool,
    },
}

impl Backend {
    fn settings_file(&self) -> PathBuf {
        self.0.folders.data.join("settings.json")
    }
    pub(super) fn change(&self, change: impl FnOnce(&mut Settings) -> Result<(), String>) -> Result<(), String> {
        let mut settings = self.0.settings.lock().unwrap();
        let mut new = settings.clone();
        change(&mut new)?;
        new.write(&self.settings_file(), &self.0.folders.home)?;
        *settings = new;
        Ok(())
    }
    pub fn add_folder(&self, folder: &Path) -> Result<(), String> {
        self.change(|s| s.add(folder))
    }
    /// Its files, ratings and tags stay, for when it is added again
    pub fn remove_folder(&self, folder: &str) -> Result<(), String> {
        self.change(|s| {
            s.folders.retain(|f| f != folder);
            Ok(())
        })
    }
    pub fn tag_folder(&self, folder: &str, tag: &str, on: bool) -> Result<(), String> {
        self.change(|s| {
            s.tag(folder, tag, on);
            Ok(())
        })
    }
    pub fn tags(&self) -> Tags {
        self.0.settings.lock().unwrap().tags.clone()
    }
    pub fn use_traktor(&self, traktor: Traktor) -> Result<(), String> {
        if let Traktor::File(path) = &traktor {
            traktor::read(Path::new(path))?;
        }
        self.change(|s| {
            s.traktor = traktor;
            Ok(())
        })
    }
    /// A music folder is somewhere else now: mixes, ratings, grids and tags follow it. No mix may be waiting to be saved
    pub fn move_folder(&self, from: &str, to: &Path) -> Result<(), String> {
        if !to.is_dir() {
            return Err(format!("{} is not a folder", to.display()));
        }
        let to = to.to_string_lossy();
        let there = |t: &Track| moved(&t.file, from, &to).is_some_and(|f| Path::new(&f).exists());
        let kept = self.kept_tracks(from);
        if !kept.is_empty() && !kept.iter().any(there) {
            return Err(format!("None of the tracks of {from} are in {to}"));
        }
        let new = |path: &str| moved(path, from, &to);
        // What this app measured itself: without a tempo the mixes would miss these tracks
        for (t, file) in kept.iter().filter(|t| t.measured).filter_map(|t| Some((t, new(&t.file)?))) {
            let found = Found { bpm: t.bpm, key: t.key.clone() };
            store::write_atomic(&self.kept_unknown(&file), &serde_json::to_vec(&found).unwrap())?;
        }
        self.0.mixes.move_files(&new)?;
        {
            let mut marks = self.0.marks.lock().unwrap();
            *marks = std::mem::take(&mut *marks).into_iter().map(|(f, m)| (new(&f).unwrap_or(f), m)).collect();
            self.write_marks(&marks)?;
            let mut grids = self.0.grids.lock().unwrap();
            *grids = std::mem::take(&mut *grids).into_iter().map(|(f, g)| (new(&f).unwrap_or(f), g)).collect();
            self.write_grids(&grids)?;
        }
        self.change(|s| {
            *s = std::mem::take(s).with_paths(|p| new(p).unwrap_or_else(|| p.into()));
            Ok(())
        })
    }

    /// Something changed in the folders since the library was read
    pub fn changed_on_disk(&self) -> bool {
        self.permit(&self.0.settings.lock().unwrap().clone());
        self.0.watch.lock().unwrap().changed()
    }
    pub(super) fn permit(&self, settings: &Settings) {
        let collection = match &settings.traktor {
            Traktor::File(path) => Some(path.clone()),
            _ => None,
        };
        let read = settings.folders.iter().cloned().chain(collection).collect::<Vec<_>>();
        self.0.permits.lock().unwrap().over(&read, settings.export.folder.as_deref());
    }
    /// A folder that cannot be read keeps the tracks it had the last time
    pub fn library(&self) -> Library {
        let _one_at_a_time = self.0.reading.lock().unwrap();
        let settings = self.0.settings.lock().unwrap().clone();
        self.permit(&settings);
        let file = match &settings.traktor {
            Traktor::Auto => traktor::find(&self.0.folders.home),
            Traktor::Off => None,
            Traktor::File(path) => Some(path.into()),
        };
        // Before reading, so nothing that changes meanwhile is missed
        self.0.watch.lock().unwrap().over(settings.folders.iter().map(Into::into).collect(), file.clone());
        let (known, traktor, note) = match (file.map(|f| traktor::read(&f)), &settings.traktor) {
            (Some(Ok(known)), chosen) => (known, Collection::Read { chosen: matches!(chosen, Traktor::File(_)) }, None),
            (Some(Err(why)), _) => (Known::default(), Collection::Damaged, Some(why)),
            (None, Traktor::Off) => (Known::default(), Collection::Off, None),
            (None, _) => (Known::default(), Collection::Missing, None),
        };
        let (mut tracks, mut roots) = (Vec::new(), Vec::new());
        for folder in &settings.folders {
            let read = library::read(Path::new(folder), &known);
            let closed = read.is_err() && std::fs::read_dir(folder).is_err_and(|e| e.kind() == ErrorKind::PermissionDenied);
            roots.push(Root { path: folder.clone(), away: read.is_err(), closed });
            tracks.extend(match read {
                Ok(tracks) => self.keep_tracks(folder, tracks),
                Err(_) => self.kept_tracks(folder).into_iter().map(|t| Track { away: true, ..t }).collect(),
            });
        }
        tracks.sort_by(|a, b| b.added.cmp(&a.added).then_with(|| a.file.cmp(&b.file)));
        tracks.dedup_by(|a, b| a.file == b.file);
        let marks = self.0.marks.lock().unwrap();
        for (t, mark) in tracks.iter_mut().filter_map(|t| marks.get(&t.file).map(|m| (t, m))) {
            t.stars = mark.stars.map_or(t.stars, |n| n.min(5));
            t.hidden = mark.hidden;
        }
        drop(marks);
        let unknown = |t: &&Track| !t.away && !t.measured && !unknown::is_known(t);
        self.0.unknown.measure(tracks.iter().filter(unknown).map(|t| (t.file.clone(), self.kept_unknown(&t.file))).collect());
        Library { tracks, roots, tags: settings.tags, traktor, note, measuring: self.0.unknown.busy() }
    }
    fn tracks_file(&self, folder: &str) -> PathBuf {
        let mut h = DefaultHasher::new();
        folder.hash(&mut h);
        self.0.folders.cache.join("folders").join(format!("{:016x}", h.finish()))
    }
    fn keep_tracks(&self, folder: &str, mut tracks: Vec<Track>) -> Vec<Track> {
        for t in &mut tracks {
            let kept = self.kept_unknown(&t.file);
            unknown::complete(t, &kept);
            t.tempos = self.known_tempos(&t.file);
        }
        let _ = store::write_atomic(&self.tracks_file(folder), &serde_json::to_vec(&tracks).unwrap());
        tracks
    }
    fn kept_tracks(&self, folder: &str) -> Vec<Track> {
        super::read::<Vec<Track>>(&self.tracks_file(folder)).into_iter().filter(|t| is_in(&t.file, folder)).collect()
    }

    pub(super) fn kept_unknown(&self, file: &str) -> PathBuf {
        // Not in the cache: macOS empties that, and a mix cannot be laid out without its tempos
        self.0.folders.data.join("unknown").join(self.cached("unknown", file, UNKNOWN).file_name().unwrap_or_default())
    }
    /// The given tracks whose tempo or key was worked out meanwhile, and whether more are under way
    pub fn measured(&self, unknown: Vec<Track>) -> (Vec<Track>, bool) {
        let busy = self.0.unknown.busy();
        let complete = |mut t: Track| {
            let kept = self.kept_unknown(&t.file);
            unknown::complete(&mut t, &kept);
            t.measured.then_some(t)
        };
        let found: Vec<Track> = unknown.into_iter().filter_map(complete).collect();
        if !found.is_empty() {
            self.keep_found(&found);
        }
        (found, busy)
    }
    /// Also when their disk is taken out before the library is read again
    fn keep_found(&self, found: &[Track]) {
        let _one_at_a_time = self.0.reading.lock().unwrap();
        let folders = self.0.settings.lock().unwrap().folders.clone();
        for folder in folders.iter().filter(|folder| found.iter().any(|t| is_in(&t.file, folder))) {
            let mut tracks = self.kept_tracks(folder);
            for t in &mut tracks {
                if let Some(f) = found.iter().find(|f| f.file == t.file) {
                    (t.bpm, t.measured) = (f.bpm, true);
                    t.key.clone_from(&f.key);
                }
            }
            let _ = store::write_atomic(&self.tracks_file(folder), &serde_json::to_vec(&tracks).unwrap());
        }
    }
}
