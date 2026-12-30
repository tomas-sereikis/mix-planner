//! The key lines: one on every track, up or down by semitones, in steps.
use super::hit::Hit;
use super::paint::Picture;
use super::places::{Lanes, HEADER};
use crate::model::{transposed, KeyPart, FARTHEST};
use crate::planner::Planner;
use crate::ui::look::{self, faint, letters};
use crate::ui::pen::Pen;
use gpui::{rgb, Context};

/// Pixels around the line and its points that take hold of them
const NEAR: f64 = 7.0;
const HANDLE: f64 = 9.0;

impl Lanes {
    fn semitone(self) -> f64 {
        (self.lane - HEADER) / f64::from(2 * FARTHEST + 2)
    }
    fn key_y(self, j: usize, semitones: i32) -> f64 {
        self.top(j) + HEADER + (self.lane - HEADER) / 2.0 - f64::from(semitones) * self.semitone()
    }
}
pub fn by_semitones(semitones: i32) -> String {
    match semitones {
        0 => String::new(),
        s if s < 0 => format!("−{}", -s),
        s => format!("+{s}"),
    }
}

impl Picture {
    pub(super) fn key_lines(&self, pen: &mut Pen, j: usize) {
        let clip = &self.mix.clips[j];
        let (top, height) = (self.lanes.top(j) + HEADER, self.lanes.lane - HEADER - 1.0);
        let x = |played: f64| self.view.x_of(self.mix.from_played(clip, played));
        let (color, width) = (look::MOOD, self.view.width);
        let parts = clip.key_parts();
        let (left, right) = (x(clip.from).max(0.0), x(clip.from + clip.length()).min(width));
        pen.within([left, top, right - left, height], |pen| {
            pen.rect([left, top, right - left, height], faint(0, 0.45));
            pen.rect([left, self.lanes.key_y(j, 0), right - left, 1.0], faint(0xffffff, 0.25));
            for (n, part) in parts.iter().enumerate() {
                let (from, to, y) = (x(part.from), x(part.to), self.lanes.key_y(j, part.semitones));
                let on = self.is_on(Hit::KeyLine(j, part.turn));
                pen.rect([from, y - 1.0, to - from, if on { 4.0 } else { 3.0 }], rgb(if on { 0xffffff } else { color }));
                if let Some(before) = n.checked_sub(1).map(|n| self.lanes.key_y(j, parts[n].semitones)) {
                    pen.rect([from - 1.0, y.min(before), 2.0, (y - before).abs()], rgb(color));
                }
                self.key_sign(pen, (j, part), (from, to, y), (top, height));
            }
            for part in &parts {
                if let Some(i) = part.turn {
                    let on = self.is_on(Hit::KeyTurn(j, i));
                    pen.circle(x(part.from), self.lanes.key_y(j, part.semitones), 6.5, rgb(if on { 0xffffff } else { color }));
                }
            }
        });
    }
    /// The key of a part, where the part is on the screen
    fn key_sign(&self, pen: &mut Pen, (j, part): (usize, &KeyPart), (from, to, y): (f64, f64, f64), (top, height): (f64, f64)) {
        let key = &self.mix.clips[j].track.key;
        let name = if key.is_empty() { "?".to_string() } else { transposed(key, part.semitones) };
        let text = format!("{name} {}", by_semitones(part.semitones)).trim_end().to_string();
        let look = letters(12.0, 0xffffff).bold();
        let (left, right) = (from.max(0.0) + 11.0, to.min(self.view.width) - 4.0);
        if pen.width(&text, look) + 10.0 <= right - left {
            // Above the line, or under it at the very top
            let above = y - 22.0;
            pen.tag(&text, [left, if above < top { y + 6.0 } else { above.min(top + height - 18.0) }, 18.0], look, rgb(0x3d2a57));
        }
    }
}

impl Planner {
    pub(super) fn key_hit(&self, x: f64, y: f64, lanes: Lanes) -> Option<Hit> {
        for (j, clip) in self.mix.clips.iter().enumerate() {
            let (top, at) = (lanes.top(j), |played: f64| self.view.x_of(self.mix.from_played(clip, played)));
            if !(top + HEADER..top + lanes.lane).contains(&y) || !(at(clip.from)..=at(clip.from + clip.length())).contains(&x) {
                continue;
            }
            let parts = clip.key_parts();
            let on_turn = |p: &&KeyPart| (x - at(p.from)).hypot(y - lanes.key_y(j, p.semitones)) <= HANDLE;
            if let Some(i) = parts.iter().rev().filter(|p| p.turn.is_some()).find(on_turn).and_then(|p| p.turn) {
                return Some(Hit::KeyTurn(j, i));
            }
            let on_line = |p: &&KeyPart| x >= at(p.from) && x < at(p.to) && (y - lanes.key_y(j, p.semitones)).abs() <= NEAR;
            return parts.iter().find(on_line).map(|p| Hit::KeyLine(j, p.turn));
        }
        None
    }
    /// Semitones a part had, and how far down the mouse went since
    pub(super) fn drag_key(&mut self, j: usize, turn: Option<usize>, from: i32, down: f64, lanes: Lanes) {
        self.mix.set_semitones(j, turn, from - (down / lanes.semitone()).round() as i32);
    }
    pub(super) fn turn_key_from(&mut self, j: usize, second: f64, cx: &mut Context<Self>) {
        if self.mix.add_turn(j, second).is_some() {
            self.changed(cx);
        }
    }
}
