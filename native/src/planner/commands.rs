use super::{Planner, Shown};
use crate::model::{usual, Edge, LevelName, Mix, PlacedTempo, FASTEST, SLOWEST};
use gpui::Context;
use std::time::Duration;

/// Steps back that are remembered
const STEPS: usize = 200;

impl Planner {
    /// Call after every finished edit. A mix that is playing plays on
    pub fn changed(&mut self, cx: &mut Context<Self>) {
        self.commit(cx);
        self.sound_changed(cx);
    }
    fn commit(&mut self, cx: &mut Context<Self>) {
        if self.mix != self.committed {
            self.done.push(std::mem::replace(&mut self.committed, self.mix.clone()));
            if self.done.len() > STEPS {
                self.done.remove(0);
            }
            self.undone.clear();
            self.save(cx);
        }
        self.refresh(cx);
    }
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.select(self.selected);
        self.head = self.head.min(self.mix.total());
        self.warm(cx);
        cx.notify();
    }
    pub fn select(&mut self, j: usize) {
        self.selected = j.clamp(1, self.mix.clips.len().saturating_sub(1).max(1));
    }
    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(mix) = self.done.pop() {
            self.undone.push(self.mix.clone());
            self.restore(mix, cx);
        }
    }
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some(mix) = self.undone.pop() {
            self.done.push(self.mix.clone());
            self.restore(mix, cx);
        }
    }
    fn restore(&mut self, mix: Mix, cx: &mut Context<Self>) {
        // A grid belongs to its track, so a change of one goes along with its step
        for clip in &mix.clips {
            if self.library.get(&clip.track.file).is_some_and(|t| *t != clip.track) {
                self.library.insert(clip.track.file.clone(), clip.track.clone());
                self.save_grid(&clip.track, cx);
            }
        }
        self.hold = None;
        self.committed = mix.clone();
        self.mix = mix;
        self.save(cx);
        self.refresh(cx);
        self.sound_changed(cx);
    }

    pub fn remove(&mut self, j: usize, cx: &mut Context<Self>) {
        self.mix.remove(j);
        self.changed(cx);
    }
    pub fn move_clip(&mut self, j: usize, by: isize, cx: &mut Context<Self>) {
        self.selected = self.mix.move_clip(j, by);
        self.changed(cx);
    }
    /// Moves the 32 grid of clip j's track
    pub fn shift_grid(&mut self, j: usize, beats: f64, cx: &mut Context<Self>) {
        let mut track = self.mix.clips[j].track.clone();
        if !self.waves.contains_key(&track.file) {
            self.message = "This track is still being analysed".into();
            return cx.notify();
        }
        track.shift(beats);
        self.mix.regrid(&track);
        self.save_grid(&track, cx);
        self.library.insert(track.file.clone(), track);
        self.changed(cx);
    }
    /// Cuts at the playhead, by ear
    pub fn cut(&mut self, edge: Edge, cx: &mut Context<Self>) {
        if self.mix.clips.is_empty() {
            return;
        }
        let Some(j) = self.mix.cut(edge, self.head) else {
            self.message = "A track keeps at least 32 beats: move the playhead further".into();
            return cx.notify();
        };
        if edge == Edge::Start && !self.sound.is_active() {
            self.head = self.mix.clips[j].start;
        }
        self.message.clear();
        self.changed(cx);
        self.view.reveal(self.head);
    }
    pub fn set_overlap(&mut self, bars: f64, cx: &mut Context<Self>) {
        if self.selected < self.mix.clips.len() {
            self.mix.set_overlap(self.selected, bars);
            self.changed(cx);
        }
    }
    pub fn show(&mut self, shown: Shown, cx: &mut Context<Self>) {
        self.shown = shown;
        cx.notify();
    }
    /// Sets a level of a transition back to the usual one
    pub fn reset_level(&mut self, j: usize, name: LevelName, cx: &mut Context<Self>) {
        let Shown::Band(band) = self.shown else { return };
        self.mix.clips[j].levels[band as usize].set(name, usual()[band as usize].get(name));
        self.changed(cx);
    }
    pub fn remove_tempo(&mut self, point: PlacedTempo, cx: &mut Context<Self>) {
        self.mix.remove_tempo(point);
        self.changed(cx);
    }
    /// The tempo at the start
    pub fn set_tempo(&mut self, bpm: f64, cx: &mut Context<Self>) {
        let before = self.mix.bpm();
        self.mix.tempo = (SLOWEST..=FASTEST).contains(&bpm).then(|| (bpm * 100.0).round() / 100.0);
        self.mix.layout();
        self.head *= before / self.mix.bpm();
        self.commit(cx);
        // Several quick steps are taken together, for each needs its tracks anew
        self.redraw_sound(Duration::from_millis(350), cx);
    }
}
