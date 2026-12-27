//! The folders music is in, as a tree: how many tracks each holds, and which tags it has.
use super::search::Match;
use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Tags of folders, by path
pub type Tags = BTreeMap<String, Vec<String>>;

/// A folder that was added to the app
#[derive(Debug, Clone, PartialEq)]
pub struct Root {
    pub path: String,
    /// It cannot be read now: the disk is not connected
    pub away: bool,
    /// It is away because macOS does not let the app read it: the user has to point at it
    pub closed: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Folder {
    pub path: String,
    pub name: String,
    /// Place of the folder it is in; none: it was added to the app itself
    pub parent: Option<usize>,
    pub depth: usize,
    pub has_folders: bool,
    pub away: bool,
    pub closed: bool,
    /// Its own tags; those of the folders it is in hold for it too
    pub tags: Vec<String>,
    /// Tracks in it and in the folders inside it: all, and those the filters let through
    pub total: usize,
    pub fits: usize,
}
#[derive(Debug, Clone, Default)]
pub struct Tree {
    /// Each before the ones inside it
    pub folders: Vec<Folder>,
    /// The folder of every track
    of: Vec<Option<usize>>,
    places: HashMap<String, usize>,
}

/// Whether a path is a folder or something inside it
pub fn is_in(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}
/// The same path after a folder was moved; none: it was not in there
pub fn moved(path: &str, from: &str, to: &str) -> Option<String> {
    is_in(path, from).then(|| format!("{to}{}", &path[from.len()..]))
}
fn last(path: &str) -> &str {
    path.rsplit('/').find(|part| !part.is_empty()).unwrap_or(path)
}
/// By the alphabet, but names that begin with a year: the newest first
fn by_name(a: &str, b: &str) -> Ordering {
    let year = |name: &str| name.get(..4).and_then(|y| y.parse::<u32>().ok()).filter(|y| (1900..2200).contains(y));
    match (year(a), year(b)) {
        (Some(_), Some(_)) => b.cmp(a),
        _ => a.to_lowercase().cmp(&b.to_lowercase()).then(a.cmp(b)),
    }
}

impl Tree {
    /// `files`: of the tracks, in their order
    pub fn new<'a>(roots: &[Root], tags: &Tags, files: impl Iterator<Item = &'a str>) -> Self {
        let folder_of: Vec<Option<&str>> = files.map(|f| f.rsplit_once('/').map(|(folder, _)| folder)).collect();
        let used: HashSet<&str> = folder_of.iter().copied().flatten().collect();
        let mut tree = Self::default();
        for root in roots {
            let mut inside: HashSet<Vec<&str>> = HashSet::from([vec![]]);
            for rest in used.iter().filter(|f| is_in(f, &root.path)).map(|f| &f[root.path.len()..]) {
                let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
                inside.extend((1..=parts.len()).map(|n| parts[..n].to_vec()));
            }
            let mut inside: Vec<Vec<&str>> = inside.into_iter().collect();
            inside.sort_by(|a, b| {
                let differs = a.iter().zip(b).map(|(a, b)| by_name(a, b)).find(|o| o.is_ne());
                differs.unwrap_or(a.len().cmp(&b.len()))
            });
            inside.iter().for_each(|parts| tree.push(root, parts, tags));
        }
        tree.of = folder_of.iter().map(|f| f.and_then(|f| tree.places.get(f).copied())).collect();
        let all = tree.count(tree.of.iter().copied());
        tree.folders.iter_mut().zip(all).for_each(|(f, n)| f.total = n);
        tree
    }
    fn push(&mut self, root: &Root, parts: &[&str], tags: &Tags) {
        let path = |parts: &[&str]| parts.iter().fold(root.path.clone(), |path, part| format!("{path}/{part}"));
        let (own, parent) = (path(parts), parts.split_last().and_then(|(_, above)| self.places.get(&path(above)).copied()));
        if let Some(parent) = parent {
            self.folders[parent].has_folders = true;
        }
        self.places.insert(own.clone(), self.folders.len());
        self.folders.push(Folder {
            name: last(&own).into(),
            parent,
            depth: parts.len(),
            has_folders: false,
            away: root.away,
            closed: root.closed,
            tags: tags.get(&own).cloned().unwrap_or_default(),
            total: 0,
            fits: 0,
            path: own,
        });
    }
    fn count(&self, tracks: impl Iterator<Item = Option<usize>>) -> Vec<usize> {
        let mut counts = vec![0; self.folders.len()];
        tracks.flatten().for_each(|i| counts[i] += 1);
        for i in (0..self.folders.len()).rev() {
            if let Some(parent) = self.folders[i].parent {
                counts[parent] += counts[i];
            }
        }
        counts
    }
    pub fn get(&self, path: &str) -> Option<&Folder> {
        self.places.get(path).map(|&i| &self.folders[i])
    }
    /// The folder that was added to the app, which this one is in
    pub fn root(&self, mut i: usize) -> &Folder {
        while let Some(above) = self.folders[i].parent {
            i = above;
        }
        &self.folders[i]
    }
    /// Every tag in use
    pub fn tags(&self) -> Vec<String> {
        let mut all: Vec<String> = self.folders.iter().flat_map(|f| f.tags.iter().cloned()).collect();
        all.sort_by_key(|t| (t.to_lowercase(), Reverse(t.clone())));
        all.dedup();
        all
    }
    /// Leaves only what is in the folders that are wanted, and in the ones inside them
    pub fn keep(&self, found: &mut Vec<Match>, wanted: impl Fn(&Folder) -> bool) {
        let mut inside = vec![false; self.folders.len()];
        for (i, folder) in self.folders.iter().enumerate() {
            inside[i] = folder.parent.is_some_and(|p| inside[p]) || wanted(folder);
        }
        found.retain(|m| self.of[m.index].is_some_and(|i| inside[i]));
    }
    /// How many of the found tracks are in each folder
    pub fn show_found(&mut self, found: &[Match]) {
        let counts = self.count(found.iter().map(|m| self.of[m.index]));
        self.folders.iter_mut().zip(counts).for_each(|(f, n)| f.fits = n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::KeyRelation;

    fn tree() -> Tree {
        let roots = ["/m/Lib", "/usb"].map(|p| Root { path: p.into(), away: p == "/usb", closed: false });
        let tags = Tags::from([("/m/Lib/Trance".into(), vec!["Energy".into()]), ("/usb".into(), vec!["mixing".into(), "Energy".into()])]);
        let files = ["/m/Lib/a.mp3", "/m/Lib/Trance/2025-Q1/b.mp3", "/m/Lib/Trance/2026-Q4/c.mp3", "/m/Lib/house/d.mp3", "/m/Library/x.mp3", "/usb/e.mp3"];
        Tree::new(&roots, &tags, files.into_iter())
    }
    fn found(indices: &[usize]) -> Vec<Match> {
        indices.iter().map(|&index| Match { index, relation: KeyRelation::Same, distance: 0.0 }).collect()
    }

    #[test]
    fn folders_are_in_order_and_counted_with_what_is_inside() {
        let shown: Vec<_> = tree().folders.into_iter().map(|f| (f.name, f.depth, f.total, f.has_folders, f.away)).collect();
        let row = |name: &str, depth, total, has, away| (name.to_string(), depth, total, has, away);
        assert_eq!(
            shown,
            [
                row("Lib", 0, 4, true, false),
                row("house", 1, 1, false, false),
                row("Trance", 1, 2, true, false),
                row("2026-Q4", 2, 1, false, false),
                row("2025-Q1", 2, 1, false, false),
                row("usb", 0, 1, false, true)
            ]
        );
    }
    #[test]
    fn a_choice_and_a_tag_hold_for_everything_inside() {
        let mut tree = tree();
        let kept = |wanted: &dyn Fn(&Folder) -> bool| {
            let mut all = found(&[0, 1, 2, 3, 4, 5]);
            tree.keep(&mut all, wanted);
            all.iter().map(|m| m.index).collect::<Vec<_>>()
        };
        assert_eq!(kept(&|f| f.path == "/m/Lib"), [0, 1, 2, 3], "a folder with a longer name is another one");
        assert_eq!(kept(&|f| f.tags.contains(&"Energy".into())), [1, 2, 5]);
        assert_eq!(tree.tags(), ["Energy", "mixing"]);
        tree.show_found(&found(&[1, 3]));
        assert_eq!(tree.folders.iter().map(|f| f.fits).collect::<Vec<_>>(), [2, 1, 1, 0, 1, 0]);
    }
    #[test]
    fn paths_follow_a_moved_folder() {
        assert_eq!(moved("/a/b/c.mp3", "/a/b", "/x"), Some("/x/c.mp3".into()));
        assert_eq!(moved("/a/bc.mp3", "/a/b", "/x"), None);
    }
}
