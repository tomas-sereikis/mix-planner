//! The menu of a key that was pressed, in the list or on the timeline: find by it, or play the track in another one.
use crate::model::{relate, transposed, KeyRelation};
use crate::planner::{KeyOf, Menu, Planner};
use crate::ui::look::key_tone;
use crate::ui::menus::{menu, Item, Look};
use gpui::{AnyElement, Context, Pixels, Point};

/// Semitones that are offered; further away it is another sound. The key lines go on to 6
const OFFERED: i32 = 3;

pub fn by_semitones(semitones: i32) -> String {
    match semitones {
        0 => String::new(),
        s if s < 0 => format!("−{}", -s),
        s => format!("+{s}"),
    }
}

impl Planner {
    pub fn open_key_menu(&mut self, of: KeyOf, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.menu = Some(Menu::Key(of, at));
        cx.notify();
    }
    /// How well a key goes with what is beside it: the worse of the two in the mix; none: nothing is beside it
    fn goes_with(&self, of: &KeyOf, key: &str) -> Option<KeyRelation> {
        let (before, after) = match of {
            KeyOf::Track(_) => (self.goes_after(), None),
            KeyOf::Clip(id) => {
                let j = self.mix.clips.iter().position(|c| c.id == *id)?;
                (j.checked_sub(1).map(|j| &self.mix.clips[j]), self.mix.clips.get(j + 1))
            }
        };
        let into = before.map(|c| relate(&c.last_key(), key));
        let out = after.map(|c| relate(key, &c.key_at(c.from)));
        into.into_iter().chain(out).max_by_key(|r| *r as u8)
    }
    pub fn key_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(Menu::Key(of, at)) = &self.menu else { return None };
        // Its own key, and what is done to it now
        let (own, now, last) = match of {
            KeyOf::Clip(id) => {
                let clip = self.mix.clips.iter().find(|c| c.id == *id)?;
                (clip.track.key.clone(), clip.semitones, clip.last_key())
            }
            KeyOf::Track(file) => {
                let (own, now) = (self.track(file)?.key.clone(), self.tuned(file));
                let last = transposed(&own, now);
                (own, now, last)
            }
        };
        let mut items = Vec::new();
        if !last.is_empty() {
            let find = move |me: &mut Self, cx: &mut Context<Self>| {
                me.close_menu(cx);
                me.choose_key(&last, cx);
            };
            items.push(Item::new("Find what goes with this key", find));
        }
        for (n, semitones) in (-OFFERED..=OFFERED).rev().enumerate() {
            let key = transposed(&own, semitones);
            let tone = self.goes_with(of, &key).filter(|_| !own.is_empty()).map(key_tone);
            let step = if semitones == 0 { "as it is".to_string() } else { by_semitones(semitones) };
            let label = if key.is_empty() { step.clone() } else { format!("Play in {key}") };
            let to = of.clone();
            let act = move |me: &mut Self, cx: &mut Context<Self>| me.play_in_key(&to, semitones, cx);
            items.push(Item::new(label, act).note(if semitones == now { format!("{step}  ✓") } else { step }).tone(tone).apart(n == 0));
        }
        Some(menu(items, Look { width: 230.0, stays: true, at: Some(*at) }, cx))
    }
    fn play_in_key(&mut self, of: &KeyOf, semitones: i32, cx: &mut Context<Self>) {
        match of {
            KeyOf::Track(file) => self.tune(file, semitones, cx),
            KeyOf::Clip(id) => {
                let Some(j) = self.mix.clips.iter().position(|c| c.id == *id) else { return };
                // What changes on its line stays as far from the rest
                let by = semitones - self.mix.clips[j].semitones;
                for i in 0..self.mix.clips[j].turns.len() {
                    self.mix.set_semitones(j, Some(i), self.mix.clips[j].turns[i].semitones + by);
                }
                self.mix.set_semitones(j, None, semitones);
                self.changed(cx);
            }
        }
    }
}
