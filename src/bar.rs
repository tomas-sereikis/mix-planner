//! The bar above the timeline: the mix as a file, playing, the selected transition and the tempo.
use crate::export::Format;
use crate::model::Band;
use crate::planner::{Menu, Planner, Progress, Shown, EVERY};
use crate::timeline::Tool;
use crate::ui::controls::{button, dimmed, field, filled, group, raised, tip, GAP};
use crate::ui::icons::{icon, Icon};
use crate::ui::look::{self, clock, faint};
use crate::ui::menus::{menu, under, Item, Look};
use crate::ui::text_input::TextInput;
use gpui::prelude::*;
use gpui::{div, px, relative, rgb, AnyElement, Context, Div, Entity, FontWeight, SharedString, Stateful};

const SHOWN: [Shown; 5] = [Shown::Band(Band::Volume), Shown::Band(Band::Low), Shown::Band(Band::Mid), Shown::Band(Band::High), Shown::Key];
const TEMPO_STEP: f64 = 0.5;
pub const ZOOM_STEP: f64 = 1.8;

/// The fields of the bar, and how wide the window is
pub struct Bar {
    pub name: Entity<TextInput>,
    pub tempo: Entity<TextInput>,
    pub width: f32,
}
impl Bar {
    /// Room beside the letters of a button
    fn pad(&self) -> f32 {
        match self.width {
            w if w > 1800.0 => 10.0,
            w if w > 1440.0 => 7.0,
            w if w > 1200.0 => 5.0,
            _ => 4.0,
        }
    }
    fn is_narrow(&self) -> bool {
        self.width <= 1200.0
    }
    fn button(&self, id: &'static str, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
        button(id, label, on).px(px(self.pad()))
    }
}

fn plural(count: usize, word: &str) -> String {
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}

impl Planner {
    /// Nothing may push the master tempo out of the window: words go first, then messages give way
    pub fn bar(&self, bar: &Bar, cx: &mut Context<Self>) -> Div {
        let wide = bar.width > 1580.0;
        let gap = bar.pad().max(5.0);
        let time = self.mix.to_clock(self.head);
        let digits = div().w(px(74.0)).flex_none().font_family(look::DIGITS).font_weight(FontWeight::BOLD).text_size(px(17.0)).text_color(rgb(0xffffff));
        let count = self.mix.clips.len();
        let summary = (wide && count > 0).then(|| {
            div().flex_none().text_color(rgb(look::DIM)).child(format!("{} · {}", plural(count, "track"), clock(self.mix.to_clock(self.mix.total()))))
        });
        div()
            .h(px(40.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(gap))
            .px(px(gap))
            .map(raised)
            .border_b_1()
            .border_color(rgb(look::EDGE))
            .child(self.file_buttons(bar, cx))
            .child(self.undo_buttons(bar, cx))
            .child(self.play_button(bar, cx))
            .child(digits.child(format!("{}.{}", clock(time), (time * 10.0) as u64 % 10)))
            .child(self.follow_button(bar, cx))
            .child(self.loop_button(bar, cx))
            .children(summary)
            .children(self.decks(bar.width > 1760.0))
            .children(self.transition_buttons(bar, cx))
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(rgb(look::ENERGY)).child(self.message.clone()))
            .child(self.zoom_buttons(bar, cx))
            .child(self.tempo_buttons(bar, cx))
            .children(self.clip_menu(cx))
            .children(self.volume_menu(cx))
            .children(self.tempo_menu(cx))
            .children(self.cut_menu(cx))
            .children(self.key_menu(cx))
    }

    fn file_buttons(&self, bar: &Bar, cx: &mut Context<Self>) -> Div {
        let open = matches!(self.menu, Some(Menu::Mixes { .. }));
        let mixes = bar
            .button("mixes", if bar.is_narrow() { "" } else { "MIXES" }, open)
            .child(icon(Icon::Down, 8.0, rgb(if open { look::ON_LIT } else { look::QUIET })))
            .tooltip(tip("Your mixes: open, new, duplicate, delete"))
            .on_click(cx.listener(|me, _, _, cx| me.toggle_menu(Menu::Mixes { sure: false }, cx)));
        let untitled = self.papers.is_untitled();
        let save = bar
            .button("save", if untitled { "SAVE" } else { "SAVED ✓" }, untitled)
            .when(!bar.is_narrow(), |b| b.min_w(px(66.0)))
            .tooltip(tip(if untitled { "Give the mix a name and keep it (⌘S)" } else { "Every change is saved by itself (⌘S)" }))
            .on_click(cx.listener(|me, _, _, cx| me.save_wanted(cx)));
        let name = field()
            .w(px(if bar.width > 1440.0 {
                130.0
            } else if bar.is_narrow() {
                74.0
            } else {
                90.0
            }))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(0xffffff))
            .child(bar.name.clone());
        div()
            .flex()
            .flex_none()
            .gap(px(GAP))
            .child(under(mixes, open.then(|| self.mixes_menu(cx))))
            .child(name)
            .child(save)
            .children((!self.mix.clips.is_empty()).then(|| self.export_button(bar, cx)))
    }
    /// Exports, and shows how far that is
    fn export_button(&self, bar: &Bar, cx: &mut Context<Self>) -> Stateful<Div> {
        let narrow = bar.width <= 1480.0;
        let progress = self.exporting.progress();
        let (word, sign, color) = match &progress {
            Progress::Waiting(passed) => ("EXPORT IN", format!("{} s", EVERY.saturating_sub(*passed)), Some(look::ENERGY)),
            Progress::Writing(percent) => ("EXPORTING", format!("{percent}%"), Some(look::ENERGY)),
            Progress::Done { .. } => ("EXPORTED", "✓".into(), None),
            Progress::Failed(_) => ("EXPORT", "failed".into(), Some(look::BAD)),
            Progress::Idle if narrow => ("", "EXP".into(), None),
            Progress::Idle => ("EXPORT", String::new(), None),
        };
        let label = if narrow { sign } else { format!("{word} {sign}").trim_end().to_string() };
        let about = match (progress.clone(), self.exporting.folder_name()) {
            (Progress::Failed(why), _) => why,
            (_, Some(folder)) => format!("Export the mix to “{folder}” now (⌘E). What to export, the folder and Auto are at the lower left"),
            (_, None) => "Export the whole mix as an MP3 (⌘E): asks for a folder the first time. Playlists can be chosen at the lower left".into(),
        };
        let line = self.exporting.share().map(|share| div().absolute().left_0().bottom_0().h(px(3.0)).w(relative(share)).bg(rgb(look::ENERGY)));
        bar.button("export now", label, false)
            .relative()
            .overflow_hidden()
            // Its neighbours stay where they are whatever it says
            .w(px(if narrow { 42.0 } else { 116.0 }))
            .px(px(2.0))
            .when_some(color, |b, color| b.text_color(rgb(color)))
            .when(progress == (Progress::Done { fresh: true }), |b| filled(b, look::GOOD))
            .children(line)
            .tooltip(tip(about))
            .on_click(cx.listener(|me, _, _, cx| me.export_now(cx)))
    }
    fn mixes_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let sure = self.menu == Some(Menu::Mixes { sure: true });
        let mut items = vec![Item::new("New mix", Self::new_mix), Item::new("Duplicate", Self::duplicate_mix)];
        if self.papers.id.is_some() {
            let label: SharedString = if sure { format!("Click again to delete “{}”", self.papers.name()).into() } else { "Delete this mix".into() };
            let act = move |me: &mut Self, cx: &mut Context<Self>| {
                if sure {
                    me.delete_mix(cx);
                } else {
                    me.menu = Some(Menu::Mixes { sure: true });
                }
                cx.notify();
            };
            items.push(Item::new(label, act).danger(true));
        }
        if !self.mix.clips.is_empty() {
            items.push(Item::new("Export now", Self::export_now).note("⌘E").apart(true));
            items.push(Item::new("Auto export", Self::toggle_auto_export).check(self.exporting.set.auto));
            for (i, format) in Format::ALL.into_iter().enumerate() {
                let label = format!("{}…", format.label());
                items.push(Item::new(label, move |me: &mut Self, cx| me.ask_where_to_export(format, cx)).apart(i == 0));
            }
        }
        for (i, mix) in self.mixes.iter().enumerate() {
            let id = mix.id.clone();
            let item = Item::new(mix.name.clone(), move |me: &mut Self, cx: &mut Context<Self>| me.open(&id, cx));
            items.push(item.note(plural(mix.tracks, "track")).on(self.papers.id.as_ref() == Some(&mix.id)).apart(i == 0));
        }
        menu(items, Look { width: 260.0, stays: false, at: None }, cx)
    }
    fn undo_buttons(&self, bar: &Bar, cx: &mut Context<Self>) -> Div {
        let (undo, redo) = (self.papers.can_undo(), self.papers.can_redo());
        let sign = |id: &'static str, picture: Icon, can: bool| {
            bar.button(id, "", false).w(px(30.0)).child(icon(picture, 15.0, faint(0xffffff, if can { 0.85 } else { 0.22 })))
        };
        group([
            sign("undo", Icon::Undo, undo)
                .tooltip(tip("Undo (⌘Z). The steps are kept with the mix"))
                .on_click(cx.listener(|me, _, _, cx| me.undo(cx)))
                .into_any_element(),
            sign("redo", Icon::Redo, redo).tooltip(tip("Redo (⌘⇧Z)")).on_click(cx.listener(|me, _, _, cx| me.redo(cx))).into_any_element(),
        ])
    }
    fn play_button(&self, bar: &Bar, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.sound.is_playing();
        let color = rgb(look::ON_LIT);
        let loading = !playing && self.sound.is_active();
        bar.button("play", if loading { "…" } else { "" }, false)
            .when(!loading, |b| b.child(icon(if playing { Icon::Stop } else { Icon::Play }, 13.0, color)))
            .w(px(44.0))
            .map(|b| filled(b, look::PLAY))
            .tooltip(tip("Play / stop (Space)"))
            .on_click(cx.listener(|me, _, _, cx| me.toggle(cx)))
    }
    fn follow_button(&self, bar: &Bar, cx: &mut Context<Self>) -> impl IntoElement {
        let (on, away) = (self.view.follow, self.view.follow && self.view.away);
        bar.button("follow", "FOLLOW", on && !away)
            .when(away, |b| b.text_color(rgb(look::LIT)))
            .tooltip(tip("The view runs along with the playhead while playing (F). Scrolling pauses it: press again, or play from anywhere, to return"))
            .on_click(cx.listener(|me, _, _, cx| me.toggle_follow(cx)))
    }
    fn loop_button(&self, bar: &Bar, cx: &mut Context<Self>) -> impl IntoElement {
        let on = |tool: Tool| self.looping.on && self.looping.tool == tool;
        group([
            bar.button("loop", "LOOP", false)
                .when(on(Tool::Loop), |b| filled(b, look::GOOD))
                .tooltip(tip("Repeat a part of a track (L): press, then drag over its bars on the timeline"))
                .on_click(cx.listener(|me, _, _, cx| me.toggle_looping(Tool::Loop, cx)))
                .into_any_element(),
            bar.button("cut out", "CUT", false)
                .when(on(Tool::Cut), |b| filled(b, look::BAD))
                .tooltip(tip("Take a part out of a track (X): press, then drag over its bars. What is left is joined with a fade of one bar"))
                .on_click(cx.listener(|me, _, _, cx| me.toggle_looping(Tool::Cut, cx)))
                .into_any_element(),
        ])
    }
    /// For each track being heard: which 32 and beat it is at
    fn decks(&self, wide: bool) -> Vec<Div> {
        let mut heard: Vec<usize> =
            (0..self.mix.clips.len()).filter(|&j| self.head >= self.mix.clips[j].start - 0.001 && self.head < self.mix.clips[j].end).collect();
        heard.sort_by_key(|j| j % 2);
        let deck = |j: usize| {
            let clip = &self.mix.clips[j];
            let (phrase, beat) = clip.track.position(self.mix.to_track(clip, self.head));
            let color = rgb(look::deck(j));
            let share = (beat + 1) as f32 / 32.0;
            let line = wide.then(|| div().w(px(28.0)).h(px(8.0)).bg(rgb(0x222222)).child(div().h_full().w(relative(share)).bg(color)));
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(5.0))
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(div().text_color(color).child(if j % 2 == 0 { "A" } else { "B" }))
                .children(line)
                .child(div().w(px(42.0)).text_color(rgb(0xffffff)).child(format!("{phrase} · {}", beat + 1)))
        };
        heard.into_iter().map(deck).collect()
    }

    /// Which band of the transitions the timeline shows, and hearing the selected one
    fn transition_buttons(&self, bar: &Bar, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut parts = Vec::new();
        let transition = self.selected < self.mix.clips.len();
        if !self.mix.clips.is_empty() {
            let band = |shown: Shown| {
                let (label, color) = look::band(shown);
                let on = shown == self.shown;
                let choose = cx.listener(move |me: &mut Self, _: &gpui::ClickEvent, _, cx| me.show(shown, cx));
                bar.button(label, label, on)
                    .px(px(if bar.is_narrow() { 6.0 } else { 9.0 }))
                    .when(on, |b| filled(b, color))
                    .tooltip(tip(if shown == Shown::Key {
                        "Change the key of a track, or from a place in it on".into()
                    } else {
                        format!("Show and change the {label} of the transitions")
                    }))
                    .on_click(choose)
                    .into_any_element()
            };
            parts.push(group(SHOWN.map(band)).into_any_element());
        }
        if transition {
            let label = if bar.width <= 1440.0 { "" } else { "PREVIEW" };
            parts.push(
                bar.button("preview", label, false)
                    .flex_row_reverse()
                    .child(icon(Icon::Play, 9.0, rgb(look::QUIET)))
                    .tooltip(tip("Play this transition"))
                    .on_click(cx.listener(|me, _, _, cx| me.preview_transition(cx)))
                    .into_any_element(),
            );
        }
        parts
    }
    fn zoom_buttons(&self, bar: &Bar, cx: &mut Context<Self>) -> Div {
        let zoom = |id: &'static str, by: f64| {
            bar.button(id, if by > 1.0 { "+" } else { "−" }, false)
                .on_click(cx.listener(move |me: &mut Self, _, _, cx| me.zoom(by, me.view.width / 2.0, cx)))
                .into_any_element()
        };
        let fit = bar.button("fit", "Fit", false).tooltip(tip("Whole mix")).on_click(cx.listener(|me, _, _, cx| me.fit(cx))).into_any_element();
        // Zooming is left to the fingers and keys when there is no room
        if bar.is_narrow() {
            group([fit])
        } else {
            group([zoom("zoom out", 1.0 / ZOOM_STEP), fit, zoom("zoom in", ZOOM_STEP)])
        }
    }
    fn tempo_buttons(&self, bar: &Bar, cx: &mut Context<Self>) -> Div {
        // With a tempo line it only shows the tempo; the line is where it is changed
        let by_line = !self.mix.tempo_points().is_empty();
        let step = |id: &'static str, sign: &'static str, by: f64| {
            let act = cx.listener(move |me: &mut Self, _: &gpui::ClickEvent, _, cx| {
                if me.mix.tempo_points().is_empty() {
                    me.set_tempo(me.mix.bpm() + by, cx);
                }
            });
            dimmed(bar.button(id, sign, false).w(px(24.0)).px(px(0.0)).tooltip(tip(format!("{sign}0.5 BPM"))), by_line).on_click(act)
        };
        let value = field()
            .id("tempo")
            .debug_selector(|| "tempo".into())
            .w(px(if bar.is_narrow() { 58.0 } else { 66.0 }))
            .px(px(4.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(16.0))
            .text_color(rgb(0xffffff));
        let value = if by_line {
            value
                .justify_center()
                .tooltip(tip("Tempo at the playhead. It is changed on the tempo line"))
                .on_click(cx.listener(|me, _, _, cx| me.show(Shown::Tempo, cx)))
                .child(format!("{:.1}", self.mix.bpm_at(self.head)))
        } else {
            value.child(bar.tempo.clone())
        };
        let line = bar
            .button("tempo line", if bar.width > 1800.0 { "TEMPO LINE" } else { "LINE" }, self.shown == Shown::Tempo)
            .ml(px(4.0))
            .tooltip(tip("Change the tempo along the mix: a line with points over the timeline"))
            .on_click(cx.listener(|me, _, _, cx| me.show(if me.shown == Shown::Tempo { Shown::Band(Band::Volume) } else { Shown::Tempo }, cx)));
        let faint_line = div().w(px(1.0)).h(px(20.0)).bg(faint(0xffffff, 0.08));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(GAP))
            .child(faint_line.mr(px(8.0)))
            .child(step("slower", "−", -TEMPO_STEP))
            .child(value)
            .child(step("faster", "+", TEMPO_STEP))
            .child(line)
    }
}
