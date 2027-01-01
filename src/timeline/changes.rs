//! A track that changes its tempo on the way: shown on its waveform, and what the mix does about it.
use super::paint::Picture;
use super::places::HEADER;
use crate::model::Clip;
use crate::planner::{Menu, Planner};
use crate::ui::look::{self, faint, letters};
use crate::ui::menus::{menu, Item, Look};
use crate::ui::pen::Pen;
use gpui::{rgb, AnyElement, Context};

const COLOR: u32 = look::ENERGY;
/// Of the height of a waveform, between the lines of the slowest and the fastest tempo
const ROOM: f64 = 0.55;

/// Whole ones without a point
pub fn short(bpm: f64) -> String {
    if (bpm - bpm.round()).abs() < 0.05 {
        format!("{bpm:.0}")
    } else {
        format!("{bpm:.1}")
    }
}
/// "140→150"
fn from_to(clip: &Clip) -> Option<String> {
    clip.track.tempos.ends().map(|(first, last)| format!("{}→{}", short(first), short(last)))
}

impl Picture {
    /// What stands in the title line of a clip that changes its tempo, and after it the tempo it is held at
    pub(super) fn tempo_sign(&self, j: usize) -> Option<(String, String)> {
        let clip = &self.mix.clips[j];
        let held = if clip.leads() { "the mix goes along".to_string() } else { format!("in {:.1}", self.mix.bpm_at(clip.start)) };
        Some((from_to(clip)?, held))
    }
    pub(super) fn tempo_change(&self, pen: &mut Pen, j: usize) {
        let clip = &self.mix.clips[j];
        let tempos = &clip.track.tempos;
        let Some((first, _)) = tempos.ends() else { return };
        let (top, height) = (self.lanes.top(j) + HEADER, self.lanes.lane - HEADER - 1.0);
        let repeats = clip.repeats();
        let x = |second: f64| self.view.x_of(self.mix.from_played(clip, repeats.played(second)));
        let (left, right) = (x(clip.from).max(0.0), x(clip.to).min(self.view.width));
        if right <= left {
            return;
        }
        let all = || tempos.0.iter().flat_map(|c| [c.before, c.after]);
        let (low, high) = (all().fold(f64::INFINITY, f64::min), all().fold(0.0, f64::max));
        let y = |bpm: f64| top + height * (1.0 - (1.0 - ROOM) / 2.0) - (bpm - low) / (high - low).max(1.0) * height * ROOM;
        pen.within([left, top, right - left, height], |pen| {
            let mut line = vec![(x(clip.from), y(first))];
            let places = tempos.places(clip.track.bpm);
            for ((from, to), c) in places.iter().zip(&tempos.0) {
                let (a, b) = (x(*from), x(*to));
                pen.rect([a, top, b - a, height], faint(COLOR, 0.16));
                for edge in [a, b] {
                    pen.rect([edge - 0.5, top, 1.5, height], rgb(COLOR));
                }
                line.extend([(a, y(c.before)), (b, y(c.after))]);
            }
            line.push((x(clip.to), y(tempos.ends().map_or(first, |e| e.1))));
            pen.line(line, 2.5, rgb(COLOR));
            let sign = |pen: &mut Pen, text: &str, x: f64, y: f64| {
                pen.tag(text, [x, y, 17.0], letters(12.0, look::ON_LIT).bold(), rgb(COLOR));
            };
            for ((from, to), c) in places.iter().zip(&tempos.0) {
                let text = format!("{} → {}", short(c.before), short(c.after));
                let long = pen.width(&text, letters(12.0, 0).bold()) + 10.0;
                let (a, b) = (x(*from).max(left), x(*to).min(right));
                // In the middle of what is seen of it, and the two tempos beside it
                if b - a > long + 8.0 {
                    sign(pen, &text, (a + b - long) / 2.0, top + height - 20.0);
                }
                if b > left && b + 8.0 < right {
                    sign(pen, &short(c.after), b + 6.0, y(c.after) + 5.0);
                }
            }
            let begin = places.first().map_or(right, |p| x(p.0));
            if begin > left + 60.0 {
                sign(pen, &short(first), left + 14.0, y(first) - 22.0);
            }
        });
    }
}

impl Planner {
    pub fn tempo_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(Menu::Tempo(id, at)) = self.menu else { return None };
        let clip = self.mix.clips.iter().find(|c| c.id == id)?;
        let (leads, in_it) = (clip.leads(), !clip.tempo_changes().is_empty());
        let signs = from_to(clip)?.replace('→', " → ");
        let mut items = vec![Item::new("Keep the tempo of the mix", move |me: &mut Self, cx| me.go_along(id, false, cx)).check(!leads)];
        if in_it {
            items.push(Item::new(format!("Take the mix along: {signs}"), move |me: &mut Self, cx| me.go_along(id, true, cx)).check(leads));
            items.push(Item::new("Play it only up to the change", move |me: &mut Self, cx| me.end_at_change(id, cx)).apart(true));
        }
        items.push(Item::new("It does not change: one tempo", move |me: &mut Self, cx| me.correct_tempos(id, false, cx)).apart(!in_it));
        Some(menu(items, Look { width: 270.0, stays: false, at: Some(at) }, cx))
    }
}
