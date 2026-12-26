//! The line of the master tempo over the whole mix, with its points.
use super::hit::Hit;
use super::places::{Lanes, RULER};
use crate::model::{Mix, EPS};
use crate::planner::Planner;

/// BPM shown above and below the starting tempo, and the room left around points that go further
const AROUND: f64 = 20.0;
const MARGIN: f64 = 5.0;
/// Pixels kept free above and below the line
const PADDING: f64 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub low: f64,
    pub high: f64,
}
impl Default for Range {
    fn default() -> Self {
        Self { low: 0.0, high: 1.0 }
    }
}
impl Range {
    fn room(lanes: Lanes) -> f64 {
        lanes.both() - 2.0 * PADDING
    }
    pub fn y_of(self, bpm: f64, lanes: Lanes) -> f64 {
        RULER + PADDING + (self.high - bpm) / (self.high - self.low) * Self::room(lanes)
    }
    /// Change of BPM for a move down by some pixels
    pub fn change(self, down: f64, lanes: Lanes) -> f64 {
        -down / Self::room(lanes) * (self.high - self.low)
    }
}

/// A place of the line: a mix second, its BPM and which of the mix's points it is. The start is there also without one
pub struct Place {
    pub second: f64,
    pub bpm: f64,
    pub point: Option<usize>,
}
pub fn places(mix: &Mix) -> Vec<Place> {
    let points = mix.tempo_points().iter().enumerate().map(|(i, p)| Place { second: p.second, bpm: p.point.bpm, point: Some(i) });
    let start = mix.tempo_points().first().is_none_or(|p| p.second >= EPS).then(|| Place { second: 0.0, bpm: mix.bpm(), point: None });
    start.into_iter().chain(points).collect()
}

/// How far `(x, y)` is from the line between two corners
fn distance((x, y): (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let along = if dx == 0.0 && dy == 0.0 { 0.0 } else { (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0) };
    (x - a.0 - along * dx).hypot(y - a.1 - along * dy)
}

impl Planner {
    /// While a point is dragged the scale has to stay
    pub(super) fn fit_range(&mut self) {
        if self.hold.is_none() {
            let (bpm, places) = (self.mix.bpm(), places(&self.mix));
            self.range = Range {
                low: places.iter().map(|p| p.bpm - MARGIN).fold(bpm - AROUND, f64::min),
                high: places.iter().map(|p| p.bpm + MARGIN).fold(bpm + AROUND, f64::max),
            };
        }
    }
    /// Whether a press there would take the line
    pub fn is_on_tempo_line(&self, x: f64, y: f64) -> bool {
        self.tempo_hit(x, y) == Some(Hit::TempoLine)
    }
    pub fn is_on_tempo_point(&self, x: f64, y: f64) -> bool {
        matches!(self.tempo_hit(x, y), Some(Hit::TempoPoint(_)))
    }
    pub(super) fn tempo_hit(&self, x: f64, y: f64) -> Option<Hit> {
        let lanes = self.lanes();
        let places = places(&self.mix);
        let corner = |second: f64, bpm: f64| (self.view.x_of(second), self.range.y_of(bpm, lanes));
        for place in places.iter().rev() {
            let (px, py) = corner(place.second, place.bpm);
            if (x - px).hypot(y - py) <= 8.0 {
                return Some(place.point.map_or(Hit::TempoStart, Hit::TempoPoint));
            }
        }
        let mut corners: Vec<_> = places.iter().map(|p| corner(p.second, p.bpm)).collect();
        corners.push(corner(self.mix.total(), self.mix.bpm_at(self.mix.total())));
        corners.windows(2).any(|w| distance((x, y), w[0], w[1]) <= 9.0).then_some(Hit::TempoLine)
    }
}
