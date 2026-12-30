//! How loud a track is played: worked out so that all are alike, and changed by hand.
use super::hit::Hit;
use super::paint::Picture;
use crate::model::Clip;
use crate::planner::{Menu, Planner};
use crate::ui::look::{self, letters, Letters};
use crate::ui::menus::{menu, Item, Look};
use gpui::{AnyElement, Context, Pixels, Point};

/// Decibels in a pixel that it is dragged up, and in a step
const A_PIXEL: f64 = 0.1;
pub const STEP: f64 = 0.5;

pub fn decibels(value: f64) -> String {
    let value = (value * 10.0).round() / 10.0;
    match value {
        0.0 => "0 dB".into(),
        v if v < 0.0 => format!("−{:.1} dB", -v),
        v => format!("+{v:.1} dB"),
    }
}
fn letters_of(clip: &Clip, on: bool) -> Letters {
    letters(
        11.0,
        if on {
            0xffffff
        } else if clip.volume != 0.0 {
            look::PLAY
        } else {
            0xb0b0b0
        },
    )
    .semibold()
}

impl Picture {
    /// What stands in the title line of a clip
    pub(super) fn volume_sign(&self, j: usize) -> (String, Letters, bool) {
        let (clip, on) = (&self.mix.clips[j], self.is_on(Hit::Volume(j)));
        (format!("VOL {}", decibels(clip.decibels())), letters_of(clip, on), on)
    }
    pub(super) fn about_volume(&self, j: usize) -> String {
        let clip = &self.mix.clips[j];
        let by_hand = if clip.volume == 0.0 { String::new() } else { format!(", {} by hand", decibels(clip.volume)) };
        let made = match clip.track.loudness {
            Some(loud) => format!("{} LUFS, matched to the others: {}{by_hand}", format!("{loud:.1}").replace('-', "−"), decibels(clip.matching())),
            None => format!("Not measured yet{by_hand}"),
        };
        format!("{made}. Drag up or down to change")
    }
}

impl Planner {
    pub(super) fn drag_volume(&mut self, j: usize, from: f64, down: f64) {
        self.mix.clips[j].set_volume(((from - down * A_PIXEL) / STEP).round() * STEP);
    }
    pub(super) fn open_volume(&mut self, id: u64, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.menu = Some(Menu::Volume(id, at));
        cx.notify();
    }
    pub fn change_volume(&mut self, id: u64, to: impl Fn(f64) -> f64, cx: &mut Context<Self>) {
        if let Some(clip) = self.mix.clips.iter_mut().find(|c| c.id == id) {
            clip.set_volume(to(clip.volume));
            self.changed(cx);
        }
    }
    pub fn volume_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(Menu::Volume(id, at)) = self.menu else { return None };
        let clip = self.mix.clips.iter().find(|c| c.id == id)?;
        let louder = |label: &'static str, by: f64| Item::new(label, move |me: &mut Self, cx| me.change_volume(id, |v| v + by, cx)).note(decibels(by));
        let items = vec![
            louder("Louder", STEP),
            louder("Quieter", -STEP),
            Item::new("As loud as the others", move |me: &mut Self, cx| me.change_volume(id, |_| 0.0, cx)).check(clip.volume == 0.0).apart(true),
        ];
        Some(menu(items, Look { width: 210.0, stays: true, at: Some(at) }, cx))
    }
}
