//! The open mix with everything that can be done to it, and the list of what could go into it.
//! The views only show this and call its commands.
mod carrying;
mod changing;
mod commands;
mod document;
mod exporting;
mod folders;
mod gone;
mod listing;
mod memory;
mod playing;
mod rows;
mod tracks;
mod view;

use crate::backend::{Backend, Wave};
use crate::model::{Band, Mix, Track};
use crate::music::library;
use crate::store::MixSummary;
pub use crate::timeline::{Button, Hit};
use crate::timeline::{Hold, KeyPlace, Looping, Range};
use gpui::{AppContext, Context, Pixels, Point, Task};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

pub use carrying::Carried;
pub use document::Papers;
pub use exporting::{Exporting, Progress, EVERY};
pub use folders::TreeView;
pub use listing::{Filters, Listing, OfferAfter, Special};
pub use memory::window_place;
pub use playing::{Sound, REDRAW_EVERY};
pub use rows::Rows;
pub use view::View;

/// What the lines over the timeline show: a band of the transitions, or the master tempo of the whole mix
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shown {
    Band(Band),
    /// The key of each track
    Key,
    Tempo,
}
/// Whose key was pressed
#[derive(Debug, Clone, PartialEq)]
pub enum KeyOf {
    /// A track of the list, by its file
    Track(String),
    /// A clip, by its number
    Clip(u64),
}
/// The menu that is open
#[derive(Debug, Clone, PartialEq)]
pub enum Menu {
    /// `sure`: a second press on Delete does it
    Mixes {
        sure: bool,
    },
    After,
    Year,
    Added,
    /// Of a folder of the tree, by its path
    Folder(String, Point<Pixels>),
    /// Its tags
    Tags(String, Point<Pixels>),
    Traktor,
    Export,
    /// Of a track of the list, by its file, at a place of the window
    Track(String, Point<Pixels>),
    /// Of a clip of the timeline, by its number
    Clip(u64, Point<Pixels>),
    /// Of a cut: the number of its clip, and the track second
    Cut(u64, f64, Point<Pixels>),
    Key(KeyOf, Point<Pixels>),
    /// How loud a clip is
    Volume(u64, Point<Pixels>),
    /// Of a clip that changes its tempo
    Tempo(u64, Point<Pixels>),
}
pub struct Planner {
    backend: Backend,
    /// The library in its own order, and what a search looks through
    pub tracks: Vec<library::Track>,
    texts: Vec<String>,
    places: HashMap<String, usize>,
    /// Tracks as the analysis found them, or the user corrected them
    grids: HashMap<String, Track>,
    asked: HashSet<String>,
    pub waves: HashMap<String, Arc<Wave>>,
    pub failed: HashSet<String>,
    /// The tempo or key of some tracks is being worked out
    measuring: Option<Task<()>>,
    /// Changes of tempo are looked for, and where that was tried already
    looking: Option<Task<()>>,
    tried: HashSet<String>,
    pub rows: Rows,
    pub list: Listing,
    pub mixes: Vec<MixSummary>,
    pub papers: Papers,
    pub mix: Mix,
    /// Index of the clip whose transition is selected
    pub selected: usize,
    pub shown: Shown,
    /// Mix second of the playhead
    pub head: f64,
    /// The mix when the playhead was last put in its place: after an edit it stays on the same music
    laid: Mix,
    pub message: String,
    hushing: Option<Task<()>>,
    pub menu: Option<Menu>,
    pub sound: playing::Playing,
    pub view: View,
    memory: memory::Memory,
    /// The same as it is in its file
    written: Option<memory::Memory>,
    keeping: Option<Task<()>>,
    /// The mouse button is down on the timeline
    pub hold: Option<Hold>,
    /// Where the mouse is on the timeline, and what is there
    pub pointer: Option<(f64, f64)>,
    pub hover: Hit,
    pub looping: Looping,
    /// Tracks of the list that are tried in another key, by file: semitones. They come into the mix so
    tuned: HashMap<String, i32>,
    /// Where the keys in the title lines were painted last
    pub key_places: Vec<KeyPlace>,
    /// BPM between which the tempo line is drawn
    pub range: Range,
    pub carried: Option<Carried>,
    /// Left edge and width of the waveforms in the list
    pub wave_column: (Pixels, Pixels),
    /// SAVE was pressed on a mix without a name: the cursor goes to the field
    pub wants_name: bool,
    /// The tags of a folder were opened: the cursor goes to their field
    pub wants_tag: bool,
    /// Feedback was pressed
    pub wants_letter: bool,
    /// The edge of the folder tree is held: its width less the place of the mouse when it was taken
    pub tree_edge: Option<f32>,
    pub exporting: Exporting,
    watching: Option<Task<()>>,
    /// What was wrong when the library was read last
    wrong_library: Option<String>,
    /// It was read at least once
    has_read: bool,
}

/// Something changed that only the timeline and the bar show: the list need not be drawn anew
pub struct Moved;
impl gpui::EventEmitter<Moved> for Planner {}

impl Planner {
    pub fn new(backend: Backend, cx: &mut Context<Self>) -> Self {
        let memory = memory::Memory::read(&backend.window_file());
        let exporting = Exporting::new(backend.export_settings());
        crate::app_menu::set(exporting.set.auto, cx);
        let mut planner = Self {
            backend,
            tracks: Vec::new(),
            texts: Vec::new(),
            places: HashMap::new(),
            grids: HashMap::new(),
            asked: HashSet::new(),
            waves: HashMap::new(),
            failed: HashSet::new(),
            measuring: None,
            looking: None,
            tried: HashSet::new(),
            rows: Rows::default(),
            list: Listing::new(memory.key_choice, memory.offer_after),
            mixes: Vec::new(),
            papers: Papers::default(),
            mix: Mix::default(),
            selected: 1,
            shown: Shown::Band(Band::Volume),
            head: 0.0,
            laid: Mix::default(),
            message: String::new(),
            hushing: None,
            menu: None,
            sound: playing::Playing::default(),
            view: View::default(),
            memory,
            written: None,
            keeping: None,
            hold: None,
            pointer: None,
            hover: Hit::Nothing,
            looping: Looping::default(),
            tuned: HashMap::new(),
            key_places: Vec::new(),
            range: Range::default(),
            carried: None,
            wave_column: Default::default(),
            wants_name: false,
            wants_tag: false,
            wants_letter: false,
            tree_edge: None,
            exporting,
            watching: None,
            wrong_library: None,
            has_read: false,
        };
        planner.view.follow = planner.memory.follow;
        planner.keep_watching(cx);
        planner.watch_folders(cx);
        planner.say_on("Reading the library…", cx);
        planner.read_library(cx, |me, cx| {
            me.say_on(me.wrong_library.clone().unwrap_or_default(), cx);
            me.mixes = me.backend.mixes();
            let known = |id: &String| me.mixes.iter().any(|m| m.id == *id);
            match me.memory.mix.clone().filter(known).or(me.mixes.first().map(|m| m.id.clone())) {
                Some(id) => me.open(&id, cx),
                None => me.new_mix(cx),
            }
        });
        planner
    }

    /// Does slow work aside and takes what came of it; what went wrong is said
    fn in_background<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Backend) -> Result<T, String> + Send + 'static,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { work(&backend) }).await;
            let _ = this.update(cx, |me, cx| match result {
                Ok(value) => done(me, value, cx),
                Err(why) => me.say(why, cx),
            });
        })
        .detach();
    }

    /// Shows a message for a few seconds
    pub fn say(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.say_on(message, cx);
        self.hushing = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(6)).await;
            let _ = this.update(cx, |me, cx| {
                me.message.clear();
                cx.notify();
            });
        }));
    }
    /// The same until the next message
    fn say_on(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.message = message.into();
        self.hushing = None;
        cx.notify();
    }

    pub fn is_reading(&self) -> bool {
        !self.has_read
    }

    /// Opens a menu, or closes it if it is open
    pub fn toggle_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        if matches!(menu, Menu::Mixes { .. }) {
            self.flush();
            self.mixes = self.backend.mixes();
        }
        self.menu = (self.menu.as_ref() != Some(&menu)).then_some(menu);
        cx.notify();
    }
    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }
}
