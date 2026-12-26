//! The open mix as a file: its name, saving, and undo that is kept with it.
use super::Planner;
use crate::export::{self, Format};
use crate::model::{Document, GridChange, History, Mix, SavedClip, Snapshot, Step, UNTITLED};
use gpui::{AppContext, Context, Task};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Steps back that are remembered
const STEPS: usize = 200;
const SAVE_AFTER: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct Papers {
    /// None: never saved
    pub id: Option<String>,
    name: Option<String>,
    /// Clips whose file is gone: kept in the saved mix, not shown
    missing: Vec<SavedClip>,
    /// Files marked as maybe going into this mix
    maybe: Vec<String>,
    /// As it was after the last finished edit
    current: Snapshot,
    history: History,
    /// It is about to be saved
    waiting: Option<Task<()>>,
    /// The number of the last save asked for, and of the last one done
    asked: u64,
    done: Arc<Mutex<u64>>,
}

impl Papers {
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or(UNTITLED)
    }
    /// Nobody has named it yet
    pub fn is_untitled(&self) -> bool {
        self.name.is_none()
    }
    fn set_name(&mut self, name: &str) {
        self.name = Some(name.trim()).filter(|n| !n.is_empty() && *n != UNTITLED).map(Into::into);
    }
    pub fn can_undo(&self) -> bool {
        !self.history.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.history.redo.is_empty()
    }
    pub fn is_maybe(&self, file: &str) -> bool {
        self.maybe.iter().any(|f| f == file)
    }
    pub(super) fn toggle_maybe(&mut self, file: &str) {
        if self.is_maybe(file) {
            self.maybe.retain(|f| f != file);
        } else {
            self.maybe.push(file.into());
        }
    }
    fn snapshot(&self, mix: &Mix) -> Snapshot {
        Snapshot::of(self.name(), &self.maybe, mix)
    }
    /// The mix changed without the user: that is no step of undo
    pub(super) fn note(&mut self, mix: &Mix) {
        self.current = self.snapshot(mix);
    }
    fn document(&self, id: &str) -> Document {
        let mut mix = self.current.clone();
        mix.clips.extend(self.missing.iter().cloned());
        Document { id: id.into(), mix }
    }
}

fn new_id() -> String {
    let now = crate::store::now_ms();
    let text = |mut n: u64| {
        let mut out = Vec::new();
        while n > 0 {
            out.push(char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
            n /= 36;
        }
        out.iter().rev().collect::<String>()
    };
    let noise = RandomState::new().build_hasher().finish();
    format!("mix-{}-{:0>4}", text(now), text(noise % 1_679_616))
}

impl Planner {
    /// Call after every finished edit: makes an undo step and saves, if anything changed
    pub(super) fn commit(&mut self, grid: Option<GridChange>, cx: &mut Context<Self>) {
        let now = self.papers.snapshot(&self.mix);
        if now == self.papers.current && grid.is_none() {
            return;
        }
        let before = std::mem::replace(&mut self.papers.current, now);
        let History { undo, redo } = &mut self.papers.history;
        undo.push(Step { mix: before, grid });
        if undo.len() > STEPS {
            undo.remove(0);
        }
        redo.clear();
        self.save_soon(cx);
    }
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.step(true, cx);
    }
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.step(false, cx);
    }
    fn step(&mut self, back: bool, cx: &mut Context<Self>) {
        let History { undo, redo } = &mut self.papers.history;
        let (from, to) = if back { (undo, redo) } else { (redo, undo) };
        let Some(Step { mix, grid }) = from.pop() else { return };
        to.push(Step { mix: std::mem::replace(&mut self.papers.current, mix), grid: grid.clone() });
        // Before the mix: clips that were not cut take their ends from the grid
        if let Some((change, mut track)) = grid.and_then(|g| Some((g.clone(), self.playable(&g.file)?))) {
            if back { &change.before } else { &change.after }.restore(&mut track);
            self.keep_grid(track, cx);
        }
        let old = std::mem::take(&mut self.mix);
        let missing = self.restore();
        let new = missing.into_iter().filter(|c| !self.papers.missing.contains(c)).collect::<Vec<_>>();
        self.papers.missing.extend(new);
        self.mix.take_ids(&old);
        self.hold = None;
        self.save_soon(cx);
        self.show_mix(self.selected, cx);
        self.sound_changed(cx);
    }
    /// The mix as the papers have it. Clips whose file is gone are given back
    fn restore(&mut self) -> Vec<SavedClip> {
        let current = self.papers.current.clone();
        let (mix, missing) = current.load(|file| self.playable(file));
        self.mix = mix;
        self.papers.set_name(&current.name);
        self.papers.maybe = current.maybe;
        self.papers.current = self.papers.snapshot(&self.mix);
        missing
    }

    /* ---------- mixes ---------- */

    pub fn open(&mut self, id: &str, cx: &mut Context<Self>) {
        self.leave(cx);
        match self.backend.open_mix(id) {
            Ok((Document { id, mix }, history)) => {
                self.papers = Papers { id: Some(id), current: mix, history, done: self.papers.done.clone(), asked: self.papers.asked, ..Papers::default() };
                let missing = self.restore();
                self.hush(cx);
                if !missing.is_empty() {
                    let titles: Vec<&str> = missing.iter().map(|c| c.title.as_str()).collect();
                    let are = if titles.len() > 1 { "tracks are" } else { "track is" };
                    self.say_on(format!("{} {are} not in the library: {}", titles.len(), titles.join(", ")), cx);
                }
                self.papers.missing = missing;
                self.head = 0.0;
                self.show_mix(1, cx);
                self.recall_view(cx);
            }
            Err(why) => self.say(why, cx),
        }
    }
    pub fn new_mix(&mut self, cx: &mut Context<Self>) {
        self.leave(cx);
        self.papers = Papers { done: self.papers.done.clone(), asked: self.papers.asked, ..Papers::default() };
        (self.mix, self.head) = (Mix::default(), 0.0);
        self.show_mix(1, cx);
    }
    pub fn duplicate_mix(&mut self, cx: &mut Context<Self>) {
        self.leave(cx);
        let name = format!("{} copy", self.papers.name());
        self.papers.id = None;
        self.papers.set_name(&name);
        self.papers.current = self.papers.snapshot(&self.mix);
        self.save_now();
        self.refresh(cx);
    }
    /// A copy stays among the deleted ones
    pub fn delete_mix(&mut self, cx: &mut Context<Self>) {
        self.leave(cx);
        if let Some(Err(why)) = self.papers.id.as_ref().map(|id| self.backend.delete_mix(id)) {
            return self.say(why, cx);
        }
        self.new_mix(cx);
    }
    fn leave(&mut self, cx: &mut Context<Self>) {
        self.stop(cx);
        self.flush();
        self.keep_view();
        self.menu = None;
        self.hold = None;
    }
    pub fn rename(&mut self, name: &str, cx: &mut Context<Self>) {
        self.papers.set_name(name);
        self.commit(None, cx);
        if !self.papers.is_untitled() {
            self.save(cx);
        }
        cx.notify();
    }
    /// Edits save themselves; this is for whoever wants to be told
    pub fn save(&mut self, cx: &mut Context<Self>) {
        if self.save_now() {
            self.say(format!("Saved as “{}”", self.papers.name()), cx);
        } else {
            cx.notify();
        }
    }

    pub fn ask_where_to_export(&mut self, format: Format, cx: &mut Context<Self>) {
        let (folder, name) = (export::folder(self.backend.home(), format), export::file_name(self.papers.name(), format));
        let asked = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = asked.await {
                let _ = this.update(cx, |me, cx| me.export(format, path, cx));
            }
        })
        .detach();
    }
    pub fn export(&mut self, format: Format, path: PathBuf, cx: &mut Context<Self>) {
        let bytes = format.write(self.papers.name(), &self.mix);
        self.in_background(
            // Straight into the file: the app of the App Store may write that one alone, and nothing beside it
            move |_| std::fs::write(&path, &bytes).map(|()| path).map_err(|e| format!("Cannot export: {e}")),
            cx,
            |me, path, cx| {
                me.say(format!("Exported to {}", path.file_name().unwrap_or_default().to_string_lossy()), cx);
            },
        );
    }

    /* ---------- saving ---------- */

    fn save_soon(&mut self, cx: &mut Context<Self>) {
        self.papers.waiting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_AFTER).await;
            let _ = this.update(cx, |me, cx| {
                me.papers.waiting = None;
                let write = me.writing();
                let written = cx.background_spawn(async move { write() });
                cx.spawn(async move |this, cx| {
                    if let Err(why) = written.await {
                        let _ = this.update(cx, |me, cx| me.say_on(why, cx));
                    }
                })
                .detach();
            });
        }));
    }
    /// Writes the files as they are now, unless something newer was written already
    fn writing(&mut self) -> impl FnOnce() -> Result<(), String> + Send + 'static {
        let papers = &mut self.papers;
        papers.asked += 1;
        let id = papers.id.get_or_insert_with(new_id).clone();
        let (number, done) = (papers.asked, papers.done.clone());
        let (mix, history, backend) = (papers.document(&id), papers.history.clone(), self.backend.clone());
        move || {
            let mut done = done.lock().unwrap();
            if *done < number {
                backend.save_mix(&mix, &history)?;
                *done = number;
            }
            Ok(())
        }
    }
    fn save_now(&mut self) -> bool {
        self.papers.waiting = None;
        let written = self.writing()();
        if let Err(why) = &written {
            self.message.clone_from(why);
        }
        written.is_ok()
    }
    /// Finishes any saving that is waiting or going on
    pub fn flush(&mut self) {
        if self.papers.waiting.is_some() {
            self.save_now();
        }
        drop(self.papers.done.lock());
    }
    fn hush(&mut self, cx: &mut Context<Self>) {
        self.say_on("", cx);
    }
}
