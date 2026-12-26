//! The open mix with everything that can be done to it; the views only show it and call its commands.
mod commands;
mod playing;
mod view;

use crate::backend::{Backend, MixSummary, Wave};
use crate::model::{Band, Mix, MixFile, Track};
use crate::timeline::{Hit, Hold, KeyPlace, Range};
use gpui::{AppContext, Context, RenderImage, Task};
pub use playing::REDRAW_EVERY;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
pub use view::View;

/// What the lines over the timeline show: a band of the transitions, or the master tempo of the whole mix
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Band(Band),
    Tempo,
}

pub struct Planner {
    backend: Backend,
    library: HashMap<String, Track>,
    asked: HashSet<String>,
    pub waves: HashMap<String, Arc<Wave>>,
    pub covers: HashMap<String, Arc<RenderImage>>,
    pub failed: HashMap<String, String>,
    pub mixes: Vec<MixSummary>,
    pub file: MixFile,
    pub mix: Mix,
    /// As it was after the last finished edit
    committed: Mix,
    undone: Vec<Mix>,
    done: Vec<Mix>,
    /// Index of the clip whose transition is selected
    pub selected: usize,
    pub shown: Shown,
    /// Mix second of the playhead
    pub head: f64,
    pub message: String,
    pub menu_open: bool,
    pub sound: playing::Playing,
    pub view: View,
    /// Where the view is kept
    kept: PathBuf,
    keeping: Option<Task<()>>,
    /// The mouse button is down
    pub hold: Option<Hold>,
    /// Where the mouse is on the timeline, and what is there
    pub pointer: Option<(f64, f64)>,
    pub hover: Hit,
    /// Where the keys in the title lines were painted last
    pub key_places: Vec<KeyPlace>,
    /// BPM between which the tempo line is drawn
    pub range: Range,
}

impl Planner {
    pub fn new(backend: Backend, kept: PathBuf, cx: &mut Context<Self>) -> Self {
        let planner = Self {
            backend,
            library: HashMap::new(),
            asked: HashSet::new(),
            waves: HashMap::new(),
            covers: HashMap::new(),
            failed: HashMap::new(),
            mixes: Vec::new(),
            file: MixFile::default(),
            mix: Mix::default(),
            committed: Mix::default(),
            undone: Vec::new(),
            done: Vec::new(),
            selected: 1,
            shown: Shown::Band(Band::Volume),
            head: 0.0,
            menu_open: false,
            message: "Reading the library…".into(),
            sound: playing::Playing::default(),
            view: View::default(),
            kept,
            keeping: None,
            hold: None,
            pointer: None,
            hover: Hit::Nothing,
            key_places: Vec::new(),
            range: Range::default(),
        };
        let backend = planner.backend.clone();
        planner.in_background(
            move || Ok((backend.library()?, backend.ask::<Vec<MixSummary>>("/mixes", &Value::Null)?)),
            cx,
            |me, ((tracks, note), mixes), cx| {
                me.library = tracks.into_iter().map(|t| (t.file.clone(), t)).collect();
                me.message = note.unwrap_or_default();
                me.mixes = mixes;
                let last = me.last_open().filter(|id| me.mixes.iter().any(|m| m.id == *id)).or(me.mixes.first().map(|m| m.id.clone()));
                match last {
                    Some(id) => me.open(&id, cx),
                    None => me.message = "There is no mix yet: make one in Mix Planner, then start this again".into(),
                }
            },
        );
        planner
    }

    /// Does slow work aside and takes what came of it; what went wrong is said
    fn in_background<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { work() }).await;
            let _ = this.update(cx, |me, cx| {
                match result {
                    Ok(value) => done(me, value, cx),
                    Err(why) => me.message = why,
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open(&mut self, id: &str, cx: &mut Context<Self>) {
        self.stop(cx);
        self.keep_view();
        let (backend, id) = (self.backend.clone(), id.to_string());
        self.in_background(
            move || backend.mix::<MixFile>(&id),
            cx,
            |me, file, cx| {
                let (mix, missing) = file.load(|f| me.library.get(f).cloned());
                me.message = if missing.is_empty() {
                    String::new()
                } else {
                    format!("Not in the library: {}", missing.iter().map(|c| c.title.as_str()).collect::<Vec<_>>().join(", "))
                };
                (me.file, me.committed, me.mix) = (file, mix.clone(), mix);
                (me.done, me.undone, me.hold) = (Vec::new(), Vec::new(), None);
                me.recall_view();
                me.keep_viewing(cx);
                me.analyse_all(cx);
                me.warm(cx);
            },
        );
    }

    /// Grid, waveform and cover of every track in the mix that has none yet
    fn analyse_all(&mut self, cx: &mut Context<Self>) {
        let tracks: Vec<Track> = self.mix.clips.iter().map(|c| c.track.clone()).collect();
        for track in tracks {
            if !self.asked.insert(track.file.clone()) {
                // Known since another mix was open
                if let Some(known) = self.library.get(&track.file).cloned() {
                    self.regrid(&known);
                }
                continue;
            }
            let (backend, file) = (self.backend.clone(), track.file.clone());
            self.in_background(
                move || Ok((backend.cover(&file), file)),
                cx,
                |me, (cover, file), _| {
                    me.covers.extend(cover.map(|c| (file, c)));
                },
            );
            let (backend, file) = (self.backend.clone(), track.file.clone());
            self.in_background(
                move || Ok((backend.analyse(track), file)),
                cx,
                |me, (found, file), cx| match found {
                    Ok((track, wave)) => {
                        me.waves.insert(file.clone(), Arc::new(wave));
                        me.regrid(&track);
                        me.library.insert(file, track);
                        // Lengths may have changed under a playing mix
                        me.sound_changed(cx);
                    }
                    Err(why) => {
                        me.failed.insert(file, why);
                    }
                },
            );
        }
    }
    /// What a track is found to be holds also for the steps of undo
    fn regrid(&mut self, track: &Track) {
        for mix in [&mut self.mix, &mut self.committed].into_iter().chain(&mut self.done).chain(&mut self.undone) {
            if mix.clips.iter().any(|c| c.track.file == track.file && c.track != *track) {
                mix.regrid(track);
            }
        }
        self.settle_view();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        self.file.take(&self.mix);
        let (backend, body) = (self.backend.clone(), json!(self.file));
        self.in_background(move || backend.ask::<Value>("/mix/save", &body), cx, |_, _, _| ());
    }
    fn save_grid(&self, track: &Track, cx: &mut Context<Self>) {
        let body =
            if track.corrected { json!({"file": track.file, "grid": track.grid, "phrases": track.phrases}) } else { json!({"file": track.file, "grid": null}) };
        let backend = self.backend.clone();
        self.in_background(move || backend.ask::<Value>("/grid", &body), cx, |_, _, _| ());
    }
}
