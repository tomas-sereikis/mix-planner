//! The music folders beside the list: adding, removing and moving them, choosing what the list shows, and their tags.
use super::{Menu, Planner};
use crate::backend::Traktor;
use crate::model::folders::{is_in, moved};
use gpui::{AppContext, Context, PathPromptOptions, Pixels, Point};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Between two looks at whether something changed on the disk
const LOOK_EVERY: Duration = Duration::from_secs(1);
const NARROWEST: f32 = 150.0;
const WIDEST: f32 = 480.0;

/// How the tree was left
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TreeView {
    pub width: f32,
    pub folded: bool,
    /// Added folders are open and those inside them closed, but for these
    turned: BTreeSet<String>,
}
impl Default for TreeView {
    fn default() -> Self {
        Self { width: 270.0, folded: false, turned: BTreeSet::new() }
    }
}

impl Planner {
    pub fn tree_view(&self) -> &TreeView {
        &self.memory.tree
    }
    pub fn fold_tree(&mut self, cx: &mut Context<Self>) {
        self.memory.tree.folded = !self.memory.tree.folded;
        cx.notify();
    }
    pub fn hold_tree_edge(&mut self, at: Pixels, cx: &mut Context<Self>) {
        self.tree_edge = Some(self.memory.tree.width - f32::from(at));
        cx.notify();
    }
    pub fn stretch_tree(&mut self, at: Pixels, cx: &mut Context<Self>) {
        if let Some(from) = self.tree_edge {
            self.memory.tree.width = (from + f32::from(at)).clamp(NARROWEST, WIDEST);
            cx.notify();
        }
    }
    pub fn is_open(&self, folder: usize) -> bool {
        let folder = &self.list.tree.folders[folder];
        (folder.depth == 0) != self.memory.tree.turned.contains(&folder.path)
    }
    pub fn turn_folder(&mut self, path: &str, cx: &mut Context<Self>) {
        if !self.memory.tree.turned.remove(path) {
            self.memory.tree.turned.insert(path.into());
        }
        cx.notify();
    }
    /// The folders that are not inside a closed one
    pub fn open_folders(&self) -> Vec<usize> {
        let folders = &self.list.tree.folders;
        let mut shown = vec![false; folders.len()];
        for (i, folder) in folders.iter().enumerate() {
            shown[i] = folder.parent.is_none_or(|p| shown[p] && self.is_open(p));
        }
        (0..folders.len()).filter(|&i| shown[i]).collect()
    }

    /// `more`: beside those chosen already. The only chosen one once more: all tracks again
    pub fn choose_folder(&mut self, path: &str, more: bool, cx: &mut Context<Self>) {
        let chosen = &mut self.list.filters.folders;
        let on = chosen.iter().any(|f| f == path);
        match (on, more) {
            (true, true) => chosen.retain(|f| f != path),
            (true, false) if chosen.len() == 1 => chosen.clear(),
            (false, true) => chosen.push(path.into()),
            _ => *chosen = vec![path.into()],
        }
        self.search_anew(cx);
    }
    pub fn choose_all_folders(&mut self, cx: &mut Context<Self>) {
        self.list.filters.folders.clear();
        self.search_anew(cx);
    }

    /* ---------- which folders there are ---------- */

    pub fn add_folders(&mut self, folders: Vec<PathBuf>, cx: &mut Context<Self>) {
        let add = move |backend: &crate::backend::Backend| folders.iter().try_for_each(|f| backend.add_folder(f));
        self.in_background(
            move |backend| Ok(add(backend)),
            cx,
            // Those before a wrong one were added
            |me, added, cx| me.read_again(added.err(), cx),
        );
    }
    pub fn remove_folder(&mut self, path: String, cx: &mut Context<Self>) {
        self.in_background(move |backend| backend.remove_folder(&path), cx, |me, (), cx| me.read_again(None, cx));
    }
    /// Asks for a folder or a file, and goes on if one was chosen
    pub(super) fn ask_for_path(
        &self,
        folder: bool,
        prompt: &'static str,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Vec<PathBuf>, &mut Context<Self>) + 'static,
    ) {
        let options = PathPromptOptions { files: !folder, directories: folder, multiple: false, prompt: Some(prompt.into()) };
        let asked = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await {
                let _ = this.update(cx, |me, cx| then(me, paths, cx));
            }
        })
        .detach();
    }
    pub fn ask_for_folder(&mut self, cx: &mut Context<Self>) {
        self.ask_for_path(true, "Add", cx, Self::add_folders);
    }
    pub fn ask_where_folder_is(&mut self, from: String, cx: &mut Context<Self>) {
        self.ask_for_path(true, "Use this folder", cx, move |me, paths, cx| me.move_folder(&from, &paths[0], cx));
    }
    /// Whether macOS does not let the app read the folder a track is in. It does once the user has chosen it
    pub(super) fn ask_to_open(&mut self, file: &str, cx: &mut Context<Self>) -> bool {
        let Some((path, name)) =
            self.list.tree.folders.iter().find(|f| f.parent.is_none() && f.closed && is_in(file, &f.path)).map(|f| (f.path.clone(), f.name.clone()))
        else {
            return false;
        };
        self.say(format!("macOS lets Mix Planner play this once you choose the folder {name}"), cx);
        self.ask_where_folder_is(path, cx);
        true
    }
    /// The folder was moved on the disk: everything that is known about its tracks goes along
    pub fn move_folder(&mut self, from: &str, to: &Path, cx: &mut Context<Self>) {
        self.stop(cx);
        self.flush();
        self.keep_view();
        if let Err(why) = self.backend.move_folder(from, to) {
            return self.say(why, cx);
        }
        let to = to.to_string_lossy();
        let new = |path: &mut String| {
            if let Some(there) = moved(path, from, &to) {
                *path = there;
            }
        };
        let kept = self.memory.views.values_mut().map(|v| &mut v.filters);
        kept.chain([&mut self.list.filters]).for_each(|f| f.folders.iter_mut().for_each(new));
        self.memory.tree.turned = std::mem::take(&mut self.memory.tree.turned).into_iter().map(|p| moved(&p, from, &to).unwrap_or(p)).collect();
        (self.grids, self.asked, self.waves, self.failed) = Default::default();
        self.list.alike = None;
        self.read_library(cx, |me, cx| match me.papers.id.clone() {
            Some(id) => me.open(&id, cx),
            None => me.refresh(cx),
        });
    }

    pub fn use_traktor(&mut self, traktor: Traktor, cx: &mut Context<Self>) {
        self.in_background(move |backend| backend.use_traktor(traktor), cx, |me, (), cx| me.read_again(None, cx));
    }
    pub fn ask_for_collection(&mut self, cx: &mut Context<Self>) {
        self.ask_for_path(false, "Use this collection", cx, |me, paths, cx| me.use_traktor(Traktor::File(paths[0].to_string_lossy().into()), cx));
    }

    /// Reads the library anew when something was put into the folders, taken out, or a disk was connected
    pub(super) fn watch_folders(&mut self, cx: &mut Context<Self>) {
        self.watching = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(LOOK_EVERY).await;
            let Ok(backend) = this.read_with(cx, |me, _| me.backend.clone()) else { return };
            if cx.background_spawn(async move { backend.changed_on_disk() }).await {
                let _ = this.update(cx, |me, cx| me.read_again(None, cx));
            }
        }));
    }

    /* ---------- tags ---------- */

    pub fn open_tags(&mut self, path: String, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.menu = Some(Menu::Tags(path, at));
        self.wants_tag = true;
        cx.notify();
    }
    pub fn tag_folder(&mut self, path: &str, tag: &str, on: bool, cx: &mut Context<Self>) {
        let tag = tag.trim().to_string();
        if tag.is_empty() {
            return;
        }
        // The same word in other letters is the same tag
        let tag = self.list.tree.tags().into_iter().find(|t| t.to_lowercase() == tag.to_lowercase()).unwrap_or(tag);
        let path = path.to_string();
        self.in_background(
            move |backend| backend.tag_folder(&path, &tag, on).map(|()| backend.tags()),
            cx,
            |me, tags, cx| {
                me.list.set_tags(&tags, &me.tracks);
                me.offer(cx);
            },
        );
    }
    pub fn toggle_tag_filter(&mut self, tag: &str, cx: &mut Context<Self>) {
        let chosen = &mut self.list.filters.tags;
        if chosen.iter().any(|t| t == tag) {
            chosen.retain(|t| t != tag);
        } else {
            chosen.push(tag.into());
        }
        self.search_anew(cx);
    }
}
