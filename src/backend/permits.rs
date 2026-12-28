//! What the user has let the app of the App Store read, kept from one start to the next. Elsewhere there is nothing to keep.
use crate::store;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Permits {
    file: PathBuf,
    kept: BTreeMap<String, Vec<u8>>,
    open: HashSet<String>,
}
impl Permits {
    pub fn read(file: PathBuf) -> Self {
        Self { kept: super::read(&file), file, open: HashSet::new() }
    }
    /// Whether mixes may be written into this folder
    pub fn may_export(&self, folder: &str) -> bool {
        !access::is_limited() || self.open.contains(&format!("export {folder}"))
    }
    /// Before these are read, and mixes are exported into the last one. What was pointed at just now is kept, and what was
    /// kept is opened: a disk may have come back
    pub fn over(&mut self, read: &[String], export: Option<&str>) {
        if !access::is_limited() {
            return;
        }
        // The same folder may be here twice, for one permit does not let it be written to
        let wanted = read.iter().map(|p| (p.clone(), p.as_str(), false)).chain(export.map(|p| (format!("export {p}"), p, true))).collect::<Vec<_>>();
        let before = self.kept.len();
        self.kept.retain(|name, _| wanted.iter().any(|w| w.0 == *name));
        let mut changed = self.kept.len() != before;
        for (name, path, write) in wanted {
            if self.open.contains(&name) {
                continue;
            }
            // Something that was moved is not followed by itself: the app asks where it is
            let opened = self.kept.get(&name).is_some_and(|kept| access::open(kept).is_some_and(|there| there == Path::new(path)));
            if !opened {
                let Some(kept) = access::keep(Path::new(path), write) else { continue };
                self.kept.insert(name.clone(), kept);
                changed = true;
            }
            self.open.insert(name);
        }
        if changed {
            let _ = store::write_atomic(&self.file, &serde_json::to_vec(&self.kept).unwrap());
        }
    }
}
