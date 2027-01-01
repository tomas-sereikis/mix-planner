//! The library in the memory: reading it, and finding out more about its tracks.
use super::Planner;
use crate::model::search::searchable;
use crate::model::Track;
use crate::music::library;
use crate::music::unknown;
use gpui::Context;
use std::sync::Arc;
use std::time::Duration;

pub(super) const AWAY: &str = "This track is on a disk that is not connected";
/// Between two looks at which tracks were measured meanwhile
const MEASURED_EVERY: Duration = Duration::from_secs(2);

impl Planner {
    pub fn reload_library(&mut self, cx: &mut Context<Self>) {
        self.say_on("Reading the library…", cx);
        self.read_library(cx, |me, cx| {
            me.say_on("", cx);
            me.settle_library(None, cx);
        });
    }
    /// The same without a word, unless something went wrong
    pub(super) fn read_again(&mut self, wrong: Option<String>, cx: &mut Context<Self>) {
        self.read_library(cx, |me, cx| me.settle_library(wrong, cx));
    }
    fn settle_library(&mut self, wrong: Option<String>, cx: &mut Context<Self>) {
        self.refresh(cx);
        if let Some(why) = wrong.or_else(|| self.wrong_library.clone()) {
            self.say(why, cx);
        }
    }
    pub(super) fn read_library(&mut self, cx: &mut Context<Self>, done: impl FnOnce(&mut Self, &mut Context<Self>) + 'static) {
        self.in_background(
            |backend| Ok(backend.library()),
            cx,
            |me, library, cx| {
                (me.wrong_library, me.has_read) = (library.note, true);
                let highlighted = me.current_file();
                me.texts = library.tracks.iter().map(searchable).collect();
                me.places = library.tracks.iter().enumerate().map(|(i, t)| (t.file.clone(), i)).collect();
                me.tracks = library.tracks;
                me.list.library_changed(&me.tracks, library.roots, &library.tags, library.traktor);
                me.rows.forget_missing();
                if library.measuring {
                    me.ask_for_measured(cx);
                }
                me.meet_library(cx);
                done(me, cx);
                // New tracks on top do not move the highlight to another one
                let row = highlighted.and_then(|f| me.list.found.iter().position(|m| me.tracks[m.index].file == f));
                me.list.current = row.unwrap_or(me.list.current);
            },
        );
    }
    /// Tracks Traktor does not know get their tempo and key little by little
    fn ask_for_measured(&mut self, cx: &mut Context<Self>) {
        self.measuring = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(MEASURED_EVERY).await;
            let _ = this.update(cx, |me, cx| {
                let unknown = me.tracks.iter().filter(|t| !t.measured && !unknown::is_known(t)).cloned().collect();
                me.in_background(
                    move |backend| Ok(backend.measured(unknown)),
                    cx,
                    |me, (found, busy), cx| {
                        let changed = !found.is_empty() || !busy;
                        for track in found {
                            if let Some(&i) = me.places.get(&track.file) {
                                me.tracks[i] = track;
                            }
                        }
                        me.measuring = None;
                        if busy {
                            me.ask_for_measured(cx);
                        }
                        if changed {
                            me.meet_library(cx);
                            me.offer(cx);
                        }
                    },
                );
            });
        }));
    }

    pub fn track(&self, file: &str) -> Option<&library::Track> {
        self.places.get(file).map(|&i| &self.tracks[i])
    }
    pub(super) fn track_mut(&mut self, file: &str) -> Option<&mut library::Track> {
        self.places.get(file).map(|&i| &mut self.tracks[i])
    }
    /// As it can be laid on the timeline; none: it is not in the library, or its tempo is not known
    pub(super) fn playable(&self, file: &str) -> Option<Track> {
        self.grids.get(file).cloned().or_else(|| Track::of(self.track(file)?))
    }
    /// Says why, when a track cannot be laid on the timeline
    pub(super) fn require_playable(&mut self, file: &str, cx: &mut Context<Self>) -> Option<Track> {
        if self.ask_to_open(file, cx) {
            return None;
        }
        if self.track(file).is_some_and(|t| t.away) {
            self.say(AWAY, cx);
            return None;
        }
        let track = self.playable(file);
        if track.is_none() {
            let why = if self.measuring.is_some() { "is still being analysed, try again in a moment" } else { "has no tempo that could be found" };
            let title = self.track(file).map(|t| t.title.clone()).unwrap_or_default();
            self.say(format!("{title} {why}"), cx);
        }
        track
    }

    /// All that can be known about the tracks of the mix is
    pub(super) fn is_analysed(&self) -> bool {
        let done = |file: &String| self.waves.contains_key(file) || self.failed.contains(file);
        self.mix.clips.iter().all(|c| c.track.gone || done(&c.track.file))
    }
    /// Works out the grid and waveform of every track in the mix that has none yet
    pub(super) fn analyse_all(&mut self, cx: &mut Context<Self>) {
        let tracks: Vec<Track> = self.mix.clips.iter().map(|c| c.track.clone()).filter(|t| !t.is_silent() && !self.asked.contains(&t.file)).collect();
        for track in tracks {
            // What the mix remembers will do while nobody else knows the tempo
            let Some((bpm, grid)) = self.track(&track.file).map(|t| (t.bpm.unwrap_or(track.bpm), t.grid)) else { continue };
            if !self.asked.insert(track.file.clone()) {
                continue;
            }
            let (file, title) = (track.file.clone(), track.title.clone());
            self.in_background(
                move |backend| Ok(backend.analyse(track, bpm, grid)),
                cx,
                move |me, found, cx| match found {
                    Ok((track, wave)) => {
                        if let Some(listed) = me.track_mut(&file).filter(|t| t.tempos.is_none() || !track.tempos.0.is_empty()) {
                            listed.tempos = Some(track.tempos.clone());
                        }
                        me.waves.insert(file.clone(), Arc::new(wave));
                        me.mix.regrid(&track);
                        me.grids.insert(file, track);
                        // Clips that were not cut by hand follow their track, which is no edit of the mix
                        if me.hold.is_none() {
                            me.papers.note(&me.mix);
                        }
                        me.settle_view();
                        me.head_is_laid();
                        me.sound_changed(cx);
                        me.resume_export(cx);
                        cx.notify();
                    }
                    Err(why) => {
                        me.say(format!("{title}: {why}"), cx);
                        // It is tried again when it is added again
                        me.asked.remove(&file);
                        me.failed.insert(file);
                        me.resume_export(cx);
                    }
                },
            );
        }
    }
    /// A grid was moved by hand, or that was undone
    pub(super) fn keep_grid(&mut self, track: Track, cx: &mut Context<Self>) {
        if let Some((wave, true)) = self.waves.get(&track.file).map(|w| w.along(&track)) {
            self.waves.insert(track.file.clone(), Arc::new(wave));
        }
        self.grids.insert(track.file.clone(), track.clone());
        self.in_background(move |backend| backend.save_grid(&track), cx, |_, (), _| ());
    }

    /// Kept by this app; Traktor's collection is not written to
    pub fn rate(&mut self, file: &str, stars: u8, cx: &mut Context<Self>) {
        let Some(track) = self.track_mut(file) else { return };
        // Once more on the same star takes the rating off
        track.stars = if track.stars == stars { 0 } else { stars };
        let (file, stars) = (file.to_string(), track.stars);
        self.in_background(move |backend| backend.rate(&file, stars), cx, |_, (), _| ());
        self.offer(cx);
    }
    /// Never offers a track again, or offers it as before. What is in a mix stays there
    pub fn hide(&mut self, file: &str, cx: &mut Context<Self>) {
        let Some(track) = self.track_mut(file) else { return };
        track.hidden = !track.hidden;
        let (file, hidden) = (file.to_string(), track.hidden);
        if hidden && self.sound.listened() == Some(&file) {
            self.stop(cx);
        }
        self.in_background(move |backend| backend.hide(&file, hidden), cx, |_, (), _| ());
        self.offer(cx);
    }
}
