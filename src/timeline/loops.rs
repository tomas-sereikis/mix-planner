//! The loops of a clip: a strip over all passes, its edges, and above it the buttons that show when the pointer is on it.
use super::hit::Hit;
use super::paint::Picture;
use super::places::{span, Lanes};
use crate::model::{Loop, Mix};
use crate::planner::{Planner, View};
use crate::ui::look::{self, faint, letters};
use crate::ui::pen::Pen;
use gpui::{rgb, Context};

const FROM_BOTTOM: f64 = 20.0;
const HEIGHT: f64 = 16.0;
const LABEL: u32 = 0x15402c;
const BUTTON: f64 = 18.0;
const NUMBER: f64 = 26.0;
/// Pixels beside an edge that take hold of it
const GRIP: f64 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopPart {
    /// Moves it
    Strip,
    /// The end of the first pass
    Beats,
    /// The end of the last one
    Times,
    Shorter,
    Longer,
    Fewer,
    More,
    Remove,
}
use LoopPart::*;

/// What the buttons stand for, from the left; none: the number between them
const BUTTONS: [Option<LoopPart>; 7] = [Some(Shorter), None, Some(Longer), Some(Fewer), None, Some(More), Some(Remove)];
fn wide(button: Option<LoopPart>) -> f64 {
    if button.is_some() {
        BUTTON
    } else {
        NUMBER
    }
}

/// Where a loop lies on the screen: left, end of the first pass, right
struct Place {
    left: f64,
    first: f64,
    right: f64,
    /// Of the buttons: the loop may begin outside of the screen
    buttons: f64,
}
/// Loop i of clip j
fn place(mix: &Mix, view: &View, j: usize, i: usize) -> Option<Place> {
    let clip = &mix.clips[j];
    let (_, from, long) = clip.heard_loops().into_iter().find(|l| l.0 == i)?;
    let x = |played: f64| view.x_of(mix.from_played(clip, played));
    let (left, right) = (x(from), x(from + long * f64::from(clip.loops[i].times)));
    let all: f64 = BUTTONS.into_iter().map(wide).sum();
    // On the screen as long as any of the loop is
    let buttons = left.max(0.0).min((view.width - all).max(0.0));
    Some(Place { left, first: x(from + long), right, buttons })
}
fn strip_top(lanes: Lanes, j: usize) -> f64 {
    lanes.top(j) + lanes.lane - FROM_BOTTOM
}

impl Picture {
    pub(super) fn loops(&self, pen: &mut Pen, j: usize) {
        let (left, right) = span(&self.mix, &self.view, j);
        let (top, lane, y) = (self.lanes.top(j), self.lanes.lane, strip_top(self.lanes, j));
        for (i, ..) in self.mix.clips[j].heard_loops() {
            let Some(p) = place(&self.mix, &self.view, j, i) else { continue };
            if p.right < 0.0 || p.left > self.view.width {
                continue;
            }
            let it = self.mix.clips[j].loops[i];
            pen.within([left, top, right - left, lane], |pen| {
                let height = lane - super::places::HEADER - 1.0;
                let under = top + super::places::HEADER;
                pen.rect([p.left, under, p.right - p.left, height], faint(look::GOOD, 0.09));
                pen.rect([p.left, y, p.right - p.left, HEIGHT], faint(look::GOOD, if self.touched() == Some((j, i)) { 0.5 } else { 0.32 }));
                let pass = p.first - p.left;
                // Between passes, unless they would run into each other
                if pass >= 4.0 {
                    for k in 1..it.times {
                        pen.rect([p.left + pass * f64::from(k), under, 1.0, height], faint(look::GOOD, 0.55));
                    }
                }
                for x in [p.left, p.right - 2.0] {
                    pen.rect([x, under, 2.0, height], rgb(look::GOOD));
                }
            });
            let look = letters(11.0, 0xffffff).bold();
            let text = format!("↺ {} × {}", it.beats, it.times);
            let text = if pen.width(&text, look) + 14.0 <= p.right - p.left.max(0.0) { text } else { "↺".into() };
            pen.within([p.left, y, p.right - p.left, HEIGHT], |pen| {
                pen.tag(&text, [p.left.max(0.0) + 2.0, y, HEIGHT], look, rgb(LABEL));
            });
            if self.touched() == Some((j, i)) {
                self.loop_buttons(pen, (j, i), it, p.buttons, y - HEIGHT);
            }
        }
    }
    fn loop_buttons(&self, pen: &mut Pen, (j, i): (usize, usize), it: Loop, mut x: f64, y: f64) {
        let mut number = [it.beats.to_string(), format!("×{}", it.times)].into_iter();
        pen.rect([x - 1.0, y - 1.0, BUTTONS.into_iter().map(wide).sum::<f64>() + 1.0, HEIGHT + 1.0], rgb(look::BACKGROUND));
        for button in BUTTONS {
            let (sign, on) = match button {
                Some(Shorter) => ("½".into(), self.is_on(Hit::Loop(j, i, Shorter))),
                Some(Longer) => ("2×".into(), self.is_on(Hit::Loop(j, i, Longer))),
                Some(Fewer) => ("−".into(), self.is_on(Hit::Loop(j, i, Fewer))),
                Some(More) => ("+".into(), self.is_on(Hit::Loop(j, i, More))),
                Some(_) => ("×".into(), self.is_on(Hit::Loop(j, i, Remove))),
                None => (number.next().unwrap_or_default(), false),
            };
            let ground = match button {
                None => LABEL,
                Some(Remove) if on => look::BAD,
                Some(_) if on => 0x555555,
                Some(_) => 0x3a3a3a,
            };
            pen.rect([x, y, wide(button) - 1.0, HEIGHT], rgb(ground));
            let look = letters(11.0, 0xffffff).bold();
            let width = pen.width(&sign, look);
            pen.text(sign, [x + (wide(button) - 1.0 - width) / 2.0, y, HEIGHT], look);
            x += wide(button);
        }
    }
}

impl Planner {
    pub(super) fn loop_hit(&self, x: f64, y: f64, lanes: Lanes) -> Option<Hit> {
        for j in 0..self.mix.clips.len() {
            let top = strip_top(lanes, j);
            let on_buttons = (top - HEIGHT..top).contains(&y);
            if self.mix.clips[j].loops.is_empty() || !(on_buttons || (top..top + HEIGHT).contains(&y)) {
                continue;
            }
            let places: Vec<_> = self.mix.clips[j].heard_loops().into_iter().filter_map(|(i, ..)| Some((i, place(&self.mix, &self.view, j, i)?))).collect();
            // The buttons are there once the pointer is on the loop, also where they reach out of it
            for (i, p) in &places {
                if !on_buttons || self.hover.on_loop() != Some((j, *i)) {
                    continue;
                }
                let mut left = p.buttons;
                for button in BUTTONS {
                    if (left..left + wide(button)).contains(&x) {
                        return Some(Hit::Loop(j, *i, button.unwrap_or(Strip)));
                    }
                    left += wide(button);
                }
            }
            if on_buttons {
                continue;
            }
            for (i, p) in places {
                if (p.left..=p.right + 1.0).contains(&x) {
                    let part = if p.right - x <= GRIP {
                        Times
                    } else if (x - p.first).abs() <= GRIP.min((p.first - p.left) / 4.0) {
                        Beats
                    } else {
                        Strip
                    };
                    return Some(Hit::Loop(j, i, part));
                }
            }
        }
        None
    }
    /// A loop held at one of its parts, `seconds` of the mix further
    pub(super) fn drag_loop(&mut self, (j, i, part): (usize, usize, LoopPart), seconds: f64, coarse: bool) {
        let clip = &self.mix.clips[j];
        let (it, by) = (clip.loops[i], seconds * self.mix.rate(&clip.track));
        let beats = by / clip.track.beat();
        let to = match part {
            Beats => it.with_beats(f64::from(it.beats) + beats),
            Times => it.with_times(f64::from(it.times) + beats / f64::from(it.beats)),
            _ => Loop { at: it.at + by, ..it },
        };
        self.mix.set_loop(j, i, to, coarse);
    }
    pub(super) fn press_loop(&mut self, (j, i, part): (usize, usize, LoopPart), cx: &mut Context<Self>) {
        let it = self.mix.clips[j].loops[i];
        let to = match part {
            Shorter => it.with_beats(f64::from(it.beats) / 2.0),
            Longer => it.with_beats(f64::from(it.beats) * 2.0),
            Fewer => it.longer(-1),
            More => it.longer(1),
            Remove => return self.remove_loop(j, i, cx),
            Strip | Beats | Times => return,
        };
        self.change_loop(j, i, to, cx);
    }
}
