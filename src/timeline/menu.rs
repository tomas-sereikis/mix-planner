//! Everything that can be done with a track of the mix, in words, on the right mouse button.
use super::hit::{Button, Hit};
use super::Tool;
use crate::planner::{KeyOf, Menu, Planner, Shown};
use crate::ui::menus::{menu, Item, Look};
use gpui::{AnyElement, Context, Pixels, Point};

impl Planner {
    pub(super) fn right_press(&mut self, at: (f64, f64), position: Point<Pixels>, cx: &mut Context<Self>) {
        let hit = self.hit(at);
        if let (Some(j), false) = (hit.clip(), matches!(hit, Hit::Overlap(_))) {
            self.menu = Some(Menu::Clip(self.mix.clips[j].id, position));
            cx.notify();
        }
    }
    pub fn clip_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(Menu::Clip(id, at)) = self.menu else { return None };
        let j = self.mix.clips.iter().position(|c| c.id == id)?;
        let press = |label: &'static str, button: Button| {
            Item::new(label, move |me: &mut Self, cx| {
                if let Some(j) = me.mix.clips.iter().position(|c| c.id == id) {
                    me.press(j, button, false, cx);
                }
            })
        };
        let mut items = vec![press("Show in the list", Button::Show), press("Find what sounds alike", Button::Alike)];
        let key = &self.mix.clips[j].last_key();
        if !key.is_empty() {
            let key = key.clone();
            items.push(Item::new(format!("Show what goes after {key}"), move |me: &mut Self, cx| me.choose_key(&key, cx)));
        }
        items.push(press("Loop some bars: drag over them", Button::Loop).note("L").apart(true));
        items.push(Item::new("Cut out some bars: drag over them", |me: &mut Self, cx| me.toggle_looping(Tool::Cut, cx)).note("X"));
        items.push(Item::new("Beats are off: press on a kick", |me: &mut Self, cx| me.toggle_looping(Tool::Beats, cx)).note("B"));
        items.push(Item::new("Change the key…", move |me: &mut Self, cx| me.open_key_menu(KeyOf::Clip(id), at, cx)));
        items.push(Item::new("Change the key from a place on…", |me: &mut Self, cx| me.show(Shown::Key, cx)));
        items.push(Item::new("Volume…", move |me: &mut Self, cx| me.open_volume(id, at, cx)));
        if !self.mix.clips[j].track.tempos.0.is_empty() {
            items.push(Item::new("It changes its tempo…", move |me: &mut Self, _| me.menu = Some(Menu::Tempo(id, at))));
        } else if self.other_tempos(j) {
            items.push(Item::new("It does change its tempo on the way", move |me: &mut Self, cx| me.correct_tempos(id, true, cx)));
        }
        items.push(press("Move the 32 grid a bar back", Button::GridBack).note("◀"));
        items.push(press("Move the 32 grid a bar forward", Button::GridForward).note("▶"));
        let last = j + 1 == self.mix.clips.len();
        if j > 0 {
            items.push(press("Move earlier in the mix", Button::Earlier).note("⇤").apart(true));
        }
        if !last {
            items.push(press("Move later in the mix", Button::Later).note("⇥").apart(j == 0));
        }
        items.push(press("Remove from the mix", Button::Remove).danger(true).apart(true));
        Some(menu(items, Look { width: 250.0, stays: false, at: Some(at) }, cx))
    }
}
