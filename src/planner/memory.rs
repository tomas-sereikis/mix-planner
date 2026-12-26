//! What the window remembers from one time to the next. No part of a mix: undo leaves it alone.
use super::listing::{Filters, OfferAfter};
use super::{Planner, Shown, TreeView};
use crate::backend::Backend;
use crate::model::search::{KeyChoice, SortBy};
use crate::store;
use gpui::Context;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The mix that was open
    pub mix: Option<String>,
    pub follow: bool,
    pub timeline_height: f64,
    pub key_choice: KeyChoice,
    pub offer_after: OfferAfter,
    /// Left, top, width and height of the window
    pub window: Option<[f32; 4]>,
    pub tree: TreeView,
    pub views: HashMap<String, Kept>,
}
impl Default for Memory {
    fn default() -> Self {
        Self {
            mix: None,
            follow: true,
            timeline_height: 250.0,
            key_choice: KeyChoice::default(),
            offer_after: OfferAfter::default(),
            window: None,
            tree: TreeView::default(),
            views: HashMap::new(),
        }
    }
}
/// How a mix was last looked at
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub scale: f64,
    pub scroll: f64,
    pub head: f64,
    pub selected: usize,
    pub shown: Shown,
    #[serde(default)]
    pub sort: SortBy,
    #[serde(default)]
    pub filters: Filters,
}

impl Memory {
    pub fn read(path: &Path) -> Self {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
}

/// Where the window was the last time: left, top, width and height
pub fn window_place(backend: &Backend) -> Option<[f32; 4]> {
    Memory::read(&backend.window_file()).window
}

impl Planner {
    fn viewed(&self) -> Kept {
        let (view, list) = (&self.view, &self.list);
        Kept {
            scale: view.scale,
            scroll: view.scroll,
            head: self.head,
            selected: self.selected,
            shown: self.shown,
            sort: list.sort,
            filters: list.filters.clone(),
        }
    }
    /// How the mix is looked at now, if that was not kept yet
    pub fn keep_view(&mut self) {
        let mut memory = self.memory.clone();
        (memory.follow, memory.key_choice, memory.offer_after) = (self.view.follow, self.list.key_choice, self.list.offer_after);
        if let Some(id) = self.papers.id.clone().filter(|_| !self.view.is_waiting()) {
            memory.views.insert(id.clone(), self.viewed());
            memory.mix = Some(id);
        }
        self.memory = memory;
        if self.written.as_ref() != Some(&self.memory) {
            self.written = Some(self.memory.clone());
            let _ = store::write_atomic(&self.backend.window_file(), &serde_json::to_vec_pretty(&self.memory).unwrap_or_default());
        }
    }
    pub(super) fn recall_view(&mut self, cx: &mut Context<Self>) {
        let kept = self.papers.id.as_ref().and_then(|id| self.memory.views.get(id)).cloned();
        if kept.is_none() {
            self.view.fit(self.mix.total());
        }
        self.view.wait_for(kept);
        self.settle_view();
        self.offer(cx);
    }
    /// The app can be quit at any moment, so the view is not kept only at the end
    pub(super) fn keep_watching(&mut self, cx: &mut Context<Self>) {
        self.keeping = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            if this.update(cx, |me, _| me.keep_view()).is_err() {
                return;
            }
        }));
    }

    pub fn timeline_height(&self) -> f64 {
        self.memory.timeline_height
    }
    pub fn set_timeline_height(&mut self, height: f64, cx: &mut Context<Self>) {
        self.memory.timeline_height = height;
        cx.notify();
    }
    pub fn window_moved(&mut self, place: [f32; 4]) {
        self.memory.window = Some(place);
    }
}
