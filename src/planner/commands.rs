use super::{OfferAfter, Planner, Shown};
use crate::model::{usual, Edge, GridChange, GridState, LevelName, Loop, PlacedTempo, FASTEST, SLOWEST};
use crate::timeline::Tool;
use gpui::Context;
use std::time::Duration;

impl Planner {
    /// Call after every finished edit. A mix that is playing plays on
    pub fn changed(&mut self, cx: &mut Context<Self>) {
        self.changed_with(None, cx);
    }
    pub(super) fn changed_with(&mut self, grid: Option<GridChange>, cx: &mut Context<Self>) {
        self.keep_head();
        self.commit(grid, cx);
        self.refresh(cx);
        self.sound_changed(cx);
    }
    /// What was before the playhead may be longer or shorter now: it stays on the music it was on. While the mix plays
    /// the sound itself tells where it is
    pub(super) fn keep_head(&mut self) {
        if self.sound.is_active() {
            return;
        }
        let old = self.laid.leading(self.head).map(|j| &self.laid.clips[j]);
        if let Some((was, now)) = old.and_then(|was| Some((was, self.mix.clips.iter().find(|c| c.id == was.id)?))) {
            let played = was.repeats().carry(self.laid.to_played(was, self.head), &now.repeats());
            self.head = self.mix.from_played(now, played).max(now.start).min(now.end);
        }
    }
    /// The playhead was put where it belongs already, or is to stay where it is on the screen
    pub(crate) fn head_is_laid(&mut self) {
        self.laid.clone_from(&self.mix);
    }
    /// Shows a mix, or another state of it
    pub(super) fn show_mix(&mut self, select: usize, cx: &mut Context<Self>) {
        self.select(select);
        self.follow_mix();
        self.analyse_all(cx);
        self.refresh(cx);
    }
    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        self.select(self.selected);
        self.head = self.head.min(self.mix.total());
        self.head_is_laid();
        self.offer(cx);
        self.warm(cx);
        self.load_rows(cx);
        cx.notify();
    }
    pub fn select(&mut self, j: usize) {
        self.selected = j.clamp(1, self.mix.clips.len().saturating_sub(1).max(1));
    }
    fn edited(&mut self, select: usize, cx: &mut Context<Self>) {
        self.select(select);
        self.follow_mix();
        self.changed(cx);
    }

    pub fn add(&mut self, file: &str, at: usize, cx: &mut Context<Self>) {
        let Some(track) = self.require_playable(file, cx) else { return };
        if self.sound.listened().is_some() {
            self.stop(cx);
        }
        self.mix.add(track, at);
        // In the key it was tried in
        self.mix.set_semitones(at, None, self.tuned(file));
        self.analyse_all(cx);
        let start = self.mix.clips[at].start;
        if !self.sound.is_active() && self.list.offer_after == OfferAfter::Playhead {
            self.head = start;
            self.head_is_laid();
        }
        self.edited(at, cx);
        self.view.reveal(start);
    }
    /// Adds the highlighted track where the list looks at, and moves on to it so the next one is offered after it
    pub fn add_current(&mut self, cx: &mut Context<Self>) {
        let after = self.goes_after().map(|c| c.id);
        let at = self.mix.clips.iter().position(|c| Some(c.id) == after).map_or(0, |j| j + 1);
        if let Some(file) = self.current_file() {
            self.add(&file, at, cx);
        }
    }
    pub fn remove(&mut self, j: usize, cx: &mut Context<Self>) {
        self.mix.remove(j);
        self.edited(self.selected, cx);
    }
    pub fn move_clip(&mut self, j: usize, by: isize, cx: &mut Context<Self>) {
        let to = self.mix.move_clip(j, by);
        self.edited(to, cx);
    }
    /// Moves the 32 grid of clip j's track
    pub fn shift_grid(&mut self, j: usize, beats: f64, cx: &mut Context<Self>) {
        let mut track = self.mix.clips[j].track.clone();
        if !self.waves.contains_key(&track.file) {
            return self.say("This track is still being analysed", cx);
        }
        let before = GridState::of(&track);
        track.shift(beats);
        self.mix.regrid(&track);
        let change = GridChange { file: track.file.clone(), before, after: GridState::of(&track) };
        self.keep_grid(track, cx);
        self.changed_with(Some(change), cx);
    }
    /// Cuts at the playhead, by ear
    pub fn cut(&mut self, edge: Edge, cx: &mut Context<Self>) {
        if self.mix.clips.is_empty() {
            return;
        }
        let Some(j) = self.mix.cut(edge, self.head) else {
            return self.say("A track keeps at least 32 beats: move the playhead further", cx);
        };
        if edge == Edge::Start && !self.sound.is_active() {
            self.head = self.mix.clips[j].start;
            self.head_is_laid();
        }
        self.changed(cx);
        self.view.reveal(self.head);
    }
    /// A kick of clip j was pressed, at a second of its track: a 32 begins there, and all beats go by it
    pub fn set_beats(&mut self, j: usize, at: f64, cx: &mut Context<Self>) {
        let track = self.mix.clips[j].track.clone();
        let before = GridState::of(&track);
        self.looping.on = false;
        self.say_on("Setting the beats…", cx);
        self.in_background(
            move |backend| Ok(backend.set_beats(track, at)),
            cx,
            |me, found, cx| match found {
                Ok(track) => {
                    me.mix.regrid(&track);
                    let change = GridChange { file: track.file.clone(), before, after: GridState::of(&track) };
                    me.keep_grid(track, cx);
                    me.say("The beats go by this kick now. ◀ ▶ on the track move the 32, ⌘Z takes it back", cx);
                    me.changed_with(Some(change), cx);
                }
                Err(why) => me.say(why, cx),
            },
        );
    }
    /// `L`, `X`, `B`: what the next press or drag on a track does
    pub fn toggle_looping(&mut self, tool: Tool, cx: &mut Context<Self>) {
        let was = self.looping.on && self.looping.tool == tool;
        (self.looping.on, self.looping.tool) = (!was && !self.mix.clips.is_empty(), tool);
        self.looping.picked = None;
        cx.notify();
    }
    pub fn cut_out(&mut self, j: usize, bars: (f64, f64), cx: &mut Context<Self>) {
        match self.mix.cut_out(j, bars) {
            Ok(()) => {
                self.looping.on = false;
                self.changed(cx);
            }
            Err(why) => self.say(why, cx),
        }
    }
    pub fn stop_looping(&mut self, cx: &mut Context<Self>) {
        self.looping = Default::default();
        cx.notify();
    }
    /// Its buttons stay on the screen, for the number of times is wanted next
    pub fn choose_loop(&mut self, j: usize, i: Option<usize>) {
        self.looping.chosen = i.map(|i| (self.mix.clips[j].id, self.mix.clips[j].loops[i].at));
    }
    pub fn loop_bars(&mut self, j: usize, bars: (f64, f64), cx: &mut Context<Self>) {
        let Some(i) = self.mix.loop_bars(j, bars) else {
            return self.say("There is a loop in these bars already", cx);
        };
        self.looping.on = false;
        self.choose_loop(j, Some(i));
        self.changed(cx);
    }
    pub fn change_loop(&mut self, j: usize, i: usize, to: Loop, cx: &mut Context<Self>) {
        let Some(i) = self.mix.set_loop(j, i, to, false) else {
            return self.say("There is no room for a longer loop here", cx);
        };
        self.choose_loop(j, Some(i));
        self.changed(cx);
    }
    pub fn remove_loop(&mut self, j: usize, i: usize, cx: &mut Context<Self>) {
        self.mix.remove_loop(j, i);
        self.changed(cx);
    }
    /// `⌫`: the loop or cut under the pointer, or else the one at the playhead
    pub fn remove_loop_here(&mut self, cx: &mut Context<Self>) {
        let at_head = || self.mix.leading(self.head).and_then(|j| Some((j, self.mix.loop_at(j, self.head)?)));
        if let crate::timeline::Hit::Cut(j, i) = self.hover {
            self.mix.put_back(j, i);
            return self.changed(cx);
        }
        if let Some((j, i)) = self.hover.on_loop().or_else(|| self.chosen_loop()).or_else(at_head) {
            self.remove_loop(j, i, cx);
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
        self.commit(None, cx);
        self.refresh(cx);
        // Several quick steps are taken together, for each needs its tracks anew
        self.redraw_sound(Duration::from_millis(350), cx);
    }
}
