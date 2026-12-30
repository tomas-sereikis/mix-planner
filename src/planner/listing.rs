//! The list of what could go into the mix: what it is narrowed to, and what sounds alike.
use super::Planner;
use crate::backend::Collection;
use crate::model::folders::{is_in, Root, Tags, Tree};
use crate::model::search::{search, Criteria, KeyChoice, Match, SortBy};
use crate::model::Clip;
use crate::music::library::Track;
use crate::music::sounds::Alike;
use gpui::{Context, Task};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

const DAY: i64 = 86_400;
/// Between two looks at how far the measuring of the library is: soon at first, later the list should stay calm
const SOON: Duration = Duration::from_millis(2500);
const LATER: Duration = Duration::from_secs(12);
const ENOUGH: usize = 200;

/// Which track of the mix the list looks at
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OfferAfter {
    #[default]
    Playhead,
    Last,
    /// None: the key is the user's choice
    Own,
}
/// Lists that show certain tracks only, whatever the filters
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Special {
    /// Marked for this mix
    Maybe,
    /// Never to be offered
    Hidden,
}

/// What the list is narrowed to
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filters {
    /// Every key and tempo
    pub all: bool,
    pub key: String,
    /// ± %, none: any tempo
    pub tolerance: Option<f64>,
    pub only: Option<Special>,
    pub text: String,
    /// Positive: that year and newer; negative: up to that year; 0: any
    pub year: i32,
    /// In the last so many days; 0: any time
    pub added: i64,
    /// Paths; empty: all
    pub folders: Vec<String>,
    /// Tracks in folders with any of these; empty: all
    pub tags: Vec<String>,
}
impl Default for Filters {
    fn default() -> Self {
        Self { all: true, key: "1m".into(), tolerance: Some(6.0), only: None, text: String::new(), year: 0, added: 0, folders: Vec::new(), tags: Vec::new() }
    }
}

/// The tracks that sound like a chosen one. The first time they turn up little by little, as the library is measured
pub struct AlikeTo {
    pub file: String,
    pub title: String,
    pub known: HashMap<String, Alike>,
    pub busy: bool,
    asking: Option<Task<()>>,
}

pub struct Listing {
    pub filters: Filters,
    pub sort: SortBy,
    pub key_choice: KeyChoice,
    pub offer_after: OfferAfter,
    pub found: Vec<Match>,
    /// The highlighted row
    pub current: usize,
    /// It is to be brought into view
    pub reveal: bool,
    /// The clip whose track the list fits
    after: Option<u64>,
    pub alike: Option<AlikeTo>,
    /// The track whose likes were narrowed to a key by hand
    keyed_for: Option<String>,
    pub tree: Tree,
    roots: Vec<Root>,
    pub traktor: Collection,
    /// How many tracks are marked for this mix and not in it yet, and how many are hidden
    pub maybe: usize,
    pub hidden: usize,
}

impl Listing {
    pub fn new(key_choice: KeyChoice, offer_after: OfferAfter) -> Self {
        Self {
            filters: Filters::default(),
            sort: SortBy::default(),
            key_choice,
            offer_after,
            found: Vec::new(),
            current: 0,
            reveal: false,
            after: None,
            alike: None,
            keyed_for: None,
            tree: Tree::default(),
            roots: Vec::new(),
            traktor: Collection::default(),
            maybe: 0,
            hidden: 0,
        }
    }
    pub(super) fn library_changed(&mut self, tracks: &[Track], roots: Vec<Root>, tags: &Tags, traktor: Collection) {
        (self.roots, self.traktor) = (roots, traktor);
        self.set_tags(tags, tracks);
    }
    pub(super) fn set_tags(&mut self, tags: &Tags, tracks: &[Track]) {
        self.tree = Tree::new(&self.roots, tags, tracks.iter().map(|t| t.file.as_str()));
    }
    /// The tree tells how many there are in each folder, also in those that are not chosen
    fn narrow_to_folders(&mut self, found: &mut Vec<Match>) {
        let Filters { folders, tags, only, .. } = &mut self.filters;
        // One that is gone would hide everything
        folders.retain(|f| self.tree.get(f).is_some());
        let known = self.tree.tags();
        tags.retain(|t| known.contains(t));
        let everywhere = only.is_some();
        if !everywhere && !tags.is_empty() {
            self.tree.keep(found, |f| f.tags.iter().any(|t| tags.contains(t)));
        }
        self.tree.show_found(found);
        if !everywhere && !folders.is_empty() {
            self.tree.keep(found, |f| folders.contains(&f.path));
        }
    }
    /// What sounds alike is looked for in every key, until a key is chosen for it
    pub fn any_key_does(&self) -> bool {
        self.alike.as_ref().is_some_and(|a| self.keyed_for.as_ref() != Some(&a.file))
    }
    fn use_key(&mut self) {
        self.keyed_for = self.alike.as_ref().map(|a| a.file.clone());
    }
    fn go_to_top(&mut self) {
        (self.current, self.reveal) = (0, true);
    }
}

impl Planner {
    /// The clip that what the list offers would follow
    pub fn goes_after(&self) -> Option<&Clip> {
        match self.list.offer_after {
            OfferAfter::Last => self.mix.clips.last(),
            _ => self.mix.clip_at(self.head),
        }
    }
    /// The master tempo of the place that is looked at: everything is played at it, whatever its own is
    pub fn offered_bpm(&self) -> f64 {
        self.mix.bpm_at(if self.list.offer_after == OfferAfter::Last { self.mix.total() } else { self.head })
    }
    /// Searches anew. Call after anything the list depends on has changed
    pub fn offer(&mut self, cx: &mut Context<Self>) {
        let used: HashSet<&str> = self.mix.clips.iter().map(|c| c.track.file.as_str()).collect();
        let papers = &self.papers;
        self.list.maybe = self.tracks.iter().filter(|t| papers.is_maybe(&t.file) && !used.contains(t.file.as_str())).count();
        self.list.hidden = self.tracks.iter().filter(|t| t.hidden).count();
        // The list of the last one closes with it
        if self.list.hidden == 0 && self.list.filters.only == Some(Special::Hidden) {
            self.list.filters.only = None;
        }
        let (list, bpm) = (&self.list, self.offered_bpm());
        let filters = &list.filters;
        let is_maybe = |t: &Track| !t.hidden && papers.is_maybe(&t.file);
        let is_hidden = |t: &Track| t.hidden;
        let only = filters.only.map(|special| if special == Special::Maybe { &is_maybe as &dyn Fn(&Track) -> bool } else { &is_hidden });
        let criteria = Criteria {
            key: (!filters.all).then_some(filters.key.as_str()),
            any_key: list.any_key_does(),
            key_choice: list.key_choice,
            bpm,
            tolerance: filters.tolerance.filter(|_| !filters.all),
            text: &filters.text,
            year: filters.year,
            since: if filters.added > 0 { (crate::store::now_ms() / 1000) as i64 - filters.added * DAY } else { 0 },
            only,
            alike: list.alike.as_ref().map(|a| &a.known),
            used,
            sort: list.sort,
        };
        let mut found = search(&self.tracks, &self.texts, &criteria);
        self.list.narrow_to_folders(&mut found);
        self.list.found = found;
        self.list.current = self.list.current.min(self.list.found.len().saturating_sub(1));
        cx.notify();
    }
    /// The filters were changed: a new list, from its top
    pub fn search_anew(&mut self, cx: &mut Context<Self>) {
        self.list.go_to_top();
        self.offer(cx);
    }

    /// Offers what fits after the track at the playhead, or after the last one
    pub(super) fn follow_mix(&mut self) {
        self.look_after(false);
        // With one's own filters the list stays where it is
        if self.list.offer_after != OfferAfter::Own {
            self.list.go_to_top();
        }
    }
    /// The playhead moved: a new list when it came to another track
    pub fn follow_head(&mut self, cx: &mut Context<Self>) {
        if self.goes_after().map(|c| c.id) == self.list.after {
            return;
        }
        self.look_after(true);
        if self.list.offer_after != OfferAfter::Own {
            self.search_anew(cx);
        }
    }
    /// `keep_all`: only if the user is not looking at everything
    fn look_after(&mut self, keep_all: bool) {
        let after = self.goes_after().map(|c| (c.id, c.last_key()));
        self.list.after = after.as_ref().map(|a| a.0);
        if self.list.offer_after == OfferAfter::Own {
            return;
        }
        if !keep_all {
            self.list.filters.all = after.is_none();
        }
        if let Some((_, key)) = after.filter(|(_, key)| !key.is_empty()) {
            self.list.filters.key = key;
        }
    }
    pub fn set_offer_after(&mut self, after: OfferAfter, cx: &mut Context<Self>) {
        self.list.offer_after = after;
        self.follow_mix();
        self.search_anew(cx);
    }

    /* ---------- filters ---------- */

    /// Choosing a key or tempo turns ALL off
    fn set_filter(&mut self, change: impl FnOnce(&mut Filters), cx: &mut Context<Self>) {
        (self.list.filters.all, self.list.filters.only) = (false, None);
        change(&mut self.list.filters);
        self.search_anew(cx);
    }
    /// The user's own key, or ALL: it is kept from now on, whatever is added to the mix
    pub fn toggle_all(&mut self, cx: &mut Context<Self>) {
        self.list.offer_after = OfferAfter::Own;
        let all = !self.list.filters.all;
        self.set_filter(|f| f.all = all, cx);
    }
    /// What leaves tracks out of the list now, in words
    pub fn narrowed_by(&self) -> Vec<String> {
        let f = &self.list.filters;
        let mut by = Vec::new();
        if f.only.is_some() {
            return by;
        }
        // A search by words looks through every key and tempo
        if !f.all && f.text.trim().is_empty() {
            if !self.list.any_key_does() {
                let choice = match self.list.key_choice {
                    KeyChoice::Exact => "exact",
                    KeyChoice::Matching => "matching",
                    KeyChoice::Smooth => "smooth",
                    KeyChoice::Up => "energy ↑",
                    KeyChoice::Down => "energy ↓",
                    KeyChoice::Mood => "mood",
                };
                by.push(format!("{} {choice}", f.key));
            }
            by.extend(f.tolerance.map(|t| format!("BPM ±{t}%")));
        }
        if f.year != 0 {
            by.push(if f.year > 0 { format!("{} and newer", f.year) } else { format!("up to {}", -f.year) });
        }
        if f.added > 0 {
            by.push(format!("last {} days", f.added));
        }
        match f.folders.as_slice() {
            [] => (),
            [one] => by.push(format!("in {}", one.rsplit('/').next().unwrap_or(one))),
            more => by.push(format!("in {} folders", more.len())),
        }
        by.extend(f.tags.iter().cloned());
        by
    }
    /// Takes everything away that leaves tracks out, the folders too
    pub fn show_everything(&mut self, cx: &mut Context<Self>) {
        self.list.alike = None;
        self.list.filters.folders.clear();
        self.show_all_here(cx);
    }
    /// Everything there is in the chosen folders
    pub fn show_all_here(&mut self, cx: &mut Context<Self>) {
        self.list.offer_after = OfferAfter::Own;
        let folders = std::mem::take(&mut self.list.filters.folders);
        self.list.filters = Filters { folders, key: self.list.filters.key.clone(), tolerance: self.list.filters.tolerance, ..Filters::default() };
        self.search_anew(cx);
    }
    /// Tracks in the chosen folders, whatever the filters
    pub fn count_here(&self) -> usize {
        let chosen = &self.list.filters.folders;
        if chosen.is_empty() {
            return self.tracks.len();
        }
        // One inside another that is chosen too is counted with it
        let inside = |path: &str| chosen.iter().any(|f| f != path && is_in(path, f));
        chosen.iter().filter(|f| !inside(f)).filter_map(|f| self.list.tree.get(f)).map(|f| f.total).sum()
    }
    /// A text search looks past the key, so it is cleared
    pub fn choose_key(&mut self, key: &str, cx: &mut Context<Self>) {
        self.list.offer_after = OfferAfter::Own;
        self.list.use_key();
        self.set_filter(
            |f| {
                f.text.clear();
                f.key = key.into();
            },
            cx,
        );
    }
    pub fn step_key(&mut self, by: i32, cx: &mut Context<Self>) {
        let (number, mode) = self.key_parts();
        self.choose_key(&format!("{}{mode}", (number - 1 + by).rem_euclid(12) + 1), cx);
    }
    pub fn toggle_key_mode(&mut self, cx: &mut Context<Self>) {
        let (number, mode) = self.key_parts();
        self.choose_key(&format!("{number}{}", if mode == 'm' { 'd' } else { 'm' }), cx);
    }
    fn key_parts(&self) -> (i32, char) {
        let key = &self.list.filters.key;
        (key.trim_end_matches(['m', 'd']).parse().unwrap_or(1), if key.ends_with('d') { 'd' } else { 'm' })
    }
    pub fn set_key_choice(&mut self, choice: KeyChoice, cx: &mut Context<Self>) {
        self.list.key_choice = choice;
        self.list.use_key();
        self.set_filter(|_| (), cx);
    }
    pub fn set_tolerance(&mut self, tolerance: Option<f64>, cx: &mut Context<Self>) {
        self.set_filter(|f| f.tolerance = tolerance, cx);
    }
    /// These two hold also while looking at everything
    pub fn set_year(&mut self, year: i32, cx: &mut Context<Self>) {
        self.list.filters.year = year;
        self.search_anew(cx);
    }
    pub fn set_added(&mut self, days: i64, cx: &mut Context<Self>) {
        self.list.filters.added = days;
        self.search_anew(cx);
    }
    pub fn toggle_special(&mut self, special: Special, cx: &mut Context<Self>) {
        let only = &mut self.list.filters.only;
        *only = (*only != Some(special)).then_some(special);
        self.search_anew(cx);
    }
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.list.filters.text != text {
            self.list.filters.text = text.into();
            self.search_anew(cx);
        }
    }
    /// A second press on a heading goes back to the best match first
    pub fn sort_by(&mut self, sort: SortBy, cx: &mut Context<Self>) {
        self.list.sort = if self.list.sort == sort { SortBy::Match } else { sort };
        self.search_anew(cx);
    }

    /* ---------- the highlighted row ---------- */

    pub fn current_file(&self) -> Option<String> {
        self.list.found.get(self.list.current).map(|m| self.tracks[m.index].file.clone())
    }
    pub fn highlight(&mut self, row: usize, cx: &mut Context<Self>) {
        self.list.current = row;
        cx.notify();
    }
    /// Highlights a track of the mix; if the filters leave it out, among all the tracks of its folder
    pub fn show_in_list(&mut self, file: &str, cx: &mut Context<Self>) {
        let row = |me: &Self| me.list.found.iter().position(|m| me.tracks[m.index].file == file);
        let mut place = row(self);
        if place.is_none() {
            self.list.alike = None;
            let folder = self.list.tree.folders.iter().map(|f| &f.path).filter(|f| is_in(file, f)).max_by_key(|f| f.len());
            self.list.filters.folders = folder.cloned().into_iter().collect();
            self.show_all_here(cx);
            place = row(self);
        }
        let Some(place) = place else {
            return self.say("This track is not in the list: it is hidden, or its folder is gone", cx);
        };
        // The list no longer changes with the playhead, or the track would be gone again
        self.list.offer_after = OfferAfter::Own;
        (self.list.current, self.list.reveal) = (place, true);
        cx.notify();
    }
    pub fn step_row(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(last) = self.list.found.len().checked_sub(1) else { return };
        self.list.current = self.list.current.saturating_add_signed(by).min(last);
        self.list.reveal = true;
        // While listening, the arrows flip through the list by ear
        if self.sound.listened().is_some() {
            self.listen_to_current(cx);
        }
        cx.notify();
    }
    /// Semitones a track of the list is tried higher
    pub fn tuned(&self, file: &str) -> i32 {
        self.tuned.get(file).copied().unwrap_or(0)
    }
    /// Tries a track in another key: it is heard so at once, from where it was
    pub fn tune(&mut self, file: &str, semitones: i32, cx: &mut Context<Self>) {
        if semitones == 0 {
            self.tuned.remove(file);
        } else {
            self.tuned.insert(file.into(), semitones);
        }
        let share = self.sound.listened_share().filter(|_| self.sound.listened().is_some_and(|f| f == file));
        self.listen(file, share, cx);
    }
    /// Starts quick listening, or stops it on the track already heard
    pub fn listen_to_current(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.current_file() else { return };
        if self.sound.listened() == Some(&file) {
            self.stop(cx);
        } else {
            self.listen(&file, None, cx);
        }
    }
    /// A candidate for this mix, to decide later
    pub fn toggle_maybe(&mut self, file: &str, cx: &mut Context<Self>) {
        self.papers.toggle_maybe(file);
        self.commit(None, cx);
        self.offer(cx);
    }

    /* ---------- what sounds alike ---------- */

    /// Lists the tracks that sound like this one. The filters still hold
    pub fn find_alike(&mut self, file: &str, cx: &mut Context<Self>) {
        let Some(track) = self.require_playable(file, cx) else { return };
        self.list.alike = Some(AlikeTo { file: track.file, title: track.title, known: HashMap::new(), busy: true, asking: None });
        self.ask_for_alike(cx);
        self.search_anew(cx);
    }
    pub fn stop_alike(&mut self, cx: &mut Context<Self>) {
        self.list.alike = None;
        self.search_anew(cx);
    }
    fn ask_for_alike(&mut self, cx: &mut Context<Self>) {
        let Some(track) = self.list.alike.as_ref().and_then(|a| self.track(&a.file)).cloned() else { return };
        let (file, all) = (track.file.clone(), self.tracks.clone());
        self.in_background(
            move |backend| Ok(backend.similar(track, all)),
            cx,
            move |me, reply, cx| {
                let Some(alike) = me.list.alike.as_mut().filter(|a| a.file == file) else { return };
                match reply {
                    Ok(reply) => {
                        alike.known = reply.alike.into_iter().map(|a| (a.file.clone(), a)).collect();
                        alike.busy = reply.busy;
                        let wait = if alike.known.len() < ENOUGH { SOON } else { LATER };
                        alike.asking = reply.busy.then(|| {
                            cx.spawn(async move |this, cx| {
                                cx.background_executor().timer(wait).await;
                                let _ = this.update(cx, Self::ask_for_alike);
                            })
                        });
                        me.offer(cx);
                    }
                    Err(why) => {
                        me.stop_alike(cx);
                        me.say(why, cx);
                    }
                }
            },
        );
    }
    /// Tracks of the library that can be compared
    pub fn comparable(&self) -> usize {
        self.tracks.iter().filter(|t| t.bpm.is_some()).count()
    }
}
