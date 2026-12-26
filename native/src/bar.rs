//! The bar above the timeline.
use crate::look::{self, clock, faint};
use crate::model::{Band, Edge};
use crate::planner::{Planner, Shown};
use gpui::prelude::*;
use gpui::{div, px, rgb, AnyElement, Context, Div, FontWeight, MouseButton, SharedString, Stateful};

/// Lengths of a transition offered, in bars
const LENGTHS: [f64; 5] = [4.0, 8.0, 16.0, 32.0, 64.0];
const SHOWN: [Shown; 4] = [Shown::Band(Band::Volume), Shown::Band(Band::Low), Shown::Band(Band::Mid), Shown::Band(Band::High)];
const TEMPO_STEP: f64 = 0.5;
const ZOOM_STEP: f64 = 1.8;

type Act = fn(&mut Planner, &mut Context<Planner>);

fn button(label: impl Into<SharedString>, on: bool, cx: &mut Context<Planner>, act: impl Fn(&mut Planner, &mut Context<Planner>) + 'static) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(label.clone())
        .h(px(26.0))
        .px(px(9.0))
        .flex()
        .flex_none()
        .items_center()
        .rounded(px(2.0))
        .border_1()
        .border_color(rgb(if on { 0x5a5a5a } else { 0x3a3a3a }))
        .bg(rgb(if on { 0x3a3a3a } else { 0x2b2b2b }))
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(if on { 0xffffff } else { look::TEXT }))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0x333333)))
        .on_click(cx.listener(move |me, _, _, cx| act(me, cx)))
        .child(label)
}
fn group(buttons: impl IntoIterator<Item = AnyElement>) -> Div {
    div().flex().flex_none().gap(px(1.0)).children(buttons)
}

impl Planner {
    pub fn bar(&self, menu_open: bool, frame: Option<String>, cx: &mut Context<Self>) -> Div {
        let act = |label: &'static str, on: bool, cx: &mut Context<Self>, act: Act| button(label, on, cx, act).into_any_element();
        let time = self.mix.to_clock(self.head);
        let play = if self.sound.is_playing() {
            "■"
        } else if self.sound.is_active() {
            "…"
        } else {
            "▶"
        };
        let follow = button("FOLLOW", self.view.follow && !self.view.away, cx, Self::toggle_follow)
            .when(self.view.follow && self.view.away, |b| b.text_color(rgb(look::DECK_A)));
        div()
            .h(px(40.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(12.0))
            .bg(rgb(look::BAR))
            .border_b_1()
            .border_color(rgb(0))
            .child(button(format!("{} ▾", if self.file.name.is_empty() { "MIXES" } else { &self.file.name }), menu_open, cx, |me, cx| {
                me.menu_open = !me.menu_open;
                cx.notify();
            }))
            .child(group([act("↶", false, cx, Self::undo), act("↷", false, cx, Self::redo)]))
            .child(button(play, self.sound.is_playing(), cx, Self::toggle).when(self.sound.is_playing(), |b| b.bg(rgb(look::GOOD)).text_color(rgb(0))))
            .child(
                div().w(px(82.0)).flex_none().font_family("Menlo").font_weight(FontWeight::BOLD).text_size(px(17.0)).text_color(rgb(0xffffff)).child(format!(
                    "{}.{}",
                    clock(time),
                    (time * 10.0) as u64 % 10
                )),
            )
            .child(follow)
            .child(group([act("[ CUT", false, cx, |me, cx| me.cut(Edge::Start, cx)), act("CUT ]", false, cx, |me, cx| me.cut(Edge::End, cx))]))
            .children(self.transition_buttons(cx))
            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_size(px(12.0)).text_color(rgb(look::ENERGY)).child(self.message.clone()))
            .children(frame.map(|text| div().flex_none().font_family("Menlo").text_size(px(11.0)).text_color(faint(look::GOOD, 0.9)).child(text)))
            .child(group([
                act("−", false, cx, |me, cx| me.zoom(1.0 / ZOOM_STEP, me.view.width / 2.0, cx)),
                act("Fit", false, cx, Self::fit),
                act("+", false, cx, |me, cx| me.zoom(ZOOM_STEP, me.view.width / 2.0, cx)),
            ]))
            .child(self.tempo_buttons(cx))
    }

    /// Length of the selected transition, and which band the timeline shows
    fn transition_buttons(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let mut groups = Vec::new();
        if let Some(clip) = self.mix.clips.get(self.selected) {
            let length =
                |bars: f64| button(format!("{}", bars * 4.0), clip.overlap == bars, cx, move |me: &mut Self, cx| me.set_overlap(bars, cx)).into_any_element();
            groups.push(group(LENGTHS.map(length)));
        }
        if !self.mix.clips.is_empty() {
            groups.push(group(SHOWN.map(|shown| {
                let (label, color) = look::band(shown);
                let on = shown == self.shown;
                button(label, on, cx, move |me: &mut Self, cx| me.show(shown, cx)).when(on, |b| b.text_color(rgb(color))).into_any_element()
            })));
        }
        if self.selected < self.mix.clips.len() {
            groups.push(group([button("▶ PREVIEW", false, cx, Self::preview_transition).into_any_element()]));
        }
        groups
    }
    fn tempo_buttons(&self, cx: &mut Context<Self>) -> Div {
        // With a tempo line it only shows the tempo; the line is where it is changed
        let by_line = !self.mix.tempo_points().is_empty();
        let step = |label: &'static str, by: f64, cx: &mut Context<Self>| {
            (!by_line).then(|| button(label, false, cx, move |me: &mut Self, cx| me.set_tempo(me.mix.bpm() + by, cx)).into_any_element())
        };
        let bpm = div()
            .w(px(58.0))
            .flex_none()
            .text_center()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(16.0))
            .text_color(rgb(0xffffff))
            .child(format!("{:.1}", self.mix.bpm_at(self.head)));
        let line = button("TEMPO LINE", self.shown == Shown::Tempo, cx, |me: &mut Self, cx| {
            let shown = if me.shown == Shown::Tempo { Shown::Band(Band::Volume) } else { Shown::Tempo };
            me.show(shown, cx);
        });
        div().flex().flex_none().items_center().gap(px(4.0)).children(step("− ", -TEMPO_STEP, cx)).child(bpm).children(step("+ ", TEMPO_STEP, cx)).child(line)
    }

    pub fn menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let row = |(i, m): (usize, &crate::backend::MixSummary)| {
            let id = m.id.clone();
            let name = if m.name.is_empty() { "Unnamed".to_string() } else { m.name.clone() };
            div()
                .id(i)
                .flex()
                .justify_between()
                .gap(px(30.0))
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(2.0))
                .cursor_pointer()
                .text_color(rgb(if m.id == self.file.id { look::DECK_B } else { look::TEXT }))
                .hover(|s| s.bg(rgb(0x2e2e2e)))
                .on_click(cx.listener(move |me, _, _, cx| {
                    me.menu_open = false;
                    me.open(&id, cx);
                }))
                .child(name)
                .child(div().text_color(rgb(look::DIM)).child(format!("{} tracks", m.tracks)))
        };
        let list = div()
            .absolute()
            .top(px(38.0))
            .left(px(12.0))
            .min_w(px(260.0))
            .p(px(4.0))
            .bg(rgb(0x1d1d1d))
            .border_1()
            .border_color(rgb(0x444444))
            .rounded(px(4.0))
            .shadow_lg()
            .occlude()
            .text_size(px(13.0))
            .children(self.mixes.iter().enumerate().map(row));
        // A press anywhere else closes it
        let close = cx.listener(|me, _, _, cx| {
            me.menu_open = false;
            cx.notify();
        });
        div().absolute().inset_0().occlude().on_mouse_down(MouseButton::Left, close).child(list)
    }
}
