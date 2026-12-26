//! Taking a track from the list to the timeline.
use super::Planner;
use gpui::{px, Context, Pixels, Point};

/// Pixels the mouse has to move before a press becomes a drag
const THRESHOLD: f64 = 5.0;

/// A track taken from the list
pub struct Carried {
    pub file: String,
    from: Point<Pixels>,
    pub at: Point<Pixels>,
    /// It was moved far enough to be more than a press
    pub on: bool,
    /// Where it was taken by its cover: a press there listens to it
    cover: bool,
    /// Where on the timeline it would land: its number in the mix, and the pixels from the left
    pub place: Option<(usize, f64)>,
}

impl Planner {
    /// A press on a row
    pub fn take_row(&mut self, row: usize, file: &str, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.pick_up(row, file, at, false, cx);
    }
    pub fn take_cover(&mut self, row: usize, file: &str, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.pick_up(row, file, at, true, cx);
    }
    fn pick_up(&mut self, row: usize, file: &str, at: Point<Pixels>, cover: bool, cx: &mut Context<Self>) {
        self.highlight(row, cx);
        self.carried = Some(Carried { file: file.into(), from: at, at, on: false, cover, place: None });
    }
    pub fn carry(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(mut carried) = self.carried.take() else { return };
        if !carried.on {
            let way = at - carried.from;
            if f64::from(way.x).hypot(f64::from(way.y)) < THRESHOLD {
                self.carried = Some(carried);
                return;
            }
            // One that cannot be laid down is not carried either
            if self.require_playable(&carried.file, cx).is_none() {
                return;
            }
        }
        (carried.on, carried.at, carried.place) = (true, at, self.landing(at));
        self.carried = Some(carried);
        cx.notify();
    }
    /// `clicks`: how many times it was pressed in a row
    pub fn let_go(&mut self, clicks: usize, cx: &mut Context<Self>) {
        let Some(carried) = self.carried.take() else { return };
        match carried {
            Carried { on: true, place: Some((index, _)), file, .. } => self.add(&file, index, cx),
            Carried { on: false, cover: true, .. } => self.listen_to_current(cx),
            Carried { on: false, .. } if clicks == 2 => self.add_current(cx),
            _ => (),
        }
        cx.notify();
    }
    pub fn drop_carried(&mut self, cx: &mut Context<Self>) {
        if self.carried.take().is_some() {
            cx.notify();
        }
    }
    /// Where on the timeline it would land; none: the pointer is not over it
    fn landing(&self, at: Point<Pixels>) -> Option<(usize, f64)> {
        let (view, clips) = (&self.view, &self.mix.clips);
        let (x, y) = (f64::from(at.x - view.origin.x), f64::from(at.y - view.origin.y));
        if at.x < px(0.0) || !(0.0..=view.width).contains(&x) || !(0.0..=view.height).contains(&y) {
            return None;
        }
        let second = view.second_at(x);
        let index = clips.iter().position(|c| second < (c.start + c.end) / 2.0).unwrap_or(clips.len());
        let before = index.checked_sub(1).map_or(0.0, |j| clips[j].end);
        let after = if index > 0 { clips.get(index).map_or(before, |c| c.start) } else { before };
        Some((index, view.x_of((before + after) / 2.0)))
    }

    /// The button and its key. A mix without a name asks for one first
    pub fn save_wanted(&mut self, cx: &mut Context<Self>) {
        if self.papers.is_untitled() {
            self.wants_name = true;
            self.say("Type a name for the mix and press Enter", cx);
        } else {
            self.save(cx);
        }
    }
}
