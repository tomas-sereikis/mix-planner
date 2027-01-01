//! What is under the pointer.
use super::loops::LoopPart;
use super::paint::{KeyPlace, AWAY};
use super::places::{edge_x, level_clip, level_second, span, Lanes, HEADER, RULER};
use crate::model::{Edge, LevelName, Mix, LEVELS};
use crate::planner::{Planner, Shown, View};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// The grid by a kick
    Beats,
    Loop,
    GridBack,
    GridForward,
    Earlier,
    Later,
    Show,
    Alike,
    Remove,
    Key,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Nothing,
    Ruler,
    /// The sign that tells where the playhead is when it is not on the screen
    Playhead,
    Clip(usize),
    /// A clip whose bars are picked for a loop
    Bars(usize),
    /// The transition into a clip, between the lanes
    Overlap(usize),
    Edge(usize, Edge),
    Swap(usize),
    Level(usize, LevelName),
    Button(usize, Button),
    /// How loud a clip is, in its title line
    Volume(usize),
    /// That a clip changes its tempo, in its title line
    Tempo(usize),
    /// The clip, which of its loops, and what of it
    Loop(usize, usize, LoopPart),
    /// Where something is cut out of a clip
    Cut(usize, usize),
    /// The place from which a clip is in another key
    KeyTurn(usize, usize),
    /// The key line of a clip, after that turn
    KeyLine(usize, Option<usize>),
    /// The start of the tempo line, when no point was put there
    TempoStart,
    TempoPoint(usize),
    TempoLine,
}
impl Hit {
    /// The clip it belongs to
    pub fn clip(self) -> Option<usize> {
        match self {
            Self::Clip(j)
            | Self::Bars(j)
            | Self::Volume(j)
            | Self::Tempo(j)
            | Self::Overlap(j)
            | Self::Edge(j, _)
            | Self::Swap(j)
            | Self::Level(j, _)
            | Self::Button(j, _)
            | Self::Cut(j, _)
            | Self::KeyTurn(j, _)
            | Self::KeyLine(j, _)
            | Self::Loop(j, ..) => Some(j),
            _ => None,
        }
    }
    /// The clip and which of its loops
    pub fn on_loop(self) -> Option<(usize, usize)> {
        if let Self::Loop(j, i, _) = self {
            Some((j, i))
        } else {
            None
        }
    }
}

/// Width of a button in a clip's title line, and of the space around it
pub const BUTTON: f64 = 20.0;
pub const SPACE: f64 = 3.0;
/// The word before the buttons that move the 32 grid, which come after the first one
pub const GRID_LABEL: f64 = 18.0;
const LEFT: f64 = 8.0;
const RIGHT: f64 = 12.0;

/// The buttons of clip j with their left edges, and the left edge of them all. They stand at the visible end of the clip
pub fn buttons(mix: &Mix, view: &View, j: usize) -> (f64, Vec<(Button, f64)>) {
    let all = [Button::Loop, Button::Beats, Button::GridBack, Button::GridForward, Button::Earlier, Button::Later, Button::Show, Button::Alike, Button::Remove];
    let last = mix.clips.len() - 1;
    let shown: Vec<Button> = all.into_iter().filter(|b| !(*b == Button::Earlier && j == 0 || *b == Button::Later && j == last)).collect();
    let right = span(mix, view, j).1.min(view.width);
    let first = right - RIGHT - shown.len() as f64 * (BUTTON + SPACE) + SPACE;
    let place = |(i, b)| (b, first + i as f64 * (BUTTON + SPACE) - if matches!(b, Button::Loop | Button::Beats) { GRID_LABEL + SPACE } else { 0.0 });
    let places = shown.into_iter().enumerate().map(place).collect();
    (first - GRID_LABEL - SPACE - LEFT, places)
}

impl Planner {
    pub(super) fn hit(&self, (x, y): (f64, f64)) -> Hit {
        let lanes = self.lanes();
        if self.mix.clips.is_empty() || y < 0.0 || y > self.view.height {
            return Hit::Nothing;
        }
        if self.shown == Shown::Tempo {
            if let Some(hit) = self.tempo_hit(x, y) {
                return hit;
            }
        }
        if y < RULER && super::paint::away(self.view.x_of(self.head), self.view.width).is_some_and(|left| (left..left + AWAY).contains(&x)) {
            return Hit::Playhead;
        }
        if y < RULER {
            return Hit::Ruler;
        }
        if self.looping.on {
            let bars = || self.clip_at(x, y, lanes).filter(|&j| y >= lanes.top(j) + HEADER).map(Hit::Bars);
            if let Some(hit) = self.loop_hit(x, y, lanes).or_else(|| self.cut_hit(x, y, lanes)).or_else(bars) {
                return hit;
            }
        }
        if self.shown == Shown::Key {
            if let Some(hit) = self.key_hit(x, y, lanes) {
                return hit;
            }
        }
        self.sign_hit(x, y, lanes)
            .or_else(|| self.handle_hit(x, y, lanes))
            .or_else(|| self.loop_hit(x, y, lanes).or_else(|| self.cut_hit(x, y, lanes)))
            .or_else(|| self.clip_hit(x, y, lanes))
            .or_else(|| self.overlap_hit(x, y, lanes))
            .unwrap_or(Hit::Nothing)
    }
    fn overlaps(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        (1..self.mix.clips.len()).filter(|&j| self.mix.clips[j].overlap > 0.0)
    }
    /// The handles of the levels, the buttons of the clip under the pointer and the bass swap: they lie above the clips
    fn handle_hit(&self, x: f64, y: f64, lanes: Lanes) -> Option<Hit> {
        if let Shown::Band(band) = self.shown {
            for j in self.overlaps() {
                for name in LEVELS.into_iter().rev() {
                    let (cx, cy) = (
                        self.view.x_of(level_second(&self.mix, j, name)),
                        lanes.volume_y(level_clip(j, name), self.mix.clips[j].levels[band as usize].get(name)),
                    );
                    if (x - cx).hypot(y - cy) <= 7.0 {
                        return Some(Hit::Level(j, name));
                    }
                }
            }
        }
        if let Some(j) = self.clip_at(x, y, lanes).filter(|&j| y < lanes.top(j) + HEADER) {
            if let Some((button, _)) = buttons(&self.mix, &self.view, j).1.into_iter().find(|&(_, left)| (left..left + BUTTON).contains(&x)) {
                return Some(Hit::Button(j, button));
            }
        }
        let inside = (RULER..RULER + lanes.both()).contains(&y);
        self.overlaps().find(|&j| inside && (x - self.view.x_of(self.mix.swap_second(j))).abs() <= 7.0).map(Hit::Swap)
    }
    fn clip_at(&self, x: f64, y: f64, lanes: Lanes) -> Option<usize> {
        (0..self.mix.clips.len()).find(|&j| {
            let (left, right) = span(&self.mix, &self.view, j);
            (left..=right).contains(&x) && (lanes.top(j)..lanes.top(j) + lanes.lane).contains(&y)
        })
    }
    /// The key, tempo or volume in a title line. The line of the bass swap may run over it
    fn sign_hit(&self, x: f64, y: f64, lanes: Lanes) -> Option<Hit> {
        let j = self.clip_at(x, y, lanes).filter(|&j| y < lanes.top(j) + HEADER && x < buttons(&self.mix, &self.view, j).0)?;
        let on_sign = |&&(hit, left, right): &&KeyPlace| hit.clip() == Some(j) && (left..right).contains(&x);
        self.key_places.iter().find(on_sign).map(|sign| sign.0)
    }
    fn clip_hit(&self, x: f64, y: f64, lanes: Lanes) -> Option<Hit> {
        let j = self.clip_at(x, y, lanes)?;
        let place = span(&self.mix, &self.view, j);
        let edge = [Edge::Start, Edge::End].into_iter().find(|&e| (x - edge_x(place, e)).abs() <= 12.0);
        Some(edge.map_or(Hit::Clip(j), |e| Hit::Edge(j, e)))
    }
    fn overlap_hit(&self, x: f64, y: f64, lanes: Lanes) -> Option<Hit> {
        let inside = |j: &usize| {
            let clip = &self.mix.clips[*j];
            (self.view.x_of(clip.start)..self.view.x_of(clip.start + self.mix.overlap_seconds(clip))).contains(&x)
        };
        (RULER..RULER + lanes.both()).contains(&y).then(|| self.overlaps().find(inside).map(Hit::Overlap)).flatten()
    }
}
