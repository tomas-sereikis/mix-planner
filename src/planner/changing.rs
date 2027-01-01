//! Tracks that change their tempo on the way: finding them in the library, and what the mix does about them.
use super::Planner;
use crate::model::{GridChange, GridState};
use gpui::Context;
use std::time::Duration;

/// The library is looked through when everything that is waited for is done
const LATER: Duration = Duration::from_secs(20);
const EVERY: Duration = Duration::from_secs(8);

impl Planner {
    fn clip_of(&self, id: u64) -> Option<usize> {
        self.mix.clips.iter().position(|c| c.id == id)
    }
    pub fn go_along(&mut self, id: u64, along: bool, cx: &mut Context<Self>) {
        let Some(j) = self.clip_of(id) else { return };
        self.mix.go_along(j, along);
        self.changed(cx);
        if along {
            self.say("The mix changes its tempo with this track and stays there. TEMPO shows the line", cx);
        }
    }
    pub fn end_at_change(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(j) = self.clip_of(id) else { return };
        if self.mix.end_at_change(j) {
            self.changed(cx);
        } else {
            self.say("A track keeps at least 32 beats: there are fewer before the change", cx);
        }
    }
    /// Tempos of its own that were found for a track, but that it does not have by the user's word
    pub fn other_tempos(&self, j: usize) -> bool {
        let track = &self.mix.clips[j].track;
        track.tempos.0.is_empty() && self.track(&track.file).and_then(|t| t.tempos.as_ref()).is_some_and(|t| !t.0.is_empty())
    }
    /// The track has one tempo whatever was found, or has those that were found after all
    pub fn correct_tempos(&mut self, id: u64, changing: bool, cx: &mut Context<Self>) {
        let Some(j) = self.clip_of(id) else { return };
        let mut track = self.mix.clips[j].track.clone();
        if !self.waves.contains_key(&track.file) {
            return self.say("This track is still being analysed", cx);
        }
        let found = self.track(&track.file).and_then(|t| t.tempos.clone()).filter(|_| changing).unwrap_or_default();
        let before = GridState::of(&track);
        if !changing {
            self.mix.go_along(j, false);
        }
        track.correct_tempos(found);
        self.mix.regrid(&track);
        let change = GridChange { file: track.file.clone(), before, after: GridState::of(&track) };
        self.keep_grid(track, cx);
        self.changed_with(Some(change), cx);
    }

    /// From now on tracks of the library that change their tempo are found little by little
    pub fn look_for_changes(&mut self, cx: &mut Context<Self>) {
        self.looking = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LATER).await;
            loop {
                let Ok(()) = this.update(cx, Self::take_changes) else { return };
                cx.background_executor().timer(EVERY).await;
            }
        }));
    }
    pub fn take_changes(&mut self, cx: &mut Context<Self>) {
        let (found, busy) = self.backend.found_changes();
        let mut shown = false;
        for (file, tempos) in found {
            // What the mix knows of a track is more exact, so it shows the same
            if let Some(track) = self.track_mut(&file) {
                shown |= !tempos.0.is_empty() && track.tempos.as_ref() != Some(&tempos);
                track.tempos = Some(tempos);
            }
        }
        if shown {
            self.offer(cx);
        }
        if !busy {
            let unknown = |t: &&crate::music::library::Track| t.tempos.is_none() && !t.away && t.bpm.is_some();
            let files: Vec<_> =
                self.tracks.iter().filter(unknown).map(|t| (t.file.clone(), t.bpm.zip(t.grid))).filter(|f| self.tried.insert(f.0.clone())).collect();
            self.backend.look_for_changes(files);
        }
    }
}
