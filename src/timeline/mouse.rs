use super::hit::{Button, Hit};
use super::loops::{LoopPart, Tool};
use crate::model::{Edge, Mix, PlacedTempo};
use crate::planner::{KeyOf, Menu, Moved, Planner, Shown, REDRAW_EVERY};
use gpui::Context;

/// Pixels the mouse may move and still be a click
const CLICK: f64 = 3.0;
const LEVEL_STEP: f64 = 0.05;
const TEMPO_STEP: f64 = 0.5;

/// The mouse button held down on something
pub struct Hold {
    hit: Hit,
    from: (f64, f64),
    dragging: bool,
    shift: bool,
    drag: Drag,
}
impl Hold {
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }
    pub fn hit(&self) -> Hit {
        self.hit
    }
}
/// What a drag changes, as it was when it began
enum Drag {
    Nothing,
    Scrub,
    /// Mix second at which the clip started. Going far left cuts the end of the track before; coming back gives it back
    Slide(f64, Box<Mix>),
    Loop(Box<Mix>),
    /// Bars from this mix second on
    Bars(f64),
    /// Played second of the edge, mix second of the clip, and the place of the view
    Trim {
        at: f64,
        start: f64,
        scroll: f64,
        mix: Box<Mix>,
    },
    /// Seconds into the overlap
    Swap(f64),
    Level(f64),
    Tempo(PlacedTempo),
    /// Decibels
    Volume(f64),
    /// The semitones of a part, and the mix second it begins at
    Key(i32, f64),
}

fn round_to(value: f64, step: f64) -> f64 {
    (value / step).round() * step
}

impl Planner {
    /// The playhead is held by the mouse
    pub(crate) fn is_scrubbing(&self) -> bool {
        self.hold.as_ref().is_some_and(|h| matches!(h.drag, Drag::Scrub))
    }
    pub(super) fn mouse_down(&mut self, at: (f64, f64), shift: bool, cx: &mut Context<Self>) {
        let hit = self.hit(at);
        self.view.hold(true);
        let drag = match hit {
            Hit::Ruler => {
                self.scrub(at.0, cx);
                Drag::Scrub
            }
            Hit::Clip(j) if j > 0 => Drag::Slide(self.mix.clips[j].start, Box::new(self.mix.clone())),
            Hit::Edge(j, edge) => {
                let clip = &self.mix.clips[j];
                let at = if edge == Edge::Start { clip.from } else { clip.from + clip.length() };
                Drag::Trim { at, start: clip.start, scroll: self.view.scroll, mix: Box::new(self.mix.clone()) }
            }
            Hit::Loop(_, _, LoopPart::Strip | LoopPart::Beats | LoopPart::Times) => Drag::Loop(Box::new(self.mix.clone())),
            Hit::Bars(_) if self.looping.tool == Tool::Beats => Drag::Nothing,
            Hit::Bars(j) => {
                let second = self.view.second_at(at.0);
                self.looping.picked = self.mix.bars_between(j, second, second, shift).map(|bars| (j, bars));
                Drag::Bars(second)
            }
            Hit::Swap(j) => Drag::Swap(self.mix.clips[j].swap * self.mix.overlap_seconds(&self.mix.clips[j])),
            Hit::KeyLine(j, turn) => Drag::Key(turn.map_or(self.mix.clips[j].semitones, |i| self.mix.clips[j].turns[i].semitones), 0.0),
            Hit::KeyTurn(j, i) => {
                let turn = self.mix.clips[j].turns[i];
                Drag::Key(turn.semitones, self.mix.to_mix(&self.mix.clips[j], turn.at))
            }
            Hit::Volume(j) => Drag::Volume(self.mix.clips[j].volume),
            Hit::Level(j, name) => match self.shown {
                Shown::Band(band) => Drag::Level(self.mix.clips[j].levels[band as usize].get(name)),
                Shown::Tempo | Shown::Key => Drag::Nothing,
            },
            Hit::TempoPoint(i) => Drag::Tempo(self.mix.tempo_points()[i]),
            // A press on the line makes a new point there; the start needs one of its own only when it is changed
            Hit::TempoStart => self.mix.add_tempo(0.0).map_or(Drag::Nothing, Drag::Tempo),
            Hit::TempoLine => self.mix.add_tempo(self.view.second_at(at.0)).map_or(Drag::Nothing, Drag::Tempo),
            _ => Drag::Nothing,
        };
        self.hold = Some(Hold { hit, from: at, dragging: false, shift, drag });
        cx.notify();
    }

    pub(super) fn mouse_moved(&mut self, at: (f64, f64), over: bool, coarse: bool, cx: &mut Context<Self>) {
        self.pointer = over.then_some(at);
        let Some(mut hold) = self.hold.take() else {
            let was = self.hover;
            self.look_under_pointer();
            if was != self.hover || self.looping.on {
                cx.emit(Moved);
            }
            return;
        };
        let (right, down) = (at.0 - hold.from.0, at.1 - hold.from.1);
        if matches!(hold.drag, Drag::Scrub) {
            self.scrub(at.0, cx);
        } else if !matches!(hold.drag, Drag::Nothing) && (hold.dragging || right.hypot(down) > CLICK) {
            if let (false, Some(j)) = (hold.dragging, hold.hit.clip()) {
                self.select(j);
            }
            hold.dragging = true;
            self.drag(&hold, right / self.view.scale, down, coarse, cx);
        }
        self.hold = Some(hold);
        cx.emit(Moved);
    }
    fn scrub(&mut self, x: f64, cx: &mut Context<Self>) {
        self.head = self.view.second_at(x).max(0.0).min(self.mix.total());
        self.follow_head(cx);
    }
    fn drag(&mut self, hold: &Hold, seconds: f64, down: f64, coarse: bool, cx: &mut Context<Self>) {
        let lanes = self.lanes();
        match (&hold.drag, hold.hit) {
            (Drag::Slide(start, mix), Hit::Clip(j)) => {
                self.mix.clone_from(mix);
                self.mix.slide(j, start + seconds, coarse);
            }
            (Drag::Trim { at, start, scroll, mix }, Hit::Edge(j, edge)) => {
                self.mix.clone_from(mix);
                let (rate, long) = (self.mix.rate(&self.mix.clips[j].track), self.mix.clips[j].length());
                self.mix.trim(j, edge, at + seconds * rate, coarse);
                // The first track always starts at 0, and there is no silence between tracks: then the sound would slide
                // under the pointer, and the view goes along instead
                if edge == Edge::Start {
                    let clip = &self.mix.clips[j];
                    self.view.scroll = scroll - ((long - clip.length()) / rate + start - clip.start) * self.view.scale;
                }
            }
            (Drag::Bars(from), Hit::Bars(j)) => {
                self.looping.picked = self.mix.bars_between(j, *from, from + seconds, coarse).map(|bars| (j, bars));
            }
            (Drag::Loop(mix), Hit::Loop(j, i, part)) => {
                self.mix.clone_from(mix);
                self.drag_loop((j, i, part), seconds, coarse);
            }
            (Drag::Swap(from), Hit::Swap(j)) => {
                self.mix.set_swap(j, from + seconds, coarse);
                self.redraw_sound(REDRAW_EVERY, cx);
            }
            (Drag::Key(from, _), Hit::KeyLine(j, turn)) => self.drag_key(j, turn, *from, down, lanes),
            (Drag::Key(from, second), Hit::KeyTurn(j, i)) => {
                self.drag_key(j, Some(i), *from, down, lanes);
                self.mix.move_turn(j, i, second + seconds, coarse);
            }
            (Drag::Volume(from), Hit::Volume(j)) => {
                self.drag_volume(j, *from, down);
                self.redraw_sound(REDRAW_EVERY, cx);
            }
            (Drag::Level(from), Hit::Level(j, name)) => {
                let Shown::Band(band) = self.shown else { return };
                let level = (from - down / lanes.volume_room()).clamp(0.0, 1.0);
                self.mix.clips[j].levels[band as usize].set(name, round_to(level, LEVEL_STEP));
                self.redraw_sound(REDRAW_EVERY, cx);
            }
            (Drag::Tempo(placed), _) => {
                // Straight up or down keeps a tempo that is not a round one until it is really changed
                let change = round_to(self.range.change(down, lanes), TEMPO_STEP);
                let bpm = if change == 0.0 { placed.point.bpm } else { round_to(placed.point.bpm + change, TEMPO_STEP) };
                self.mix.set_tempo(*placed, placed.second + seconds, bpm.clamp(self.range.low, self.range.high));
            }
            _ => (),
        }
    }

    pub(super) fn mouse_up(&mut self, at: (f64, f64), double: bool, cx: &mut Context<Self>) {
        let Some(hold) = self.hold.take() else { return };
        self.view.hold(false);
        let second = self.view.second_at(at.0);
        if let Some((j, bars)) = self.looping.picked.take() {
            if self.looping.tool == Tool::Cut {
                self.cut_out(j, bars, cx);
            } else {
                self.loop_bars(j, bars, cx);
            }
        } else if hold.dragging {
            self.view.scroll_to(self.view.scroll, self.mix.total());
            // What is dragged moves under it
            self.head_is_laid();
            self.changed(cx);
        } else {
            match (hold.hit, &hold.drag) {
                (_, Drag::Scrub) => self.seek(second, double, cx),
                (Hit::TempoStart, Drag::Tempo(placed)) => self.mix.remove_tempo(*placed),
                (Hit::TempoLine, _) => self.changed(cx),
                (Hit::TempoPoint(_), Drag::Tempo(placed)) if double => self.remove_tempo(*placed, cx),
                (Hit::Playhead, _) => self.show_playhead(cx),
                (Hit::Bars(j), _) => self.press_kick(j, at.0, cx),
                (Hit::KeyLine(j, _), _) => self.turn_key_from(j, second, cx),
                (Hit::KeyTurn(j, i), _) if double => {
                    self.mix.remove_turn(j, i);
                    self.changed(cx);
                }
                (Hit::Volume(_) | Hit::Tempo(_) | Hit::Cut(..) | Hit::Button(_, Button::Key), _) => {
                    let place = self.view.origin + gpui::point(gpui::px(at.0 as f32), gpui::px(at.1 as f32 + 14.0));
                    match hold.hit {
                        Hit::Cut(j, i) => self.open_cut((j, i), place, cx),
                        Hit::Button(j, _) => self.open_key_menu(KeyOf::Clip(self.mix.clips[j].id), place, cx),
                        Hit::Volume(j) => self.open_volume(self.mix.clips[j].id, place, cx),
                        Hit::Tempo(j) => self.menu = Some(Menu::Tempo(self.mix.clips[j].id, place)),
                        _ => (),
                    }
                }
                (Hit::Level(j, name), _) if double => self.reset_level(j, name, cx),
                (Hit::Button(j, button), _) if button != Button::Key && self.hit(at) == hold.hit => self.press(j, button, hold.shift, cx),
                (Hit::Loop(j, i, LoopPart::Strip), _) if !double => self.choose_loop(j, Some(i)),
                (Hit::Loop(j, i, LoopPart::Strip), _) => self.remove_loop(j, i, cx),
                (Hit::Loop(j, i, part), Drag::Nothing) if self.hit(at) == hold.hit => self.press_loop((j, i, part), cx),
                (Hit::Clip(_) | Hit::Overlap(_) | Hit::Nothing, _) => {
                    self.looping.chosen = None;
                    if let Some(j) = hold.hit.clip() {
                        self.select(j);
                        self.choose_loop(j, self.mix.loop_at(j, second));
                    }
                    self.seek(second, double, cx);
                }
                _ => (),
            }
        }
        cx.notify();
    }
    /// The mix also moves under a pointer that rests
    pub(super) fn look_under_pointer(&mut self) {
        if self.hold.is_none() {
            self.hover = self.pointer.map_or(Hit::Nothing, |at| self.hit(at));
        }
    }
    pub(super) fn press(&mut self, j: usize, button: Button, shift: bool, cx: &mut Context<Self>) {
        let beats = if shift { 1.0 } else { 4.0 };
        match button {
            Button::Loop => self.toggle_looping(Tool::Loop, cx),
            Button::Beats => self.toggle_looping(Tool::Beats, cx),
            Button::GridBack => self.shift_grid(j, -beats, cx),
            Button::GridForward => self.shift_grid(j, beats, cx),
            Button::Earlier => self.move_clip(j, -1, cx),
            Button::Later => self.move_clip(j, 1, cx),
            Button::Remove => self.remove(j, cx),
            Button::Show => self.show_in_list(&self.mix.clips[j].track.file.clone(), cx),
            Button::Alike => self.find_alike(&self.mix.clips[j].track.file.clone(), cx),
            // It opens a menu where it is
            Button::Key => (),
        }
    }

    pub(super) fn wheel(&mut self, x: f64, (right, down): (f64, f64), zooms: bool, cx: &mut Context<Self>) {
        if zooms {
            return self.zoom((down * 0.01).exp(), x, cx);
        }
        if right != 0.0 && self.hold.is_none() {
            if self.sound.is_playing() && self.view.follow && right.abs() > down.abs() {
                self.view.away = true;
            }
            self.view.scroll_by(-right, self.mix.total());
            cx.emit(Moved);
        }
    }
    pub(super) fn pinch(&mut self, x: f64, by: f64, cx: &mut Context<Self>) {
        // It zooms faster than the fingers part
        self.zoom((1.0 + by).max(0.1).powf(1.5), x, cx);
    }
}
