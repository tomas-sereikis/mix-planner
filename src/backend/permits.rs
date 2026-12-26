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
    /// Before these are read. What was pointed at just now is kept, and what was kept is opened: a disk may have come back
    pub fn over(&mut self, paths: &[String]) {
        if !access::is_limited() {
            return;
        }
        let before = self.kept.len();
        self.kept.retain(|path, _| paths.contains(path));
        let mut changed = self.kept.len() != before;
        for path in paths.iter().filter(|p| !self.open.contains(*p)).cloned().collect::<Vec<_>>() {
            // Something that was moved is not followed by itself: the app asks where it is
            let opened = self.kept.get(&path).is_some_and(|kept| access::open(kept).is_some_and(|there| there == Path::new(&path)));
            if !opened {
                let Some(kept) = access::keep(Path::new(&path)) else { continue };
                self.kept.insert(path.clone(), kept);
                changed = true;
            }
            self.open.insert(path);
        }
        if changed {
            let _ = store::write_atomic(&self.file, &serde_json::to_vec(&self.kept).unwrap());
        }
    }
}
