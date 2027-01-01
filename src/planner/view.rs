//! What of the mix is on the screen, and how it follows the playhead.
use super::memory::Kept;
use super::{Moved, Planner};
use gpui::{Context, Pixels, Point};
use std::time::{Duration, Instant};

/// Space before the first second, in pixels
const MARGIN: f64 = 16.0;
const SCALES: std::ops::RangeInclusive<f64> = 0.3..=300.0;
/// Fit does not enlarge a short mix beyond this
const MAX_FIT_SCALE: f64 = 12.0;
/// The part of the way to its place that the view goes in a sixtieth of a second
const GLIDE: f64 = 0.15;
/// After a press the view stands still, so that a second click falls on the same place
const REST: Duration = Duration::from_millis(400);

#[derive(Clone)]
pub struct View {
    /// Place of the timeline in the window, and its size in pixels
    pub origin: Point<Pixels>,
    pub width: f64,
    pub height: f64,
    /// Pixels a second
    pub scale: f64,
    /// Pixels of the content left of the view
    pub scroll: f64,
    /// Whether the view goes along with the playhead
    pub follow: bool,
    /// The user scrolled away from the playhead: following waits
    pub away: bool,
    resting: Option<Instant>,
    /// When the last frame was drawn
    drawn: Instant,
    zoom: Option<Grip>,
    /// Kept from the last time, until the tracks are analysed or the user moves something
    waiting: Option<Kept>,
}
/// What stays in place while zooming: a mix second, or the playhead, and its pixels from the left
#[derive(Clone)]
struct Grip {
    second: Option<f64>,
    x: f64,
    /// Where the pointer was
    pointer: f64,
    time: Instant,
}
impl Default for View {
    fn default() -> Self {
        Self {
            origin: Point::default(),
            width: 0.0,
            height: 0.0,
            scale: 4.0,
            scroll: 0.0,
            follow: true,
            away: false,
            resting: None,
            drawn: Instant::now(),
            zoom: None,
            waiting: None,
        }
    }
}

impl View {
    /// Pixels from the left of the view
    pub fn x_of(&self, second: f64) -> f64 {
        MARGIN + second * self.scale - self.scroll
    }
    pub fn second_at(&self, x: f64) -> f64 {
        (x + self.scroll - MARGIN) / self.scale
    }
    fn furthest(&self, total: f64) -> f64 {
        (MARGIN + total * self.scale + 200.0 - self.width).max(0.0)
    }
    pub fn scroll_to(&mut self, x: f64, total: f64) {
        self.scroll = x.min(self.furthest(total)).max(0.0);
    }
    /// The user scrolls
    pub fn scroll_by(&mut self, by: f64, total: f64) {
        self.waiting = None;
        self.zoom = None;
        self.scroll_to(self.scroll + by, total);
    }
    /// Brings a mix second into view if it is not
    pub fn reveal(&mut self, second: f64) {
        let x = self.x_of(second);
        if x < 40.0 || x > self.width * 0.7 {
            self.scroll = (self.scroll + x - 200.0).max(0.0);
        }
    }
    pub fn fit(&mut self, total: f64) {
        self.waiting = None;
        self.scale = ((self.width - 60.0) / total.max(60.0)).clamp(*SCALES.start(), MAX_FIT_SCALE);
        self.scroll = 0.0;
    }
    /// To be looked at as it was kept
    pub(super) fn wait_for(&mut self, kept: Option<Kept>) {
        (self.waiting, self.away) = (kept, false);
    }
    pub(super) fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }
    /// The mouse is down on the timeline, or was let go
    pub fn hold(&mut self, held: bool) {
        self.waiting = None;
        self.resting = Some(Instant::now() + if held { Duration::from_secs(3600) } else { REST });
    }
}

impl Planner {
    /// Zooms around the pointer, or around the playhead when it is followed
    pub fn zoom(&mut self, by: f64, pointer: f64, cx: &mut Context<Self>) {
        let (view, head, total) = (&mut self.view, self.head, self.mix.total());
        view.waiting = None;
        // One grip for a whole run of steps: at the ends of the mix the picture then comes back to where it was
        let same = |g: &Grip| g.time.elapsed() < Duration::from_millis(250) && (g.pointer - pointer).abs() <= 3.0;
        if let Some(grip) = view.zoom.as_mut().filter(|g| same(g)) {
            grip.time = Instant::now();
        } else {
            let head_x = view.x_of(head);
            let following = view.follow && !view.away && self.sound.is_playing() && (0.0..=view.width).contains(&head_x);
            let (second, x) = if following { (None, head_x) } else { (Some(view.second_at(pointer)), pointer) };
            view.zoom = Some(Grip { second, x, pointer, time: Instant::now() });
        }
        view.scale = (view.scale * by).clamp(*SCALES.start(), *SCALES.end());
        if let Some(Grip { second, x, .. }) = view.zoom {
            view.scroll_to(MARGIN + second.unwrap_or(head) * view.scale - x, total);
        }
        cx.emit(Moved);
    }
    /// Back to the playhead, wherever the view was scrolled
    pub fn show_playhead(&mut self, cx: &mut Context<Self>) {
        self.view.away = false;
        self.view.scroll_by(self.view.x_of(self.head) - self.view.width / 2.0, self.mix.total());
        cx.emit(Moved);
    }
    pub fn fit(&mut self, cx: &mut Context<Self>) {
        self.view.fit(self.mix.total());
        cx.emit(Moved);
    }
    /// The button: when the view was scrolled away from the playhead it first returns to it
    pub fn toggle_follow(&mut self, cx: &mut Context<Self>) {
        let view = &mut self.view;
        if !(view.follow && view.away) {
            view.follow = !view.follow;
        }
        view.away = false;
        cx.notify();
    }
    /// Runs the view along with the playhead, which stays in the middle. Once a frame
    pub fn follow_playhead(&mut self) {
        let now = Instant::now();
        let frames = now.duration_since(self.view.drawn).as_secs_f64().min(0.1) * 60.0;
        let (view, total) = (&mut self.view, self.mix.total());
        view.drawn = now;
        if !view.follow || view.away || !self.sound.is_playing() || view.resting.is_some_and(|until| now < until) {
            return;
        }
        let x = view.x_of(self.head);
        let middle = (view.scroll + x - view.width / 2.0).min(view.furthest(total)).max(0.0);
        if x < 0.0 || x > view.width {
            view.scroll = middle;
        } else if middle > view.scroll {
            // It never runs backwards: a playhead left of the middle comes there by itself
            view.scroll += (middle - view.scroll) * (1.0 - (1.0 - GLIDE).powf(frames));
        }
    }

    /// Until its tracks are analysed the mix may be a little longer or shorter: then the view is put in its place again
    pub(super) fn settle_view(&mut self) {
        let Some(kept) = self.view.waiting.clone() else { return };
        (self.view.scale, self.view.scroll) = (kept.scale.clamp(*SCALES.start(), *SCALES.end()), kept.scroll);
        self.head = kept.head.max(0.0).min(self.mix.total());
        self.shown = kept.shown;
        self.select(kept.selected);
        self.follow_mix();
        (self.list.sort, self.list.filters) = (kept.sort, kept.filters);
        if self.is_analysed() {
            self.view.waiting = None;
        }
    }
}
