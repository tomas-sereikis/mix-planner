//! Where something is cut out of a clip: the change-over and a sign that tells how much is gone.
use super::hit::Hit;
use super::loops::{how_long, strip_top, HEIGHT};
use super::paint::Picture;
use super::places::{Lanes, HEADER};
use crate::model::{Clip, FADES};
use crate::planner::{Menu, Planner};
use crate::ui::look::{self, faint, letters};
use crate::ui::menus::{menu, Item, Look};
use crate::ui::pen::Pen;
use gpui::{rgb, AnyElement, Context, Pixels, Point};

/// Pixels of the sign on either side of the cut
const HALF: f64 = 34.0;

fn fade_name(beats: u32) -> String {
    if beats == 0 {
        "No fade".into()
    } else {
        format!("Fade over {}", how_long(beats.into()))
    }
}

impl Picture {
    pub(super) fn cuts(&self, pen: &mut Pen, j: usize) {
        let clip = &self.mix.clips[j];
        let (top, height) = (self.lanes.top(j) + HEADER, self.lanes.lane - HEADER - 1.0);
        for (i, played) in clip.heard_cuts() {
            let cut = clip.cuts[i];
            let x = self.view.x_of(self.mix.from_played(clip, played));
            let from = self.view.x_of(self.mix.from_played(clip, played - f64::from(cut.fade) * clip.track.beat()));
            if x < -HALF || from > self.view.width + HALF {
                continue;
            }
            // One goes down while the other comes up
            pen.rect([from, top, x - from, height], faint(look::BAD, 0.22));
            pen.line([(from, top), (x, top + height)], 1.5, rgb(look::BAD));
            pen.line([(from, top + height), (x, top)], 1.5, rgb(look::BAD));
            pen.rect([x - 1.0, top, 2.0, height], rgb(look::BAD));
            let on = self.is_on(Hit::Cut(j, i));
            let (text, look) = (format!("−{}", how_long(cut.beats.into())), letters(11.0, 0xffffff).bold());
            let wide = pen.width(&text, look) + 10.0;
            pen.tag(&text, [x - wide / 2.0, strip_top(self.lanes, j), HEIGHT], look, rgb(if on { look::BAD } else { 0x7a2a25 }));
        }
    }
}

impl Planner {
    pub(super) fn cut_hit(&self, x: f64, y: f64, lanes: Lanes) -> Option<Hit> {
        self.mix.clips.iter().enumerate().find_map(|(j, clip)| {
            let top = strip_top(lanes, j);
            let near = |&(_, played): &(usize, f64)| (x - self.view.x_of(self.mix.from_played(clip, played))).abs() <= HALF;
            (top..top + HEIGHT).contains(&y).then(|| clip.heard_cuts().into_iter().find(near)).flatten().map(|(i, _)| Hit::Cut(j, i))
        })
    }
    pub(super) fn open_cut(&mut self, (j, i): (usize, usize), at: Point<Pixels>, cx: &mut Context<Self>) {
        let clip = &self.mix.clips[j];
        self.menu = Some(Menu::Cut(clip.id, clip.cuts[i].at, at));
        cx.notify();
    }
    /// Changes the cut at a track second of a clip, if it is still there
    fn change_cut(&mut self, id: u64, at: f64, change: impl FnOnce(&mut Clip, usize), cx: &mut Context<Self>) {
        let place = self.mix.clips.iter().position(|c| c.id == id).and_then(|j| Some((j, self.mix.clips[j].cuts.iter().position(|c| c.at == at)?)));
        if let Some((j, i)) = place {
            change(&mut self.mix.clips[j], i);
            self.mix.layout();
            self.changed(cx);
        }
    }
    pub fn cut_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(Menu::Cut(id, at, place)) = self.menu else { return None };
        let cut = *self.mix.clips.iter().find(|c| c.id == id)?.cuts.iter().find(|c| c.at == at)?;
        let fade = |beats: u32| {
            let act = move |me: &mut Self, cx: &mut Context<Self>| me.change_cut(id, at, |clip, i| clip.cuts[i].fade = beats, cx);
            Item::new(fade_name(beats), act).check(beats == cut.fade)
        };
        let back = move |me: &mut Self, cx: &mut Context<Self>| me.change_cut(id, at, |clip, _| clip.cuts.retain(|c| c.at != at), cx);
        let label = format!("Put the {} back", how_long(cut.beats.into()));
        let items = std::iter::once(Item::new(label, back)).chain(FADES.into_iter().enumerate().map(|(n, beats)| fade(beats).apart(n == 0)));
        Some(menu(items.collect(), Look { width: 200.0, stays: false, at: Some(place) }, cx))
    }
}
