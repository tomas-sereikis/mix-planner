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
pub const HEIGHT: f64 = 16.0;
const LABEL: u32 = 0x15402c;
/// Of the buttons, which stand on the strip
const TALL: f64 = 20.0;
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

/// The buttons, from the left: how often, how long, away
#[derive(Clone, Copy, PartialEq)]
enum Cell {
    Press(LoopPart),
    Times,
    Long,
    Space,
}
const CELLS: [(Cell, f64); 9] = [
    (Cell::Press(Fewer), 22.0),
    (Cell::Times, 34.0),
    (Cell::Press(More), 22.0),
    (Cell::Space, 6.0),
    (Cell::Press(Shorter), 22.0),
    (Cell::Long, 58.0),
    (Cell::Press(Longer), 24.0),
    (Cell::Space, 6.0),
    (Cell::Press(Remove), 22.0),
];
fn all_cells() -> f64 {
    CELLS.iter().map(|c| c.1).sum()
}
pub fn how_long(beats: f64) -> String {
    let (count, one) = if beats < 4.0 { (beats, "beat") } else { (beats / 4.0, "bar") };
    format!("{count:.0} {one}{}", if count > 1.0 { "s" } else { "" })
}

/// What a press or drag on a track does for once
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Loop,
    Cut,
    /// Sets the beats by a kick
    Beats,
}
/// Picking the bars of a new loop, and the loop whose buttons stay on the screen
#[derive(Debug, Clone, Default)]
pub struct Looping {
    /// The next drag over a track picks bars
    pub on: bool,
    pub tool: Tool,
    /// The clip, and its played seconds
    pub picked: Option<(usize, (f64, f64))>,
    /// The number of the clip, and where the loop is in the track
    pub chosen: Option<(u64, f64)>,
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
    // On the screen as long as any of the loop is
    let buttons = left.max(0.0).min((view.width - all_cells()).max(0.0));
    Some(Place { left, first: x(from + long), right, buttons })
}
pub fn strip_top(lanes: Lanes, j: usize) -> f64 {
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
                pen.rect([p.left, y, p.right - p.left, HEIGHT], faint(look::GOOD, if self.shows_buttons((j, i)) { 0.6 } else { 0.32 }));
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
            let text = format!("↺ {} ×{}", how_long(it.beats.into()), it.times);
            let text = if pen.width(&text, look) + 14.0 <= p.right - p.left.max(0.0) { text } else { "↺".into() };
            pen.within([p.left, y, p.right - p.left, HEIGHT], |pen| {
                pen.tag(&text, [p.left.max(0.0) + 2.0, y, HEIGHT], look, rgb(LABEL));
            });
            if self.shows_buttons((j, i)) {
                self.loop_buttons(pen, (j, i), it, p.buttons, y - TALL);
            }
        }
    }
    fn loop_buttons(&self, pen: &mut Pen, (j, i): (usize, usize), it: Loop, mut x: f64, y: f64) {
        pen.rounded([x - 2.0, y - 2.0, all_cells() + 3.0, TALL + 2.0], 2.0, rgb(look::BACKGROUND));
        for (cell, wide) in CELLS {
            let on = matches!(cell, Cell::Press(part) if self.is_on(Hit::Loop(j, i, part)));
            let sign = match cell {
                Cell::Press(Fewer) => "−".into(),
                Cell::Press(More) => "+".into(),
                Cell::Press(Shorter) => "½".into(),
                Cell::Press(Longer) => "2×".into(),
                Cell::Press(_) => "×".into(),
                Cell::Times => format!("×{}", it.times),
                Cell::Long => how_long(it.beats.into()),
                Cell::Space => String::new(),
            };
            let ground = match cell {
                Cell::Press(Remove) if on => look::BAD,
                Cell::Press(_) if on => 0x666666,
                Cell::Press(_) => 0x3a3a3a,
                Cell::Times | Cell::Long => LABEL,
                Cell::Space => look::BACKGROUND,
            };
            pen.rect([x, y, wide - 1.0, TALL - 1.0], rgb(ground));
            let look = letters(12.0, 0xffffff).bold();
            let width = pen.width(&sign, look);
            pen.text(sign, [x + (wide - 1.0 - width) / 2.0, y, TALL - 1.0], look);
            x += wide;
        }
    }
    /// The middle of one of its buttons, and their top
    pub(super) fn loop_button_place(&self, (j, i): (usize, usize), part: LoopPart) -> Option<(f64, f64)> {
        let mut x = place(&self.mix, &self.view, j, i)?.buttons;
        for (cell, wide) in CELLS {
            if cell == Cell::Press(part) {
                return Some((x + wide / 2.0, strip_top(self.lanes, j) - TALL));
            }
            x += wide;
        }
        None
    }
    fn shows_buttons(&self, it: (usize, usize)) -> bool {
        self.touched().or(self.chosen) == Some(it)
    }
    /// The bars that will be looped
    pub(super) fn picked_bars(&self, pen: &mut Pen) {
        let (color, label, word) = match self.tool {
            Tool::Beats => return self.pointed_kick(pen),
            Tool::Cut => (look::BAD, 0x7a2a25, "cut out"),
            Tool::Loop => (look::GOOD, LABEL, "loop"),
        };
        let Some((j, (from, to), held)) = self.picking else { return };
        let clip = &self.mix.clips[j];
        let x = |played: f64| self.view.x_of(self.mix.from_played(clip, played));
        let (left, right, top) = (x(from), x(to), self.lanes.top(j) + super::places::HEADER);
        let height = self.lanes.lane - super::places::HEADER - 1.0;
        pen.rect([left, top, right - left, height], faint(color, 0.4));
        for x in [left, right - 2.0] {
            pen.rect([x, top, 2.0, height], rgb(color));
        }
        let text = if held { how_long((to - from) / clip.track.beat()) } else { format!("Drag over the bars to {word}") };
        pen.tag(&text, [left.max(0.0) + 4.0, top + (height - 20.0) / 2.0, 20.0], letters(12.0, 0xffffff).bold(), rgb(label));
    }
}

impl Planner {
    /// The clip and which of its loops
    pub fn chosen_loop(&self) -> Option<(usize, usize)> {
        let (id, at) = self.looping.chosen?;
        let j = self.mix.clips.iter().position(|c| c.id == id)?;
        Some((j, self.mix.clips[j].loops.iter().position(|l| l.at == at)?))
    }
    /// The bars that are picked, or else would be by a press where the pointer is
    pub(super) fn picking(&self) -> Option<(usize, (f64, f64), bool)> {
        if let Some((j, bars)) = self.looping.picked {
            return Some((j, bars, true));
        }
        let (Hit::Bars(j), Some((x, _))) = (self.hover, self.pointer) else { return None };
        let second = self.view.second_at(x);
        if self.looping.tool == Tool::Beats {
            let played = self.mix.to_played(&self.mix.clips[j], self.view.second_at(self.kick_at(j, x)));
            return Some((j, (played, played), false));
        }
        Some((j, self.mix.bars_between(j, second, second, false)?, false))
    }
    pub(super) fn loop_hit(&self, x: f64, y: f64, lanes: Lanes) -> Option<Hit> {
        for j in 0..self.mix.clips.len() {
            let top = strip_top(lanes, j);
            let on_buttons = (top - TALL..top).contains(&y);
            if self.mix.clips[j].loops.is_empty() || !(on_buttons || (top..top + HEIGHT).contains(&y)) {
                continue;
            }
            let places: Vec<_> = self.mix.clips[j].heard_loops().into_iter().filter_map(|(i, ..)| Some((i, place(&self.mix, &self.view, j, i)?))).collect();
            // The buttons are there once the pointer is on the loop, also where they reach out of it
            for (i, p) in &places {
                if !on_buttons || self.hover.on_loop().or_else(|| self.chosen_loop()) != Some((j, *i)) {
                    continue;
                }
                let mut left = p.buttons;
                for (cell, wide) in CELLS {
                    if (left..left + wide).contains(&x) {
                        return Some(Hit::Loop(j, *i, if let Cell::Press(part) = cell { part } else { Strip }));
                    }
                    left += wide;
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
        let now = self.mix.set_loop(j, i, to, coarse).unwrap_or(i);
        self.choose_loop(j, Some(now));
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
